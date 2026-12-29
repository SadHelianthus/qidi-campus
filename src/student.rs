//! Student wallet snapshots, short-lived batch passes and anonymous lost-and-found.
use crate::{
    Api, ApiResult, Error, Input,
    accounts::{User, token_hash},
    messages, now, operations, parcels, timestamp,
};
use axum::Json;
use chrono::{Duration, Timelike};
use rand::{Rng, rngs::OsRng};
use rusqlite::{Connection, OptionalExtension, Params, params};
use serde::Deserialize;
use serde_json::{Value, json};

fn rows(db: &Connection, sql: &str, args: impl Params) -> ApiResult<Vec<Value>> {
    let mut stmt = db.prepare(sql)?;
    stmt.query_map(args, |r| r.get::<_, String>(0))?
        .map(|v| serde_json::from_str(&v?).map_err(Error::internal))
        .collect()
}

pub async fn activity(api: Api) -> ApiResult<Json<Value>> {
    api.authenticated(|db, u| {
        u.require_student()?;
        let at = now();
        let today = at.date_naive().to_string();
        let minute = at.time().num_seconds_from_midnight() / 60;
        let past = (at.date_naive() - Duration::days(14)).to_string();
        // Counts only. The shared queue is ranked before applying the owner filter.
        let sites = rows(db, "WITH queue AS (
          SELECT vs.site, count(*) AS size FROM visits v JOIN visit_sites vs ON vs.visit=v.id
          WHERE v.day=?1 AND v.stage IN ('called','waiting') GROUP BY vs.site
        ), durations AS (
          SELECT vs.site,cast(max(1,min(30,round(avg((julianday(v.finished)-julianday(v.called))*1440)))) as integer) AS minutes
          FROM visits v JOIN visit_sites vs ON vs.visit=v.id
          WHERE v.day>=?2 AND v.stage='done' AND v.called IS NOT NULL GROUP BY vs.site
        )
        SELECT json_object('id',s.id,'campus',s.campus,'name',s.name,'opens',h.opens,'closes',h.closes,
          'minutes',coalesce(d.minutes,3),'waiting',coalesce(q.size,0))
        FROM sites s JOIN branch_hours h ON h.site=s.id LEFT JOIN durations d ON d.site=s.id
        LEFT JOIN queue q ON q.site=s.id ORDER BY s.id",params![today,past])?;
        let visits = rows(db, "WITH ranked AS (
          SELECT v.*,vs.site,vs.number AS num,row_number() OVER (
            PARTITION BY vs.site,v.day ORDER BY CASE v.stage WHEN 'called' THEN 0 WHEN 'waiting' THEN 1 ELSE 2 END,v.joined,v.id
          )-1 AS ahead FROM visits v JOIN visit_sites vs ON vs.visit=v.id
          WHERE v.day>=?1 AND v.stage IN ('booked','waiting','called') AND
          (v.day>?1 OR v.stage!='booked' OR v.slot+30>?2)
        )
        SELECT json_object('id',id,'site',site,'day',day,'slot',slot,'stage',stage,
          'code',printf('Q%03d',num),'ahead',CASE WHEN stage='waiting' THEN ahead ELSE 0 END)
        FROM ranked WHERE owner=?3 ORDER BY CASE stage WHEN 'called' THEN 0 WHEN 'waiting' THEN 1 ELSE 2 END,day,slot,id",
          params![today,minute,u.id])?;
        let jobs = rows(db, "SELECT json_object('id',j.id,'kind',j.kind,'parcel',j.parcel,'site',j.site,'dest',j.dest,
         'stage',j.stage,'door',j.door,'window',coalesce(d.window,'尽快送达'),'building',coalesce(d.building,''),
         'reason',coalesce(d.reason,'')) FROM jobs j JOIN parcels p ON p.id=j.parcel LEFT JOIN delivery d ON d.job=j.id
         WHERE p.recipient_id=? AND j.finished IS NULL ORDER BY j.id DESC",[u.id])?;
        Ok(json!({"sites":sites,"visits":visits,"jobs":jobs,"parcels":parcels::query(db,Some(u.id),false)?}))
    })
    .await
}

