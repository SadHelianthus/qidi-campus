//! Multi-station operations. Every transition is authorized against persisted state
//! in the same immediate transaction that updates inventory and notifications.
use crate::{
    Api, ApiResult, Error, Input,
    accounts::{self, User},
    field, messages, now, operations, parcels, timestamp,
};
use axum::{Json, extract::Path};
use rand::{Rng, rngs::OsRng};
use rusqlite::{Connection, Params, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
fn list(db: &Connection, sql: &str, args: impl Params) -> ApiResult<Vec<Value>> {
    let mut rows = db.prepare(sql)?;
    let rows = rows.query_map(args, |r| r.get::<_, String>(0))?;
    rows.map(|s| serde_json::from_str(&s?).map_err(Error::internal))
        .collect()
}
fn allowed(ok: bool) -> ApiResult<()> {
    if ok { Ok(()) } else { Err(Error::forbidden()) }
}
fn manager(u: &User, site: i64) -> bool {
    u.role == "admin" || (u.role == "manager" && u.site == site)
}
fn site_name(db: &Connection, site: i64) -> ApiResult<String> {
    Ok(db.query_row(
        "SELECT campus||' · '||name FROM sites WHERE id=?",
        [site],
        |r| r.get(0),
    )?)
}
#[path = "dispatch.rs"]
mod dispatch;
#[path = "station_view.rs"]
mod station_view;
pub use station_view::snapshot;

pub async fn trace(api: Api, Path(id): Path<i64>) -> ApiResult<Json<Vec<Value>>> {
    api.authenticated(move |db, u| {
        db.query_row("SELECT 1 FROM parcels WHERE id=?1 AND (?2='admin' OR recipient_id=?3 OR (?2='manager' AND site_id=?4))", params![id, u.role, u.id, u.site], |_| Ok(()))?;
        list(
            db,
            "WITH events AS (
      SELECT id,title,detail,at FROM milestones WHERE parcel=?1
      UNION ALL SELECT -2,'入库',shelf,received_at FROM parcels WHERE id=?1 AND received_at IS NOT NULL AND NOT EXISTS(SELECT 1 FROM milestones WHERE parcel=?1 AND title='入库')
      UNION ALL SELECT -1,CASE status WHEN 'picked' THEN '已签收' ELSE '异常出库' END,shelf,coalesce(picked_at,closed_at) FROM parcels WHERE id=?1 AND status IN ('picked','closed') AND NOT EXISTS(SELECT 1 FROM milestones WHERE parcel=?1 AND title IN ('已签收','异常出库')))
      SELECT json_object('title',title,'detail',detail,'at',at) FROM events ORDER BY at DESC,(title='快递员交接'),id DESC",
            [id],
        )
    })
    .await
}

#[derive(Serialize, Deserialize)]
struct Entry {
    tracking: String,
    carrier: String,
    username: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    size: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Request {
    action: String,
    site: i64,
    id: i64,
    dest: i64,
    kind: String,
    name: String,
    body: String,
    username: String,
    password: String,
    items: Vec<Entry>,
    rating: i64,
    capacity: i64,
    window: String,
    parcel: i64,
}
pub async fn command(api: Api, Input(c): Input<Request>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| execute(db, u, c)).await
}

