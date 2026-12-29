use axum::{
    Json,
    extract::{Path, Query},
    http::StatusCode,
};
use chrono::Duration;
use rand::{Rng, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Api, ApiResult, Error, Input, field, messages, now, timestamp};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parcel {
    id: i64,
    tracking: String,
    carrier: String,
    recipient_id: i64,
    recipient: String,
    phone: String,
    shelf: String,
    pickup_code: Option<String>,
    status: String,
    received_at: Option<String>,
    picked_at: Option<String>,
    blocked: bool,
    service: Option<String>,
    site: String,
    site_id: i64,
}

// ?1 is a student's ID or NULL for an administrator. Do not load the secret for other viewers.
const FIELDS: &str = "p.id,p.tracking,p.carrier,p.recipient_id,u.name,u.phone,p.shelf,
    CASE WHEN p.recipient_id = ?1 AND active.id IS NULL AND task.id IS NULL THEN p.pickup_code END,
    p.status,p.received_at,p.picked_at,active.id IS NOT NULL OR task.id IS NOT NULL,task.kind,
    (SELECT campus||' · '||name FROM sites WHERE id=p.site_id),p.site_id";
const SCOPED: &str = "FROM parcels p JOIN users u ON p.recipient_id=u.id
    LEFT JOIN jobs task ON task.parcel=p.id AND task.finished IS NULL LEFT JOIN incidents active ON active.parcel_id=p.id AND active.stage!='resolved'
    WHERE (?1 IS NULL OR p.recipient_id=?1)";
const ORDER: &str = "ORDER BY p.received_at DESC,p.id DESC";

fn row(r: &Row<'_>) -> rusqlite::Result<Parcel> {
    Ok(Parcel {
        id: r.get(0)?,
        tracking: r.get(1)?,
        carrier: r.get(2)?,
        recipient_id: r.get(3)?,
        recipient: r.get(4)?,
        phone: r.get(5)?,
        shelf: r.get(6)?,
        pickup_code: r.get(7)?,
        status: r.get(8)?,
        received_at: r.get(9)?,
        picked_at: r.get(10)?,
        blocked: r.get(11)?,
        service: r.get(12)?,
        site: r.get(13)?,
        site_id: r.get(14)?,
    })
}

pub fn get(db: &Connection, scope: Option<i64>, id: i64) -> ApiResult<Parcel> {
    let sql = format!("SELECT {FIELDS} {SCOPED} AND p.id=?2");
    Ok(db.query_row(&sql, params![scope, id], row)?)
}

pub async fn detail(api: Api, Path(id): Path<i64>) -> ApiResult<Json<Parcel>> {
    api.authenticated(move |db, user| get(db, user.scope(), id))
        .await
}

pub fn query(db: &Connection, scope: Option<i64>, recent: bool) -> ApiResult<Vec<Parcel>> {
    let sql = format!(
        "SELECT {FIELDS} {SCOPED} AND (?2=0 OR p.received_at IS NOT NULL) {ORDER} LIMIT ?3"
    );
    Ok(db
        .prepare(&sql)?
        .query_map(params![scope, recent, if recent { 5 } else { -1 }], row)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

pub async fn list(api: Api) -> ApiResult<Json<Vec<Parcel>>> {
    api.authenticated(|db, user| query(db, user.scope(), false))
        .await
}

pub(crate) fn pickup_code(db: &Connection) -> ApiResult<String> {
    for _ in 0..100 {
        let code = OsRng.gen_range(100_000..=999_999).to_string();
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM parcels WHERE pickup_code=?)",
            [&code],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(code);
        }
    }
    Err(Error::conflict("取件码暂时无法分配，请稍后重试"))
}

pub fn shelf(s: &str) -> ApiResult<String> {
    let s = field(s, "货架位置", 2, 16)?.to_ascii_uppercase();
    if !s
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"- ".contains(&c))
    {
        return Err(Error::bad("货架编号只支持字母、数字、空格和短横线"));
    }
    Ok(s)
}

pub(crate) fn tracking(db: &Connection, s: &str, id: i64) -> ApiResult<String> {
    let s = field(s, "运单号", 6, 32)?.to_ascii_uppercase();
    if !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return Err(Error::bad("运单号只支持字母、数字和短横线"));
    }
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM parcels WHERE tracking=? AND id<>?)",
        params![s, id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Error::conflict("该运单号已登记"));
    }
    Ok(s)
}