#[derive(Deserialize)]
pub struct Bundle {
    ids: Vec<i64>,
}
const MAX_GROUP: usize = 24;
pub async fn issue(api: Api, Input(input): Input<Bundle>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        u.require_student()?;
        let count = input.ids.len();
        if !(2..=MAX_GROUP).contains(&count) {
            return Err(Error::bad("请选择同一站点的 2 至 24 件包裹"));
        }
        let at = now().timestamp();
        let expires = at + 60;
        let mut site = None;
        let token = format!("QD2-{count}-{:032x}", OsRng.r#gen::<u128>());
        db.execute("DELETE FROM passes WHERE expires<=?", [at])?;
        for (i, id) in input.ids.iter().enumerate() {
            if input.ids[..i].contains(id) {
                return Err(Error::bad("包裹重复"));
            }
            let location: i64 = db
                .query_row(
                    "SELECT site_id FROM parcels WHERE id=? AND recipient_id=? AND status='stored'",
                    params![id, u.id],
                    |r| r.get(0),
                )
                .optional()?
                .ok_or_else(|| Error::conflict("包裹已不可取，请刷新后重试"))?;
            if site.replace(location).is_some_and(|s| s != location) {
                return Err(Error::bad("请按驿站分别出示取件码"));
            }
            operations::ensure_clear(db, *id)?;
            db.execute("DELETE FROM passes WHERE parcel_id=? AND holder='' ", [id])?;
            // Per-parcel rows inherit revocation on pickup, reassignment, deletion or delivery.
            // Bind the full count and order to every entry, never include personal data in the QR.
            db.execute(
                "INSERT INTO passes(digest,parcel_id,holder,expires) VALUES(?,?,'',?)",
                params![token_hash(&format!("{token}:{i}")), id, expires],
            )?;
        }
        Ok(json!({"token":token,"expires":expires}))
    })
    .await
}

#[derive(Deserialize)]
pub struct GroupScan {
    token: String,
    site: Option<i64>,
    confirm: Option<Vec<i64>>,
}
pub async fn verify(api: Api, Input(scan): Input<GroupScan>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| verify_group(db, &u, scan))
        .await
}

fn verify_group(db: &Connection, u: &User, scan: GroupScan) -> ApiResult<Value> {
    if !matches!(u.role.as_str(), "admin" | "manager") {
        return Err(Error::forbidden());
    }
    u.permit("manage_stock")?;
    let invalid = || Error::conflict("合并取件码已失效，请重新出示");
    let token = scan.token.trim();
    let count = token
        .strip_prefix("QD2-")
        .and_then(|s| s.split_once('-'))
        .and_then(|(n, nonce)| {
            if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            n.parse::<usize>().ok()
        })
        .filter(|n| (2..=MAX_GROUP).contains(n))
        .ok_or_else(invalid)?;
    let at = now();
    let mut owner_site = None;
    let mut ids = Vec::with_capacity(count);
    let mut items = Vec::with_capacity(count);
    // Check every parcel in this same write transaction before handing out any of them.
    let mut lookup = db.prepare(
        "SELECT p.id,p.recipient_id,p.site_id,s.name,u.name,p.tracking,p.carrier,p.shelf
         FROM passes q JOIN parcels p ON p.id=q.parcel_id
         JOIN sites s ON s.id=p.site_id JOIN users u ON u.id=p.recipient_id
         WHERE q.digest=? AND q.expires>? AND q.holder='' AND p.status='stored'",
    )?;
    for i in 0..count {
        let key = token_hash(&format!("{token}:{i}"));
        let (id, owner, site, item) = lookup
            .query_row(params![key, at.timestamp()], |r| {
                let id: i64 = r.get(0)?;
                let owner: i64 = r.get(1)?;
                let site: i64 = r.get(2)?;
                // Only disclose the fields needed at the desk.
                let item = json!({
                    "id":id, "site":r.get::<_,String>(3)?,
                    "recipient":r.get::<_,String>(4)?,
                    "tracking":r.get::<_,String>(5)?,
                    "carrier":r.get::<_,String>(6)?,
                    "shelf":r.get::<_,String>(7)?
                });
                Ok((id, owner, site, item))
            })
            .optional()?
            .ok_or_else(invalid)?;
        if u.role == "manager" && u.site != site {
            return Err(Error::forbidden());
        }
        if scan.site.is_some_and(|s| s != site) {
            return Err(Error::bad("请到包裹所属站点核验"));
        }
        if owner_site
            .replace((owner, site))
            .is_some_and(|p| p != (owner, site))
        {
            return Err(invalid());
        }
        operations::ensure_clear(db, id)?;
        ids.push(id);
        items.push(item);
    }
    if let Some(confirm) = scan.confirm {
        if confirm != ids {
            return Err(Error::bad("核验清单与取件码不一致"));
        }
        for id in &ids {
            db.execute(
                "UPDATE parcels SET status='picked',pickup_code=NULL,picked_at=? WHERE id=?",
                params![timestamp(at), id],
            )?;
            parcels::send_update(db, *id, "包裹已合并取件")?;
        }
        operations::log(
            db,
            "授权",
            "合并取件",
            &format!("{count} 件"),
            &format!("{ids:?}"),
        )?;
        return Ok(json!({"count":count}));
    }
    Ok(json!({"items":items}))
}

