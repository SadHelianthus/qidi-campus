use crate::{
    Api, ApiResult, Error, Input, accounts::token_hash, field, messages, now, parcels, timestamp,
};
use axum::{
    Json,
    extract::{Path, Query},
};
use rand::{Rng, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn log(
    db: &Connection,
    area: &str,
    action: &str,
    object: &str,
    detail: &str,
) -> ApiResult<()> {
    db.execute("INSERT INTO audit(actor,area,action,object,detail,at) SELECT who,?,?,?,?,at FROM event_actor", params![area, action, object, detail])?;
    Ok(())
}
#[derive(Deserialize)]
#[serde(default)]
pub struct Filter {
    q: String,
    area: String,
    page: u32,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            q: String::new(),
            area: String::new(),
            page: 1,
        }
    }
}
pub async fn history(api: Api, Query(f): Query<Filter>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        u.require_admin()?;
        let clause = "FROM audit WHERE (?1='' OR area=?1)
                      AND instr(lower(actor||action||object||detail),lower(?2))>0";
        let total: i64 = db.query_row(&format!("SELECT count(*) {clause}"), params![f.area, f.q], |r| r.get(0))?;
        let offset = 15 * i64::from(f.page.saturating_sub(1));
        let statement = format!("SELECT id,actor,area,action,object,detail,at {clause} ORDER BY id DESC LIMIT 15 OFFSET ?3");
        let items = db
            .prepare(&statement)?
            .query_map(params![f.area, f.q, offset], |r| {
                Ok(json!({
                    "id":r.get::<_,i64>(0)?, "actor":r.get::<_,String>(1)?,
                    "area":r.get::<_,String>(2)?, "action":r.get::<_,String>(3)?,
                    "object":r.get::<_,String>(4)?, "detail":r.get::<_,String>(5)?,
                    "at":r.get::<_,String>(6)?
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"items":items,"total":total}))
    })
    .await
}

pub fn ensure_clear(db: &Connection, id: i64) -> ApiResult<()> {
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM jobs WHERE parcel=? AND finished IS NULL)",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Error::conflict(
            "包裹有进行中的调拨、配送或存柜服务，请先处理",
        ));
    }
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM incidents WHERE parcel_id=? AND stage!='resolved')",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Error::conflict("该包裹有未解决的异常，请先在异常中心处理"));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Grant {
    #[serde(default)]
    holder: String,
}
pub async fn issue(
    api: Api,
    Path(id): Path<i64>,
    Input(g): Input<Grant>,
) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        u.require_student()?;
        let holder = field(&g.holder, "代取人", 0, 24)?;
        let tracking: String = db.query_row(
            "SELECT tracking FROM parcels WHERE id=? AND recipient_id=? AND status='stored'",
            params![id, u.id],
            |r| r.get(0),
        )?;
        ensure_clear(db, id)?;
        let current = now().timestamp();
        let delegated = !holder.is_empty();
        let expires = current + if delegated { 600 } else { 60 };
        db.execute(
            "DELETE FROM passes WHERE expires<=?1 OR (parcel_id=?2 AND (holder!='')=?3)",
            params![current, id, delegated],
        )?;
        let token = format!("QD1-{:032x}", OsRng.r#gen::<u128>());
        db.execute(
            "INSERT INTO passes(digest,parcel_id,holder,expires) VALUES(?,?,?,?)",
            params![token_hash(&token), id, holder, expires],
        )?;
        if delegated {
            log(db, "授权", "签发代取码", &tracking, &holder)?;
        }
        Ok(json!({"token":token,"expires":expires,"holder":holder}))
    })
    .await
}
pub async fn revoke(api: Api, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        u.require_student()?;
        let tracking: String = db.query_row(
            "SELECT tracking FROM parcels WHERE id=? AND recipient_id=?",
            params![id, u.id],
            |r| r.get(0),
        )?;
        db.execute("DELETE FROM passes WHERE parcel_id=? AND holder!=''", [id])?;
        log(db, "授权", "撤销代取", &tracking, "")?;
        Ok(json!({"ok":true}))
    })
    .await
}
#[derive(Deserialize)]
pub struct Scan {
    token: String,
    confirm: Option<i64>,
}
pub async fn verify(api: Api, Input(s): Input<Scan>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        u.require_admin()?;
        // Both types use the same revocation table. Only the group handler
        // can accept a batch credential or confirm a batch transaction.
        let token = s.token.trim();
        if !token
            .strip_prefix("QD1-")
            .is_some_and(|nonce| nonce.len() == 32 && nonce.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(Error::conflict("请出示有效的单件取件码"));
        }
        let (id, holder, tracking): (i64, String, String) = db
            .query_row(
                "SELECT p.id,q.holder,p.tracking FROM passes q JOIN parcels p ON p.id=q.parcel_id
 WHERE q.digest=? AND q.expires>? AND p.status='stored'",
                params![token_hash(token), now().timestamp()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| Error::conflict("二维码已失效、过期或已使用"))?;
        ensure_clear(db, id)?;
        if let Some(target) = s.confirm {
            if target != id {
                return Err(Error::bad("二维码与当前包裹不匹配"));
            }
            db.execute(
                "UPDATE parcels SET status='picked',pickup_code=NULL,picked_at=? WHERE id=?",
                params![timestamp(now()), id],
            )?;
            log(
                db,
                "授权",
                if holder.is_empty() {
                    "扫码自取"
                } else {
                    "核验代取"
                },
                &tracking,
                &holder,
            )?;
            parcels::send_update(
                db,
                id,
                if holder.is_empty() {
                    "包裹已扫码取件"
                } else {
                    "包裹已由授权人代取"
                },
            )?;
        }
        Ok(json!({"parcel":parcels::get(db,None,id)?,"holder":holder}))
    })
    .await
}