fn recipient(db: &Connection, id: i64) -> ApiResult<i64> {
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id=? AND role='student' AND enabled AND id NOT IN (SELECT user FROM staff))",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Error::bad("请选择有效的收件学生"));
    }
    Ok(id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewParcel {
    tracking: String,
    carrier: String,
    recipient_id: i64,
    status: Option<String>,
    shelf: Option<String>,
}

pub fn send_update(db: &Connection, id: i64, title: &str) -> ApiResult<Parcel> {
    let p = get(db, None, id)?;
    let mut body = format!("{} · {}", p.carrier, p.tracking);
    if p.status == "stored" {
        body.push_str(&format!(" 已放置于 {} 货架，请凭取件码领取。", p.shelf));
    }
    messages::send(db, p.recipient_id, "parcel", id, title, &body)?;
    Ok(p)
}

fn insert(db: &Connection, draft: NewParcel) -> ApiResult<Parcel> {
    let status = draft.status.as_deref().unwrap_or("stored");
    let (location, code, received_at, title) = match status {
        "pending" => (String::new(), None, None, "包裹已登记，等待入库"),
        "stored" => (
            crate::operations::assign_for(
                db,
                &draft.shelf.unwrap_or_default(),
                0,
                draft.recipient_id,
            )?,
            Some(pickup_code(db)?),
            Some(timestamp(now())),
            "包裹已入库",
        ),
        _ => return Err(Error::bad("无效的包裹状态")),
    };
    db.execute(
        "INSERT INTO parcels(tracking,carrier,recipient_id,shelf,
                    pickup_code,status,received_at) VALUES(?,?,?,?,?,?,?)",
        params![
            tracking(db, &draft.tracking, 0)?,
            field(&draft.carrier, "快递公司", 2, 24)?,
            recipient(db, draft.recipient_id)?,
            location,
            code,
            status,
            received_at,
        ],
    )?;
    send_update(db, db.last_insert_rowid(), title)
}
pub async fn batch(api: Api, Input(items): Input<Vec<NewParcel>>) -> ApiResult<Json<Vec<Parcel>>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        if !(1..=50).contains(&items.len()) {
            return Err(Error::bad("单批须有 1–50 件包裹"));
        }
        items
            .into_iter()
            .enumerate()
            .map(|(n, d)| {
                insert(db, d).map_err(|e| Error(e.0, format!("第 {} 行，{}", n + 1, e.1)))
            })
            .collect()
    })
    .await
}
pub async fn create(
    api: Api,
    Input(draft): Input<NewParcel>,
) -> ApiResult<(StatusCode, Json<Parcel>)> {
    let result = api
        .authenticated(move |db, user| {
            user.require_admin()?;
            insert(db, draft)
        })
        .await?;
    Ok((StatusCode::CREATED, result))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    status: Option<String>,
    pickup_code: Option<String>,
    shelf: Option<String>,
    tracking: Option<String>,
    carrier: Option<String>,
    recipient_id: Option<i64>,
}

fn clear_alerts(db: &Connection, id: i64) -> ApiResult<()> {
    db.execute(
        "DELETE FROM messages WHERE kind='parcel' AND target_id=?",
        [id],
    )?;
    Ok(())
}