pub async fn board(api: Api) -> ApiResult<Json<Value>> {
    api.authenticated(|db, u| {
        u.require_student()?;
        let posts = rows(db, "SELECT json_object('id',p.id,'mine',p.owner=?1,'kind',p.kind,'category',p.category,'site',s.name,
         'at',p.created,'status',p.status,'claims',(
          SELECT json_group_array(json_object('id',c.id,'evidence',c.evidence,'approved',c.approved))
          FROM lost_claims c WHERE c.post=p.id AND (c.claimant=?1 OR p.owner=?1)))
         FROM lost_posts p JOIN sites s ON s.id=p.site
         WHERE p.status!='withdrawn' AND (p.owner=?1 OR EXISTS(SELECT 1 FROM lost_claims c WHERE c.post=p.id AND c.claimant=?1)
          OR (p.status='open' AND p.created>=?2))
         ORDER BY (p.owner=?1 OR EXISTS(SELECT 1 FROM lost_claims c WHERE c.post=p.id AND c.claimant=?1)) DESC,
                  p.status='open' DESC,p.id DESC LIMIT 200",
         params![u.id,timestamp(now()-Duration::days(30))])?;
        Ok(json!({"posts":posts}))
    })
    .await
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Post {
    action: String,
    id: i64,
    site: i64,
    kind: String,
    category: String,
    evidence: String,
}
pub async fn update(api: Api, Input(p): Input<Post>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| update_board(db, u, p)).await
}

fn update_board(db: &Connection, u: User, p: Post) -> ApiResult<Value> {
    u.require_student()?;
    let at = timestamp(now());
    match p.action.as_str() {
        "publish" => {
            if !matches!(p.kind.as_str(), "lost" | "found" | "mistaken")
                || !matches!(
                    p.category.as_str(),
                    "纸箱" | "快递袋" | "文件袋" | "保温箱" | "其他包装"
                )
            {
                return Err(Error::bad("请检查物品类别"));
            }
            if db.query_row(
                "SELECT count(*) FROM lost_posts WHERE owner=? AND status='open'",
                [u.id],
                |r| r.get::<_, i64>(0),
            )? >= 8
            {
                return Err(Error::bad("最多保留八条未完成登记"));
            }
            if !db.query_row(
                "SELECT EXISTS(SELECT 1 FROM sites WHERE id=?)",
                [p.site],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(Error::bad("请核对交接驿站"));
            }
            db.execute(
                "INSERT INTO lost_posts(owner,site,kind,category,created) VALUES(?,?,?,?,?)",
                params![u.id, p.site, p.kind, p.category, at],
            )?;
        }
        "withdraw" => {
            if db.execute(
                "UPDATE lost_posts SET status='withdrawn' WHERE owner=? AND id=? AND status='open'",
                params![u.id, p.id],
            )? != 1
            {
                return Err(Error::conflict("登记无法撤回"));
            }
            db.execute("DELETE FROM lost_claims WHERE post=?", [p.id])?;
        }
        "claim" => {
            let owner: i64 = db.query_row(
                "SELECT owner FROM lost_posts WHERE id=? AND status='open' AND created>=?",
                params![p.id, timestamp(now() - Duration::days(30))],
                |r| r.get(0),
            )?;
            if owner == u.id {
                return Err(Error::bad("不能认领自己的登记"));
            }
            let evidence = crate::field(&p.evidence, "核对线索", 2, 60)?;
            if evidence.chars().filter(|c| c.is_numeric()).count() > 4
                || evidence.contains(['@', '＠'])
                || evidence.contains("://")
            {
                return Err(Error::bad("请勿填写取件码、完整运单号或联系方式"));
            }
            if db.execute(
                "INSERT OR IGNORE INTO lost_claims(post,claimant,evidence,created) VALUES(?,?,?,?)",
                params![p.id, u.id, evidence, at],
            )? != 1
            {
                return Err(Error::conflict("已提交过线索"));
            }
            messages::send(
                db,
                owner,
                "notice",
                0,
                "失物招领有新线索",
                "请在学生首页的失物招领中核对线索。",
            )?;
        }
        "confirm" => {
            let (post, claimant): (i64, i64) = db.query_row(
                "SELECT p.id,c.claimant FROM lost_posts p JOIN lost_claims c ON c.post=p.id
                  WHERE c.id=? AND p.owner=? AND p.status='open'",
                params![p.id, u.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            db.execute("UPDATE lost_posts SET status='resolved' WHERE id=?", [post])?;
            db.execute("UPDATE lost_claims SET approved=1 WHERE id=?", [p.id])?;
            messages::send(
                db,
                claimant,
                "notice",
                0,
                "失物线索已确认",
                "请在学生首页的失物招领中查看站点，携带凭证到站核对。",
            )?;
        }
        _ => return Err(Error::bad("未知操作")),
    }
    Ok(json!({"ok":true}))
}