pub const CAP: i64 = 18;
#[derive(serde::Serialize, Deserialize)]
struct Rack {
    code: String,
    position: Option<i64>,
    size: String,
    #[serde(default)]
    used: i64,
    #[serde(default)]
    capacity: i64,
    #[serde(default)]
    first: i64,
    #[serde(default)]
    turns: i64,
}

#[derive(Deserialize)]
pub struct StationFilter {
    site: Option<i64>,
}

fn stock_access(u: &crate::accounts::User, site: i64) -> ApiResult<()> {
    if u.role == "admin" {
        return Ok(());
    }
    if u.role == "manager" && u.site == site {
        return u.permit("manage_stock");
    }
    Err(Error::forbidden())
}

fn locations(db: &Connection, site: i64) -> ApiResult<BTreeMap<String, Rack>> {
    let mut racks = BTreeMap::new();
    let mut stmt = db.prepare(
        "SELECT code,position,size,1,18 FROM rack_map WHERE ?1=1
          UNION ALL SELECT code,position,size,first_slot,capacity FROM branch_racks WHERE site=?1",
    )?;
    for row in stmt.query_map([site], |r| {
        Ok(Rack {
            code: r.get(0)?,
            position: r.get(1)?,
            size: r.get(2)?,
            used: 0,
            first: r.get(3)?,
            capacity: r.get(4)?,
            turns: 0,
        })
    })? {
        let rack = row?;
        racks.insert(rack.code.clone(), rack);
    }
    if racks.is_empty() {
        return Err(Error::missing());
    }
    let mut stmt =
        db.prepare("SELECT rack,count(*) FROM inventory_bins WHERE site=? GROUP BY rack")?;
    for row in stmt.query_map([site], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })? {
        let (code, n) = row?;
        racks
            .entry(code.clone())
            .or_insert(Rack {
                code,
                position: None,
                size: "X".into(),
                used: 0,
                capacity: 0,
                first: 0,
                turns: 0,
            })
            .used = n;
    }
    let mut stmt = db.prepare(
        "SELECT CASE WHEN p.site_id=1 THEN substr(shelf,1,3) ELSE b.code END,count(*)
     FROM parcels p LEFT JOIN branch_racks b ON b.site=p.site_id AND
     CAST(substr(p.shelf,instr(p.shelf,'-')+1) AS INTEGER) BETWEEN b.first_slot AND b.first_slot+b.capacity-1
     WHERE p.site_id=? AND p.picked_at>=? GROUP BY 1",
    )?;
    for row in stmt.query_map(
        params![site, timestamp(now() - chrono::Duration::days(14))],
        |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?)),
    )? {
        let (key, n) = row?;
        if let Some(code) = key
            && let Some(r) = racks.get_mut(&code)
        {
            r.turns = n;
        }
    }
    Ok(racks)
}
fn standard(name: &str) -> bool {
    matches!(name.as_bytes(), [b'A'..=b'F', b'0', b'1'..=b'6'])
}