pub async fn update(
    api: Api,
    Path(id): Path<i64>,
    Input(c): Input<Change>,
) -> ApiResult<Json<Parcel>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        let p = get(db, None, id)?;
        crate::operations::ensure_clear(db, id)?;
        if p.site_id!=1 && c.status.as_deref()!=Some("picked"){return Err(Error::conflict("分站包裹请从站点服务中调拨"))}
        if p.status == "closed" {
            return Err(Error::conflict("已结案的包裹不能修改"));
        }
        match c.status.as_deref() {
            Some("picked") => {
                if p.status != "stored" {
                    return Err(Error::conflict("只有待取件的包裹可以核验"));
                }
                let changed = db.execute(
                    "UPDATE parcels SET status='picked', pickup_code=NULL, picked_at=?
                     WHERE id=? AND status='stored' AND pickup_code=?",
                    params![timestamp(now()), id, c.pickup_code],
                )?;
                if changed == 0 {
                    return Err(Error::bad("取件码与包裹不匹配"));
                }
                send_update(db, id, "包裹已取件")
            }
            Some("stored") => {
                if p.status != "pending" {
                    return Err(Error::conflict("该包裹已入库"));
                }
                db.execute(
                    "UPDATE parcels SET status='stored',shelf=?,pickup_code=?,received_at=? WHERE id=?",
                    params![crate::operations::assign_for(db,&c.shelf.unwrap_or_default(),id,p.recipient_id)?, pickup_code(db)?, timestamp(now()), id],
                )?;
                send_update(db, id, "包裹已入库")
            }
            Some(_) => Err(Error::bad("无效的包裹状态")),
            None => {
                if p.status == "picked" {
                    return Err(Error::conflict("已取件的包裹无法修改"));
                }
                let tracking = tracking(db, c.tracking.as_ref().unwrap_or(&p.tracking), id)?;
                let carrier = field(c.carrier.as_ref().unwrap_or(&p.carrier), "快递公司", 2, 24)?;
                let shelf = if p.status == "stored" {
                    crate::operations::assign_for(db, c.shelf.as_ref().unwrap_or(&p.shelf), id,c.recipient_id.unwrap_or(p.recipient_id))?
                } else {
                    String::new()
                };
                let recipient = recipient(db, c.recipient_id.unwrap_or(p.recipient_id))?;
                let mut new_code = None;
                if recipient != p.recipient_id {
                    if db.query_row("SELECT EXISTS(SELECT 1 FROM jobs WHERE parcel=?)",[id],|r|r.get::<_,bool>(0))?{return Err(Error::conflict("包裹有关联服务记录，不能更换收件人"))}
                    if has_history(db, id)? {
                        return Err(Error::conflict("有异常记录的包裹不能更换收件人"));
                    }
                    // A corrected recipient must get a fresh code. Old alerts should no longer link to this parcel.
                    clear_alerts(db, id)?;
                    if p.status == "stored" {
                        new_code = Some(pickup_code(db)?);
                    }
                }
                db.execute(
                    "UPDATE parcels SET tracking=?,carrier=?,shelf=?,recipient_id=?,
                     pickup_code=coalesce(?,pickup_code) WHERE id=?",
                    params![tracking, carrier, shelf, recipient, new_code, id],
                )?;
                send_update(db, id, "包裹信息已更新")
            }
        }
    })
    .await
}

fn has_history(db: &Connection, id: i64) -> ApiResult<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM incidents WHERE parcel_id=?)",
        [id],
        |r| r.get(0),
    )?)
}
pub async fn delete(api: Api, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        if db.query_row(
            "SELECT EXISTS(SELECT 1 FROM jobs WHERE parcel=?)",
            [id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::conflict("包裹有关联服务记录，不能删除"));
        }
        if has_history(db, id)? {
            return Err(Error::conflict("有异常记录的包裹不能删除"));
        }
        if get(db, None, id)?.status == "picked" {
            return Err(Error::conflict("已取件的包裹无法删除"));
        }
        db.execute("DELETE FROM parcels WHERE id=?", [id])?;
        clear_alerts(db, id)?;
        Ok(json!({"deleted":true}))
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lookup {
    pickup_code: String,
}

pub async fn lookup(api: Api, Input(input): Input<Lookup>) -> ApiResult<Json<Parcel>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        let code = input.pickup_code.trim();
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::bad("请输入 6 位数字取件码"));
        }
        let sql = format!("SELECT {FIELDS} {SCOPED} AND p.status='stored' AND p.pickup_code=?2");
        let matched = db
            .query_row(&sql, params![user.scope(), code], row)
            .optional()?
            .ok_or_else(|| {
                Error(
                    StatusCode::NOT_FOUND,
                    "未找到对应的待取包裹，请检查取件码是否正确或已使用".into(),
                )
            })?;
        crate::operations::ensure_clear(db, matched.id)?;
        Ok(matched)
    })
    .await
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Search {
    q: String,
    status: String,
    filter: String,
    carrier: String,
    page: Option<String>,
    size: Option<String>,
}

#[derive(Serialize)]
pub struct Page {
    items: Vec<Parcel>,
    total: i64,
}