fn execute(db: &Connection, u: User, c: Request) -> ApiResult<Value> {
    let at = timestamp(now());
    let mut id = c.id;
    u.permit(match c.action.as_str() {
        "manifest" | "receive" | "reject" | "pickup" => "manage_stock",
        "ticket" | "reply" | "resolve" | "rate" | "escalate" | "conclude" => "manage_tickets",
        _ => "manage_jobs",
    })?;
    match c.action.as_str() {
        "site" => {
            u.require_admin()?;
            let campus = field(&c.body, "校区", 1, 30)?;
            let name = field(&c.name, "站点", 1, 30)?;
            if !(1..=5000).contains(&c.capacity) {
                return Err(Error::bad("容量应在 1 到 5000 件之间"));
            }
            if db.execute(
                "INSERT OR IGNORE INTO sites(campus,name,capacity) VALUES(?,?,?)",
                params![campus, name, c.capacity],
            )? == 0
            {
                return Err(Error::conflict("该校区已有同名站点"));
            }
            id = db.last_insert_rowid();
        }
        "staff" => {
            u.require_admin()?;
            site_name(db, c.site)?;
            let username = field(&c.username, "用户名", 3, 32)?;
            if !username
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                || !matches!(c.kind.as_str(), "manager" | "driver" | "courier")
            {
                return Err(Error::bad("请检查用户名和岗位"));
            }
            if db.execute("INSERT OR IGNORE INTO users(username,password_hash,name,role,phone,email,dorm) VALUES(?,?,?,'student','','','')", params![username, accounts::hash(&c.password)?, field(&c.name, "姓名", 2, 32)?])? == 0 {
                return Err(Error::conflict("用户名已存在"));
            }
            id = db.last_insert_rowid();
            db.execute(
                "INSERT INTO staff VALUES(?,?,?)",
                params![id, c.site, c.kind],
            )?;
        }
        "manifest" => {
            allowed(manager(&u, c.site) || (u.role == "courier" && u.site == c.site))?;
            site_name(db, c.site)?;
            if !(1..=50).contains(&c.items.len()) {
                return Err(Error::bad("每批请交接 1–50 件"));
            }
            let mut seen = std::collections::BTreeSet::new();
            for e in &c.items {
                if !seen.insert(parcels::tracking(db, &e.tracking, 0)?) {
                    return Err(Error::conflict("批次中存在重复单号"));
                }
                field(&e.carrier, "快递公司", 2, 24)?;
                field(&e.username, "收件账号", 3, 32)?;
                if !matches!(e.size.as_str(), "" | "S" | "M" | "L") {
                    return Err(Error::bad("包裹尺寸请填 S、M、L 或留空"));
                }
            }
            db.execute(
                "INSERT INTO manifests(site,sender,items,at) VALUES(?,?,?,?)",
                params![c.site, u.id, json!(c.items).to_string(), at],
            )?;
            id = db.last_insert_rowid();
        }
        "receive" | "reject" => {
            receive(db, &u, &c, &at)?;
        }
        "ticket" | "reply" | "resolve" | "rate" => {
            id = ticket(db, &u, &c)?;
        }
        "dispatch" => {
            id = dispatch::dispatch(db, &u, c.site)?;
        }
        "fail" | "retry" | "reschedule" | "refuse" | "back" | "score" => {
            dispatch::change(db, &u, &c)?
        }
        "escalate" | "conclude" => dispatch::escalate(db, &u, &c)?,
        "pickup" => {
            let (parcel, site): (i64, i64) = db.query_row(
                "SELECT id,site_id FROM parcels WHERE pickup_code=? AND status='stored'",
                [c.body.trim()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            allowed(manager(&u, site))?;
            if c.site != site {
                return Err(Error::bad("该包裹不在当前站点"));
            }
            operations::ensure_clear(db, parcel)?;
            finish(db, parcel, "站点核验取件")?;
            id = parcel;
        }
        "delivery" | "locker" | "transfer" => {
            id = create_job(db, &u, &c)?;
        }
        "accept" | "arrive" | "sign" | "open" | "collect" | "confirm" | "cancel" => {
            transition(db, &u, &c)?
        }
        _ => return Err(Error::bad("不支持的操作")),
    }
    let action = match c.action.as_str() {
        "site" => "新增站点",
        "staff" => "创建员工",
        "manifest" => "提交交接",
        "receive" => "接收入库",
        "reject" => "退回交接",
        "ticket" => "新建工单",
        "reply" => "回复工单",
        "resolve" => "办结工单",
        "rate" => "评价工单",
        "dispatch" => "智能派单",
        "fail" => "配送异常",
        "retry" => "重试配送",
        "reschedule" => "改约配送",
        "refuse" => "回站自取",
        "back" => "确认回站",
        "score" => "评价配送",
        "escalate" => "工单转异常",
        "conclude" => "异常结案",
        "pickup" => "站点取件",
        "delivery" => "申请配送",
        "locker" => "存柜",
        "transfer" => "跨站调拨",
        "accept" => "配送接单",
        "arrive" => "标记送达",
        "sign" => "配送签收",
        "open" => "扫码开柜",
        "collect" => "关门取件",
        "confirm" => "接收调拨",
        "cancel" => "撤回服务",
        _ => return Err(Error::bad("不支持的操作")),
    };
    operations::log(db, "站点服务", action, &format!("#{id}"), "")?;
    Ok(json!({"id":id}))
}

// Validate the complete manifest again when it reaches the station. A single
// invalid recipient, occupied slot or duplicate tracking number rolls it all back.
fn receive(db: &Connection, u: &User, c: &Request, at: &str) -> ApiResult<()> {
    let id = c.id;
    let (site, items, stage): (i64, String, String) = db.query_row(
        "SELECT site,items,stage FROM manifests WHERE id=?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    allowed(manager(u, site))?;
    if stage != "sent" {
        return Err(Error::conflict("交接单已处理"));
    }
    let mut result = vec![];
    let station = site_name(db, site)?;
    if c.action == "receive" {
        for (i, e) in serde_json::from_str::<Vec<Entry>>(&items)
            .map_err(Error::internal)?
            .iter()
            .enumerate()
        {
            let recipient: i64 = db
                .query_row("SELECT id FROM users WHERE username=? AND enabled AND role='student' AND id NOT IN (SELECT user FROM staff)", [e.username.trim()], |r| r.get(0))
                .map_err(|_| Error::bad(format!("第 {} 行收件账号不可用", i + 1)))?;
            let shelf = operations::site_slot_for(db, site, recipient, &e.size)?;
            let tracking = parcels::tracking(db, &e.tracking, 0)?;
            db.execute(
                "INSERT INTO parcels(tracking,carrier,recipient_id,shelf,pickup_code,status,received_at,site_id) VALUES(?,?,?,?,?,'stored',?,?)",
                params![tracking, e.carrier.trim(), recipient, shelf, parcels::pickup_code(db)?, at, site],
            )?;
            let pid = db.last_insert_rowid();
            db.execute("INSERT INTO milestones(parcel,title,detail,at) SELECT ?,'快递员交接',?,at FROM manifests WHERE id=?", params![pid, station, id])?;
            let detail = format!("{station} · {shelf}");
            db.execute(
                "UPDATE milestones SET detail=? WHERE parcel=? AND title='入库'",
                params![detail, pid],
            )?;
            messages::send(
                db,
                recipient,
                "parcel",
                pid,
                "包裹到站入库",
                &format!("{tracking} · {detail}"),
            )?;
            result.push(shelf);
        }
    } else {
        result.push(field(&c.body, "退回原因", 2, 100)?);
    }
    db.execute(
        "UPDATE manifests SET stage=?,result=? WHERE id=?",
        params![c.action, result.join("、"), id],
    )?;
    Ok(())
}

fn inform(db: &Connection, parcel: i64, title: &str, detail: &str) -> ApiResult<()> {
    let (owner, tracking): (i64, String) = db.query_row(
        "SELECT recipient_id,tracking FROM parcels WHERE id=?",
        [parcel],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    db.execute(
        "INSERT INTO milestones(parcel,title,detail,at) VALUES(?,?,?,?)",
        params![parcel, title, detail, timestamp(now())],
    )?;
    messages::send(
        db,
        owner,
        "parcel",
        parcel,
        title,
        &format!("{tracking} · {detail}"),
    )
}
fn finish(db: &Connection, id: i64, label: &str) -> ApiResult<()> {
    let (owner, tracking): (i64, String) = db.query_row(
        "SELECT recipient_id,tracking FROM parcels WHERE id=?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if db.execute("UPDATE parcels SET status='picked',picked_at=?,pickup_code=NULL WHERE id=? AND status='stored'", params![timestamp(now()), id])? != 1 {
        return Err(Error::conflict("该包裹已出库"));
    }
    db.execute(
        "UPDATE milestones SET detail=? WHERE parcel=? AND title='已签收'",
        params![label, id],
    )?;
    messages::send(
        db,
        owner,
        "parcel",
        id,
        label,
        &format!("{tracking} · 包裹已交付"),
    )
}
fn ticket(db: &Connection, u: &User, c: &Request) -> ApiResult<i64> {
    let at = timestamp(now());
    if c.action == "ticket" {
        u.require_student()?;
        site_name(db, c.site)?;
        if !matches!(c.kind.as_str(), "投诉" | "丢件申诉" | "服务咨询") {
            return Err(Error::bad("请选择工单类型"));
        }
        db.execute(
            "INSERT INTO tickets(owner,site,kind,body,stage,at,updated) VALUES(?,?,?,?,'open',?,?)",
            params![
                u.id,
                c.site,
                c.kind,
                field(&c.body, "说明", 3, 600)?,
                at,
                at
            ],
        )?;
        let ticket = db.last_insert_rowid();
        if c.parcel > 0 {
            let linked = db.execute(
                "INSERT INTO ticket_links(ticket,parcel)
                SELECT ?1,id FROM parcels WHERE id=?2 AND site_id=?3 AND recipient_id=?4",
                params![ticket, c.parcel, c.site, u.id],
            )?;
            if linked != 1 {
                return Err(Error::bad("请选择本人在该站点的包裹"));
            }
        }
        return Ok(ticket);
    }
    let (owner, site, stage, rating): (i64, i64, String, Option<i64>) = db.query_row(
        "SELECT owner,site,stage,rating FROM tickets WHERE id=?",
        [c.id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if c.action == "rate" {
        allowed(u.id == owner)?;
        if stage != "done" || rating.is_some() || !(1..=5).contains(&c.rating) {
            return Err(Error::conflict("请对已完成且未评价的工单打 1–5 分"));
        }
        db.execute(
            "UPDATE tickets SET rating=? WHERE id=?",
            params![c.rating, c.id],
        )?;
    } else {
        allowed(manager(u, site))?;
        if stage == "done" {
            return Err(Error::conflict("工单已结束"));
        }
        let body = field(&c.body, "处理说明", 2, 500)?;
        let done = c.action == "resolve";
        if done
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM ticket_links WHERE ticket=? AND incident IS NOT NULL)",
                [c.id],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::conflict("请先处理关联异常"));
        }
        db.execute(
            "UPDATE tickets SET stage=?,updated=?,reply=reply||? WHERE id=?",
            params![
                if done { "done" } else { "working" },
                at,
                format!("{}  {body}\n", &at[5..16].replace('T', " ")),
                c.id
            ],
        )?;
        messages::send(
            db,
            owner,
            "notice",
            -c.id,
            if done {
                "工单已办结"
            } else {
                "工单有新回复"
            },
            &body,
        )?;
    }
    Ok(c.id)
}

fn create_job(db: &Connection, u: &User, c: &Request) -> ApiResult<i64> {
    let (owner, site): (i64, i64) = db.query_row(
        "SELECT recipient_id,site_id FROM parcels WHERE id=? AND status='stored'",
        [c.id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if c.action == "delivery" {
        u.require_student()?;
        allowed(owner == u.id)?;
    } else {
        allowed(manager(u, site))?;
    }
    operations::ensure_clear(db, c.id)?;
    if db.query_row("SELECT EXISTS(SELECT 1 FROM visit_items i JOIN visits v ON v.id=i.visit WHERE i.parcel=? AND stage IN ('booked','called','waiting') AND day>=?)", params![c.id, now().date_naive().to_string()], |r| {
        r.get::<_, bool>(0)
    })? {
        return Err(Error::conflict("请先取消预约或结束叫号服务"));
    }
    let mut address = String::new();
    let mut dest = None;
    let mut door = None;
    let mut token = String::new();
    let (stage, title, detail) = match c.action.as_str() {
        "delivery" => {
            address = field(&c.body, "宿舍地址", 3, 80)?;
            (
                "waiting",
                "已申请上门配送",
                format!("{} · 等待配送员接单", dispatch::window(&c.window)?),
            )
        }
        "transfer" => {
            if site == c.dest {
                return Err(Error::bad("请选择其他站点"));
            }
            if c.site != 0 && c.site != site {
                return Err(Error::conflict("包裹所在站点已变化，请刷新后重新选件"));
            }
            // Serialize decisions in the existing IMMEDIATE transaction. An
            // outstanding transfer counts against the receiving site's headroom.
            let can_receive: bool = db.query_row(
                "SELECT (CASE WHEN id=1 THEN (SELECT count(*)*18 FROM rack_map) ELSE capacity END)
                 > (SELECT count(*) FROM parcels WHERE site_id=?1 AND status='stored')
                 + (SELECT count(*) FROM jobs WHERE dest=?1 AND kind='transfer' AND finished IS NULL)
                 FROM sites WHERE id=?1", [c.dest], |r| r.get(0))?;
            if !can_receive {
                return Err(Error::conflict("接收站剩余容量不足，已计入在途调拨"));
            }
            dest = Some(c.dest);
            (
                "moving",
                "跨站调拨中",
                format!("{} → {}", site_name(db, site)?, site_name(db, c.dest)?),
            )
        }
        _ => {
            let n: i64 = db
                .query_row("WITH RECURSIVE doors(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM doors WHERE n<12) SELECT min(n) FROM doors WHERE NOT EXISTS(SELECT 1 FROM jobs WHERE site=? AND door=n AND finished IS NULL)", [site], |r| {
                    r.get::<_, Option<i64>>(0)
                })?
                .ok_or_else(|| Error::conflict("柜门已满"))?;
            door = Some(n);
            token = format!("QD-L-{:032x}", OsRng.r#gen::<u128>());
            (
                "locked",
                "已存入智能柜",
                format!(
                    "{} · {n:02} 号柜，请在站点服务扫描柜门码。",
                    site_name(db, site)?
                ),
            )
        }
    };
    db.execute("DELETE FROM passes WHERE parcel_id=?", [c.id])?;
    db.execute("INSERT INTO jobs(parcel,site,dest,kind,address,stage,door,token,at) VALUES(?,?,?,?,?,?,?,?,?)", params![c.id, site, dest, c.action, address, stage, door, token, timestamp(now())])?;
    let id = db.last_insert_rowid();
    if c.action == "delivery" {
        dispatch::schedule(db, id, c)?;
    }
    inform(db, c.id, title, &detail)?;
    Ok(id)
}
fn transition(db: &Connection, u: &User, c: &Request) -> ApiResult<()> {
    let (parcel, site, dest, stage, driver, owner, token): (i64, i64, Option<i64>, String, Option<i64>, i64, String) = db.query_row("SELECT j.parcel,j.site,j.dest,j.stage,j.driver,p.recipient_id,j.token FROM jobs j JOIN parcels p ON p.id=j.parcel WHERE j.id=? AND finished IS NULL AND p.status='stored'", [c.id], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))
    })?;
    let mut assigned = driver;
    let mut complete = false;
    let (next, title, detail) = match (c.action.as_str(), stage.as_str()) {
        ("cancel", s @ ("waiting" | "locked" | "moving")) => {
            allowed(manager(u, site) || (s == "waiting" && u.id == owner))?;
            db.execute(
                "UPDATE parcels SET pickup_code=? WHERE id=?",
                params![parcels::pickup_code(db)?, parcel],
            )?;
            (
                "cancelled",
                "服务已撤回",
                "原货位保留，请使用新的取件码。".to_string(),
            )
        }
        ("accept", "waiting") => {
            allowed(u.role == "driver" && u.site == site)?;
            dispatch::accept(db, site, c.id, u.id)?;
            assigned = Some(u.id);
            ("onway", "配送员已接单", "正在送往宿舍".into())
        }
        ("arrive", "onway") => {
            allowed(u.role == "driver" && u.site == site && driver == Some(u.id))?;
            ("arrived", "配送已送达", "请本人核对包裹后确认签收".into())
        }
        ("sign", "arrived") | ("collect", "opened") => {
            allowed(owner == u.id)?;
            complete = true;
            (
                "done",
                if stage == "arrived" {
                    "上门配送签收"
                } else {
                    "智能柜取件"
                },
                "".into(),
            )
        }
        ("open", "locked") => {
            allowed(u.id == owner)?;
            if token.is_empty() || token != c.body.trim() {
                return Err(Error::bad("柜门码不匹配"));
            }
            ("opened", "模拟柜门已开", "取出包裹后请确认关门签收".into())
        }
        ("confirm", "moving") => {
            let target = dest.ok_or_else(Error::missing)?;
            allowed(manager(u, target))?;
            let shelf = operations::site_slot(db, target, owner, parcel)?;
            db.execute(
                "UPDATE parcels SET site_id=?,shelf=?,pickup_code=? WHERE id=?",
                params![target, shelf, parcels::pickup_code(db)?, parcel],
            )?;
            (
                "done",
                "调拨已接收",
                format!("{} · {shelf}，请使用新取件码。", site_name(db, target)?),
            )
        }
        _ => return Err(Error::conflict("当前进度不允许此操作，请刷新")),
    };
    let finished = matches!(next, "done" | "cancelled").then(|| timestamp(now()));
    db.execute("UPDATE jobs SET stage=?,driver=?,finished=?,token=CASE WHEN ?='locked' THEN token ELSE '' END WHERE id=?", params![next, assigned, finished, next, c.id])?;
    if complete {
        finish(db, parcel, title)?
    } else {
        inform(db, parcel, title, &detail)?
    }
    Ok(())
}