// A recent personal sample can override the site dwell time. A new station
// starts with a neutral 24-hour estimate until pickup history is available.
fn dwell(db: &Connection, site: i64, recipient: i64) -> ApiResult<(i64, i64)> {
    Ok(db.query_row(
        "SELECT count(*),coalesce(round(CASE WHEN count(*) FILTER(WHERE recipient_id=?2)>=4
       THEN avg(hours) FILTER(WHERE recipient_id=?2) ELSE avg(hours) END),24)
       FROM (SELECT recipient_id,min(168,(julianday(picked_at)-julianday(received_at))*24) AS hours
       FROM parcels WHERE site_id=?1 AND picked_at>=?3 ORDER BY picked_at DESC LIMIT 2000)",
        params![
            site,
            recipient,
            timestamp(now() - chrono::Duration::days(28))
        ],
        |r| Ok((r.get::<_, f64>(1)?.clamp(1., 168.) as i64, r.get(0)?)),
    )?)
}
fn recommend(
    db: &Connection,
    site: i64,
    racks: &BTreeMap<String, Rack>,
    size: &str,
    hours: i64,
) -> ApiResult<Option<(String, String)>> {
    let mut best = racks
        .values()
        .filter(|r| r.position.is_some() && r.size == size && r.used < r.capacity)
        .collect::<Vec<_>>();
    best.sort_by_key(|r| {
        let n = r.position.unwrap_or_default();
        let distance = n / 6 * 2 + (n % 6 * 2 - 5).abs();
        let occupancy = 100 * r.used / r.capacity;
        let turnover = (10 * r.turns / r.capacity).min(40);
        // Fast pickups favour the service aisle. Long stays leave high-turnover racks free.
        let duration_cost = match hours {
            0..=12 => distance * 10 - turnover,
            13..=36 => distance * 6 + turnover / 2,
            _ => (16 - distance) * 4 + turnover,
        };
        occupancy + duration_cost
    });
    let mut occupied = db.prepare_cached(
        "SELECT EXISTS(SELECT 1 FROM parcels WHERE site_id=? AND shelf=? AND status='stored')",
    )?;
    for rack in best {
        for n in 0..rack.capacity {
            let i = n + rack.first;
            let label = if site == 1 {
                format!("{}-{i:02}", rack.code)
            } else {
                format!("S{site}-{i:03}")
            };
            if !occupied.query_row(params![site, label], |r| r.get::<_, bool>(0))? {
                return Ok(Some((label, rack.code.clone())));
            }
        }
    }
    Ok(None)
}
pub fn site_slot(db: &Connection, site: i64, recipient: i64, parcel: i64) -> ApiResult<String> {
    // Use the source rack class for transfers. Legacy free-form labels have no size.
    let size: String = db.query_row(
        "SELECT coalesce(m.size, r.size, '') FROM inventory_bins b
         LEFT JOIN rack_map m ON b.site=1 AND m.code=b.rack
         LEFT JOIN branch_racks r ON r.site=b.site AND r.code=b.rack
         WHERE b.parcel=?",
        [parcel],
        |r| r.get(0),
    )?;
    site_slot_for(db, site, recipient, &size)
}
pub fn site_slot_for(db: &Connection, site: i64, recipient: i64, size: &str) -> ApiResult<String> {
    // Unspecified sizes retain the existing smallest-available behaviour. Never downsize.
    let zones: &[&str] = match size {
        "" | "S" => &["S", "M", "L"],
        "M" => &["M", "L"],
        "L" => &["L"],
        _ => return Err(Error::bad("包裹尺寸应为 S、M 或 L")),
    };
    let racks = locations(db, site)?;
    let (hours, _) = dwell(db, site, recipient)?;
    for size in zones {
        if let Some((shelf, _)) = recommend(db, site, &racks, size, hours)? {
            return Ok(shelf);
        }
    }
    Err(Error::conflict(
        "目标站点没有合适的空位，请先腾出货位或调整分区",
    ))
}
#[derive(Deserialize)]
pub struct Layout {
    site: Option<i64>,
    rev: i64,
    racks: Vec<Rack>,
}
pub async fn layout(api: Api, Input(data): Input<Layout>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        let site = data.site.unwrap_or(1);
        stock_access(&u, site)?;
        if data.racks.is_empty() || data.racks.len() > 36 {
            return Err(Error::bad("可放置 1 至 36 个货架"));
        }
        let changed = if site == 1 { db.execute("UPDATE layout_version SET rev=rev+1 WHERE rev=?", [data.rev])? } else { db.execute("UPDATE branch_hours SET layout_rev=layout_rev+1 WHERE site=? AND layout_rev=?", params![site, data.rev])? };
        if changed != 1 {
            return Err(Error::conflict("布局已被更新，请重新打开编辑器"));
        }
        let prior = locations(db, site)?;
        let mut first = 1;
        for rack in prior.values() {
            if rack.position.is_some() && rack.used > 0 && !data.racks.iter().any(|r| r.code == rack.code) {
                return Err(Error::conflict("请先移走架上的包裹再移除货架"));
            }
            if data.racks.iter().any(|r| r.code == rack.code) {
                first = first.max(rack.first + rack.capacity)
            }
        }
        if site == 1 {
            db.execute("DELETE FROM rack_map", [])?;
        } else {
            db.execute("DELETE FROM branch_racks WHERE site=?", [site])?;
        }
        let mut total = 0;
        for rack in data.racks {
            if !standard(&rack.code) || !matches!(rack.position, Some(0..=35)) || !matches!(rack.size.as_str(), "S" | "M" | "L") {
                return Err(Error::bad("货架编号、位置或分区无效"));
            }
            let changed = if site == 1 {
                db.execute("INSERT OR IGNORE INTO rack_map VALUES(?,?,?)", params![rack.code, rack.position, rack.size])?
            } else {
                let (start, capacity) = if let Some(existing) = prior.get(&rack.code) {
                    (existing.first, existing.capacity)
                } else {
                    first += CAP;
                    (first - CAP, CAP)
                };
                total += capacity;
                db.execute("INSERT OR IGNORE INTO branch_racks(site,code,position,size,first_slot,capacity) VALUES(?,?,?,?,?,?)", params![site, rack.code, rack.position, rack.size, start, capacity])?
            };
            if changed != 1 {
                return Err(Error::conflict("同一编号或位置不能重复使用"));
            }
        }
        if site != 1 {
            if total > 5000 {
                return Err(Error::conflict("站点容量不能超过 5000 件"));
            }
            db.execute("UPDATE sites SET capacity=? WHERE id=?", params![total, site])?;
        }
        log(db, "仓库", "调整布局", &format!("站点 #{site}"), &format!("版本 {}", data.rev + 1))?;
        Ok(json!({"ok":true}))
    })
    .await
}
#[derive(Deserialize)]
pub struct Check {
    site: Option<i64>,
    rack: String,
    scans: Vec<String>,
}
pub async fn check(api: Api, Input(c): Input<Check>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        let site = c.site.unwrap_or(1);
        stock_access(&u, site)?;
        if !locations(db, site)?.contains_key(&c.rack) {
            return Err(Error::bad("无效的盘点货架"));
        }
        let mut expected = db.prepare("SELECT tracking FROM inventory_bins b JOIN parcels p ON b.parcel=p.id WHERE b.site=? AND b.rack=? ORDER BY tracking")?.query_map(params![site, c.rack], |r| r.get::<_, String>(0))?.collect::<Result<std::collections::BTreeSet<_>, _>>()?;
        let count = expected.len();
        let mut extra = std::collections::BTreeSet::new();
        let scans = c.scans.iter().map(|s| s.trim().to_ascii_uppercase()).collect::<std::collections::BTreeSet<_>>();
        for scan in &scans {
            if !(6..=32).contains(&scan.len()) || !scan.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'-') {
                return Err(Error::bad("盘点列表中包含无效运单"));
            }
            if !expected.remove(scan) {
                extra.insert(scan);
            }
        }
        let report = json!({"expected":count,"actual":scans.len(),"missing":expected,"extra":extra});
        db.execute("INSERT INTO stock_checks(rack,operator,checked_at,report) SELECT ?,who,at,? FROM event_actor", params![c.rack, report.to_string()])?;
        db.execute("INSERT INTO branch_checks VALUES(?,?)", params![db.last_insert_rowid(), site])?;
        log(db, "仓库", "货架盘点", &format!("#{site} · {}", c.rack), &format!("应有 {count}，实扫 {}，缺少 {}，多出 {}", scans.len(), expected.len(), extra.len()))?;
        Ok(report)
    })
    .await
}
pub async fn checks(api: Api, Query(filter): Query<StationFilter>) -> ApiResult<Json<Vec<Value>>> {
    api.authenticated(move |db, u| {
        let site = filter.site.unwrap_or(1);
        stock_access(&u, site)?;
        let records = db
            .prepare("SELECT rack,operator,checked_at,report FROM branch_checks b JOIN stock_checks s ON b.record=s.id WHERE b.site=? ORDER BY b.record DESC LIMIT 50")?
            .query_map([site], |r| Ok(json!({"rack":r.get::<_,String>(0)?,"operator":r.get::<_,String>(1)?,"time":r.get::<_,String>(2)?,"report":r.get::<_,String>(3)?})))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(records)
    })
    .await
}
pub fn assign_for(db: &Connection, input: &str, except: i64, recipient: i64) -> ApiResult<String> {
    if let Some(size) = input.strip_prefix("auto:") {
        return recommend(db, 1, &locations(db, 1)?, size, dwell(db, 1, recipient)?.0)?
            .map(|p| p.0)
            .ok_or_else(|| Error::conflict("当前分区没有空位，请更换分区或手动指定库位"));
    }
    let value = parcels::shelf(input)?;
    if let Some(name) = value.get(..3).filter(|s| standard(s)) {
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM rack_map WHERE code=?)",
            [name],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::conflict("货架已从布局中移除，请重新选择"));
        }
        let n: i64 = db.query_row("SELECT count(*) FROM parcels WHERE site_id=1 AND status='stored' AND substr(shelf,1,3)=? AND id!=?", params![name, except], |r| r.get(0))?;
        if n >= CAP {
            return Err(Error::conflict("当前货架已满，请重新选择"));
        }
    }
    Ok(value)
}
pub async fn warehouse(api: Api, Query(filter): Query<StationFilter>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        let site = filter.site.unwrap_or(1);
        stock_access(&u, site)?;
        let racks = locations(db, site)?;
        let list = racks.values().collect::<Vec<_>>();
        let rev: i64 = if site == 1 { db.query_row("SELECT rev FROM layout_version", [], |r| r.get(0))? } else { db.query_row("SELECT layout_rev FROM branch_hours WHERE site=?", [site], |r| r.get(0))? };
        let (hours, samples) = dwell(db, site, 0)?;
        let mut recommended = BTreeMap::new();
        let mut targets = BTreeMap::new();
        for size in ["S", "M", "L"] {
            let choice = recommend(db, site, &racks, size, hours)?;
            recommended.insert(size, choice.as_ref().map(|v| v.0.clone()));
            targets.insert(size, choice.map(|v| v.1));
        }
        let parcels = db
            .prepare(
                "SELECT p.id,p.tracking,p.shelf,p.recipient_id,p.carrier,p.received_at,
             EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved'),
             b.rack,b.slot,EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND finished IS NULL),
             EXISTS(SELECT 1 FROM visit_items i JOIN visits v ON v.id=i.visit WHERE i.parcel=p.id AND v.stage IN ('waiting','booked','called') AND v.day>=?2)
             FROM inventory_bins b JOIN parcels p ON p.id=b.parcel WHERE b.site=?1 ORDER BY b.rack,b.slot,p.id DESC",
            )?
            .query_map(params![site, now().date_naive().to_string()], |r| {
                Ok(json!({"id":r.get::<_,i64>(0)?,"tracking":r.get::<_,String>(1)?,"shelf":r.get::<_,String>(2)?,
                    "recipientId":if u.role=="admin"{Some(r.get::<_,i64>(3)?)}else{None},"carrier":r.get::<_,String>(4)?,
                    "receivedAt":r.get::<_,String>(5)?,"blocked":r.get::<_,bool>(6)?,
                    "rack":r.get::<_,String>(7)?,"slot":r.get::<_,i64>(8)?,"reserved":r.get::<_,bool>(9)?,"booked":r.get::<_,bool>(10)?}))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(json!({"site":site,"rev":rev,"racks":list,"recommended":recommended,"target":targets,"hours":hours,"samples":samples,"parcels":parcels}))
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    parcel_id: i64,
    kind: String,
    note: String,
}
pub async fn report(api: Api, Input(d): Input<Report>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        let id = d.parcel_id;
        let (tracking, owner): (String, i64) = db.query_row(
            "SELECT tracking,recipient_id FROM parcels
             WHERE id=?1 AND (?2 IS NULL OR recipient_id=?2) AND status!='closed'",
            params![id, u.scope()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if !matches!(
            d.kind.as_str(),
            "破损" | "丢失" | "错领" | "拒收" | "退回" | "其他"
        ) {
            return Err(Error::bad("异常类型不正确"));
        }
        let note = field(&d.note, "异常说明", 2, 400)?;
        ensure_clear(db, id)?;
        db.execute("DELETE FROM passes WHERE parcel_id=?", [id])?;
        let at = timestamp(now());
        db.execute(
            "INSERT INTO incidents(parcel_id,creator,kind,note,created_at,updated_at)
             VALUES(?,?,?,?,?5,?5)",
            params![id, u.id, d.kind, note, at],
        )?;
        let case = db.last_insert_rowid();
        log(db, "异常", "登记异常", &tracking, &d.kind)?;
        let target = if u.scope().is_some() {
            db.query_row("SELECT id FROM users WHERE role='admin' LIMIT 1", [], |r| {
                r.get(0)
            })?
        } else {
            owner
        };
        let text = format!("{tracking} · {}，请查看异常中心", d.kind);
        messages::send(db, target, "parcel", id, "包裹异常已登记", &text)?;
        Ok(json!({"id":case}))
    })
    .await
}
pub async fn incidents(api: Api) -> ApiResult<Json<Vec<Value>>> {
    api.authenticated(|db, u| {
        let rows = db
            .prepare(
                "SELECT i.id,p.id,p.tracking,i.kind,i.stage,i.note,i.progress,i.result,
                    i.created_at,i.updated_at,u.name,p.status,i.outcome
             FROM incidents i JOIN parcels p ON i.parcel_id=p.id JOIN users u ON i.creator=u.id
             WHERE ?1 IS NULL OR p.recipient_id=?1 ORDER BY i.updated_at DESC,i.id DESC",
            )?
            .query_map([u.scope()], |r| {
                Ok(json!({
                    "id":r.get::<_,i64>(0)?, "parcelId":r.get::<_,i64>(1)?,
                    "tracking":r.get::<_,String>(2)?, "kind":r.get::<_,String>(3)?,
                    "stage":r.get::<_,String>(4)?, "note":r.get::<_,String>(5)?,
                    "progress":r.get::<_,String>(6)?, "result":r.get::<_,String>(7)?,
                    "createdAt":r.get::<_,String>(8)?, "updatedAt":r.get::<_,String>(9)?,
                    "creator":r.get::<_,String>(10)?, "status":r.get::<_,String>(11)?,
                    "outcome":r.get::<_,String>(12)?
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
    .await
}
#[derive(Deserialize)]
pub struct Resolution {
    stage: String,
    note: String,
    #[serde(default)]
    outcome: String,
}
pub async fn handle(
    api: Api,
    Path(id): Path<i64>,
    Input(d): Input<Resolution>,
) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        u.require_admin()?;
        let (parcel, stage, owner, tracking, status): (i64, String, i64, String, String) = db.query_row(
            "SELECT p.id,i.stage,p.recipient_id,p.tracking,p.status FROM incidents i
             JOIN parcels p ON p.id=i.parcel_id WHERE i.id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let note = field(&d.note, "处理记录", 2, 400)?;
        let at = timestamp(now());
        let (action, detail) = match (stage.as_str(), d.stage.as_str()) {
            ("open", "handling") => {
                db.execute("UPDATE incidents SET stage='handling',progress=?,updated_at=? WHERE id=?", params![note, at, id])?;
                ("受理异常", note.to_owned())
            }
            ("handling", "resolved") => {
                match d.outcome.as_str() {
                    "恢复正常" => {}
                    "退回快递" | "确认丢失" if status != "picked" => {
                        db.execute("UPDATE parcels SET status='closed',pickup_code=NULL,closed_at=? WHERE id=?", params![at, parcel])?;
                    }
                    _ => return Err(Error::bad("请选择有效的处理结果")),
                }
                db.execute("UPDATE incidents SET stage='resolved',result=?,outcome=?,updated_at=? WHERE id=?", params![note, d.outcome, at, id])?;
                ("异常结案", format!("{} · {note}", d.outcome))
            }
            _ => return Err(Error::conflict("异常状态已更新，请刷新后重试")),
        };
        log(db, "异常", action, &tracking, &detail)?;
        messages::send(db, owner, "parcel", parcel, action, &format!("{tracking} · {detail}"))?;
        Ok(json!({"ok":true}))
    })
    .await
}