// FTS5 trigrams support literal infix matches for three or more characters.
// The two sources are independent: changing a name never rewrites parcel history.
const TEXT_IDS: &str = " AND p.id IN (
    SELECT rowid FROM parcel_terms WHERE parcel_terms MATCH ?
    UNION ALL SELECT id FROM parcels WHERE recipient_id IN (
        SELECT id FROM users
        WHERE instr(lower(replace(replace(name||char(10)||phone,' ',''),'-','')), ?)>0
    ))";
const SHORT_TEXT: &str = " AND (p.id IN (SELECT rowid FROM parcel_terms WHERE instr(label,?)>0)
    OR p.recipient_id IN (SELECT id FROM users
    WHERE instr(lower(replace(replace(name||char(10)||phone,' ',''),'-','')), ?)>0))";

pub async fn search(api: Api, Query(search): Query<Search>) -> ApiResult<Json<Page>> {
    api.authenticated(move |db, user| {
        let page = search
            .page
            .as_deref()
            .unwrap_or("1")
            .parse::<u32>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(|| Error::bad("页码应为正整数"))?;
        let size = search
            .size
            .as_deref()
            .unwrap_or("10")
            .parse::<u32>()
            .ok()
            .filter(|&n| (1..=100).contains(&n))
            .ok_or_else(|| Error::bad("每页应为 1–100 条"))?;
        if !matches!(
            search.status.as_str(),
            "" | "pending" | "stored" | "picked" | "closed"
        ) {
            return Err(Error::bad("无效的包裹状态"));
        }
        let q = field(&search.q, "关键词", 0, 128)?
            .replace([' ', '-'], "")
            .to_ascii_lowercase();
        let time = now();
        let day = time.date_naive().to_string();
        let overdue = timestamp(time - Duration::hours(72));
        let scope = user.scope();
        let mut values: Vec<&dyn rusqlite::ToSql> = vec![&scope];
        // Use regular equality predicates so SQLite can seek into the applicable index.
        let mut criteria = if scope.is_some() {
            String::from("FROM parcels p WHERE p.recipient_id=?1")
        } else {
            String::from("FROM parcels p WHERE ?1 IS NULL")
        };
        if !search.status.is_empty() {
            criteria.push_str(" AND p.status=?");
            values.push(&search.status);
        }
        if !search.carrier.is_empty() {
            criteria.push_str(" AND p.carrier=?");
            values.push(&search.carrier);
        }
        let phrase;
        if !q.is_empty() {
            if q.chars().count() >= 3 {
                // Double quotes make punctuation, AND, OR etc. literal search text.
                phrase = format!("\"{}\"", q.replace('"', "\"\""));
                criteria.push_str(TEXT_IDS);
                values.push(&phrase);
            } else {
                criteria.push_str(SHORT_TEXT);
                values.push(&q);
            }
            values.push(&q);
        }
        match search.filter.as_str() {
            "" => {}
            "received" | "collected" => {
                criteria.push_str(if search.filter == "received" {
                    " AND p.received_at>=? AND p.received_at<date(?,'+1 day')"
                } else {
                    " AND p.picked_at>=? AND p.picked_at<date(?,'+1 day')"
                });
                values.push(&day);
                values.push(&day);
            }
            "overdue" => {
                criteria.push_str(" AND p.status='stored' AND p.received_at<?");
                values.push(&overdue);
            }
            _ => return Err(Error::bad("无效的时间筛选条件")),
        }
        let total = db.query_row(
            &format!("SELECT count(*) {criteria}"),
            values.as_slice(),
            |r| r.get(0),
        )?;
        let offset = i64::from(page - 1) * i64::from(size);
        if offset >= total {
            return Ok(Page {
                items: Vec::new(),
                total,
            });
        }
        values.push(&size);
        values.push(&offset);
        // Join active services, exceptions and private recipient fields only for the page.
        let sql = format!(
            "WITH page_ids AS (SELECT p.id {criteria} {ORDER} LIMIT ? OFFSET ?)
            SELECT {FIELDS} {SCOPED} AND p.id IN (SELECT id FROM page_ids) {ORDER}"
        );
        let items = db
            .prepare(&sql)?
            .query_map(values.as_slice(), row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Page { items, total })
    })
    .await
}
