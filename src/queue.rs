use crate::{Api, ApiResult, Error, Input, accounts, messages, now, operations, timestamp};
use axum::{
    Json,
    extract::{Path, Query},
};
use chrono::{Duration, NaiveDate, Timelike};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct Hours {
    site: i64,
    opens: i64,
    closes: i64,
    quota: i64,
    rev: i64,
}
fn hours(db: &Connection, site: i64) -> ApiResult<Hours> {
    Ok(db.query_row(
        "SELECT opens,closes,quota,rev FROM branch_hours WHERE site=?",
        [site],
        |r| {
            Ok(Hours {
                site,
                opens: r.get(0)?,
                closes: r.get(1)?,
                quota: r.get(2)?,
                rev: r.get(3)?,
            })
        },
    )?)
}
fn staff(u: &accounts::User, site: i64) -> ApiResult<()> {
    if u.role == "admin" {
        return Ok(());
    }
    if u.role == "manager" && u.site == site {
        return u.permit("manage_queue");
    }
    Err(Error::forbidden())
}
pub async fn branches(api: Api) -> ApiResult<Json<Vec<Value>>> {
    api.authenticated(|db, u| {
        let mut st = db.prepare(
            "SELECT s.id,campus,name,opens,closes,quota,rev,
                EXISTS(SELECT 1 FROM visits v JOIN visit_sites vs ON vs.visit=v.id
                    WHERE v.owner=?2 AND vs.site=s.id AND v.stage IN ('waiting','called','booked')
                    AND (v.day>?3 OR (v.day=?3 AND (v.stage!='booked' OR v.slot+30>?4))))
              FROM sites s JOIN branch_hours h ON s.id=h.site
              WHERE ?1=0 OR s.id=?1 ORDER BY s.id",
        )?;
        Ok(st
            .query_map(params![u.site, u.id, now().date_naive().to_string(), minute()], |r| {
                Ok(json!({
                  "id":r.get::<_,i64>(0)?,"campus":r.get::<_,String>(1)?,"name":r.get::<_,String>(2)?,
                  "opens":r.get::<_,i64>(3)?,"closes":r.get::<_,i64>(4)?,
                  "quota":r.get::<_,i64>(5)?,"rev":r.get::<_,i64>(6)?,"active":r.get::<_,bool>(7)?
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    })
    .await
}
pub async fn configure(api: Api, Input(h): Input<Hours>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        staff(&u, h.site)?;
        if h.opens < 0
            || h.opens % 30 != 0
            || h.closes > 1440
            || h.closes % 30 != 0
            || h.opens >= h.closes
            || !(1..=200).contains(&h.quota)
        {
            return Err(Error::bad("请按半小时设置营业区间，每个时段限 1–200 人"));
        }
        if db.query_row(
            "SELECT EXISTS(
          SELECT v.day,v.slot FROM visits v JOIN visit_sites vs ON vs.visit=v.id
          WHERE vs.site=?1 AND v.stage IN ('booked','waiting','called') AND v.slot IS NOT NULL
          AND (v.day>?2 OR (v.day=?2 AND v.slot+30>?3))
          GROUP BY v.day,v.slot HAVING v.slot<?4 OR v.slot>=?5 OR count(*)>?6)",
            params![
                h.site,
                now().date_naive().to_string(),
                minute(),
                h.opens,
                h.closes,
                h.quota
            ],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::conflict(
                "调整后已有预约将超出营业时间或名额，请先处理相关预约",
            ));
        }
        if db.execute(
            "UPDATE branch_hours SET opens=?,closes=?,quota=?,rev=rev+1 WHERE site=? AND rev=?",
            params![h.opens, h.closes, h.quota, h.site, h.rev],
        )? != 1
        {
            return Err(Error::conflict("设置已更新，请刷新后重试"));
        }
        operations::log(
            db,
            "预约",
            "营业设置",
            &format!("站点 #{}", h.site),
            &format!(
                "{:02}:{:02}–{:02}:{:02} · 每半小时 {} 人",
                h.opens / 60,
                h.opens % 60,
                h.closes / 60,
                h.closes % 60,
                h.quota
            ),
        )?;
        Ok(json!({"ok":true}))
    })
    .await
}
fn minute() -> i64 {
    i64::from(now().time().num_seconds_from_midnight() / 60)
}
fn valid_day(day: &str) -> ApiResult<String> {
    let date = day
        .parse::<NaiveDate>()
        .map_err(|_| Error::bad("日期无效"))?;
    if !(0..7).contains(&(date - now().date_naive()).num_days()) {
        return Err(Error::bad("可预约今天起七天内的时段"));
    }
    Ok(date.to_string())
}
fn expired(day: &str, slot: Option<i64>, stage: &str) -> bool {
    let today = now().date_naive().to_string();
    day < today.as_str()
        || (stage == "booked" && day == today && slot.is_some_and(|start| minute() >= start + 30))
}
#[derive(Deserialize)]
pub struct PickDate {
    site: Option<i64>,
    day: Option<String>,
}
pub async fn list(api: Api, Query(query): Query<PickDate>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| list_inner(db, u, query))
        .await
}
fn list_inner(db: &Connection, u: accounts::User, query: PickDate) -> ApiResult<Value> {
    let site = query.site.unwrap_or(1);
    let student = u.role == "student";
    if !student {
        staff(&u, site)?
    }
    let h = hours(db, site)?;
    let today = now().date_naive();
    let day = valid_day(&query.day.unwrap_or_else(|| today.to_string()))?;
    let time = minute();
    let demo = accounts::is_demo(db)?;
    let mut history = [0u32; 48];
    let mut stmt = db.prepare(
        "SELECT (CAST(substr(picked_at,12,2) AS INTEGER)*2+CAST(substr(picked_at,15,2) AS INTEGER)/30),count(*)
      FROM parcels WHERE picked_at>=? AND picked_at<? AND site_id=? GROUP BY 1",
    )?;
    let mut rows = stmt.query(params![
        (today - Duration::days(14)).to_string(),
        today.to_string(),
        site
    ])?;
    while let Some(r) = rows.next()? {
        if let Some(h) = history.get_mut(r.get::<_, usize>(0)?) {
            *h = r.get(1)?;
        }
    }
    let mut counts = [0i64; 48];
    let mut stmt = db.prepare("SELECT slot,count(*) FROM visits v JOIN visit_sites vs ON vs.visit=v.id WHERE v.day=? AND vs.site=? AND slot IS NOT NULL AND stage!='cancelled' GROUP BY slot")?;
    let mut rows = stmt.query(params![day, site])?;
    while let Some(r) = rows.next()? {
        counts[r.get::<_, usize>(0)? / 30] = r.get(1)?;
    }
    let mut slots = Vec::new();
    for start in (h.opens..h.closes).step_by(30) {
        let i = start as usize / 30;
        let n = counts[i];
        let disabled = n >= h.quota || (day == today.to_string() && time >= start + 30);
        let load = (n * 100 / h.quota + i64::from(history[i]) * 100 / (14 * h.quota)).min(100);
        slots.push(
            json!({"start":start,"count":n,"disabled":disabled,"load":load,"past":history[i]}),
        )
    }
    let mut stmt = db.prepare(
        "SELECT v.id,v.owner,v.day,v.slot,vs.number,v.stage,u.name,v.joined,v.called
        FROM visits v JOIN visit_sites vs ON vs.visit=v.id JOIN users u ON v.owner=u.id WHERE v.day>=? AND vs.site=? AND v.stage IN ('booked','waiting','called')
        ORDER BY CASE v.stage WHEN 'called' THEN 0 WHEN 'waiting' THEN 1 ELSE 2 END,v.joined,v.slot,v.id",
    )?;
    let mut rows = stmt.query(params![today.to_string(), site])?;
    let mut tickets = Vec::new();
    let mut waiting = 0;
    let mut serving = None;
    let mut items = db.prepare("SELECT p.id,p.tracking,p.shelf FROM visit_items i JOIN parcels p ON p.id=i.parcel WHERE i.visit=?")?;
    while let Some(r) = rows.next()? {
        let (id, owner, d, slot, number, stage): (i64, i64, String, Option<i64>, i64, String) = (
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
        );
        if expired(&d, slot, &stage) {
            continue;
        }
        let ahead = waiting;
        let code = format!("Q{number:03}");
        if stage == "waiting" {
            waiting += 1;
        }
        if stage == "called" {
            serving = Some(code.clone());
        }
        if (student && u.id != owner) || (!student && d != day) {
            continue;
        }
        let parcels = items.query_map([id], |row| Ok(json!({"id":row.get::<_,i64>(0)?,"tracking":row.get::<_,String>(1)?,"shelf":row.get::<_,String>(2)?})))?.collect::<Result<Vec<_>, _>>()?;
        tickets.push(json!({"id":id,"name":r.get::<_,String>(6)?,"code":code,"stage":stage,"day":d,"slot":slot,"parcels":parcels,"ahead":ahead,"joined":r.get::<_,Option<String>>(7)?,"called":r.get::<_,Option<String>>(8)?}));
    }
    let average: i64 = db
        .query_row("SELECT coalesce(round(avg((julianday(finished)-julianday(called))*1440)),3) FROM visits v JOIN visit_sites vs ON vs.visit=v.id WHERE stage='done' AND called IS NOT NULL AND v.day>=? AND vs.site=?", params![(today - Duration::days(14)).to_string(), site], |r| {
            r.get::<_, f64>(0)
        })?
        .clamp(1., 30.) as i64;
    Ok(
        json!({"site":site,"opens":h.opens,"closes":h.closes,"rev":h.rev,"today":today.to_string(),"day":day,"minute":time,"capacity":h.quota,"slots":slots,"tickets":tickets,"waiting":waiting,"serving":serving,"minutes":average,"walkIn":demo||(h.opens..h.closes).contains(&time)}),
    )
}

#[derive(Deserialize)]
pub struct Reserve {
    site: Option<i64>,
    day: String,
    slot: Option<i64>,
    parcels: Vec<i64>,
}
pub async fn book(api: Api, Input(req): Input<Reserve>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| book_inner(db, u, req)).await
}
fn book_inner(db: &Connection, u: accounts::User, req: Reserve) -> ApiResult<Value> {
    u.require_student()?;
    let site = req.site.unwrap_or(1);
    let h = hours(db, site)?;
    let day = valid_day(&req.day)?;
    let today = now().date_naive().to_string();
    let time = minute();
    if req.parcels.is_empty() || req.parcels.len() > 50 {
        return Err(Error::bad("请勾选 1 至 50 件包裹"));
    }
    if db.query_row("SELECT EXISTS(SELECT 1 FROM visits v JOIN visit_sites vs ON vs.visit=v.id WHERE vs.site=?4 AND owner=?1 AND (v.day>?2 OR (v.day=?2 AND (stage!='booked' OR slot+30>?3))) AND stage IN ('waiting','called','booked'))", params![u.id, today, time, site], |r| {
        r.get::<_, bool>(0)
    })? {
        return Err(Error::conflict("已有有效的预约或排队号，请先取消或完成取件"));
    }
    let (stage, joined) = if let Some(slot) = req.slot {
        if !(h.opens..h.closes).contains(&slot)
            || slot % 30 != 0
            || (day == today && slot + 30 <= time)
        {
            return Err(Error::bad("预约时段无效或已结束"));
        }
        let n: i64 = db.query_row("SELECT count(*) FROM visits v JOIN visit_sites vs ON vs.visit=v.id WHERE v.day=? AND slot=? AND vs.site=? AND stage!='cancelled'", params![day, slot, site], |r| r.get(0))?;
        if n >= h.quota {
            return Err(Error::conflict("该时段刚刚约满，请选择其他时段"));
        }
        ("booked", None)
    } else {
        if day != today || (!(h.opens..h.closes).contains(&time) && !accounts::is_demo(db)?) {
            return Err(Error::bad("现场取号仅限当天营业期间"));
        }
        ("waiting", Some(timestamp(now())))
    };
    db.execute("INSERT INTO visits(owner,day,slot,number,stage,joined) SELECT ?1,?2,?3,coalesce(max(number),0)+1,?4,?5 FROM visits WHERE day=?2", params![u.id, day, req.slot, stage, joined])?;
    let visit = db.last_insert_rowid();
    db.execute(
        "INSERT INTO visit_sites(visit,site,day,number)
               SELECT ?1,?2,?3,coalesce(max(number),0)+1 FROM visit_sites WHERE site=?2 AND day=?3",
        params![visit, site, day],
    )?;
    for (index, id) in req.parcels.iter().enumerate() {
        if req.parcels[..index].contains(id) {
            return Err(Error::bad("请勿重复选择包裹"));
        }
        db.query_row(
            "SELECT 1 FROM parcels WHERE id=? AND recipient_id=? AND status='stored' AND site_id=?",
            params![id, u.id, site],
            |_| Ok(()),
        )?;
        operations::ensure_clear(db, *id)?;
        db.execute("INSERT INTO visit_items VALUES(?,?)", params![visit, id])?;
    }
    operations::log(
        db,
        "预约",
        if req.slot.is_some() {
            "预约取件"
        } else {
            "现场取号"
        },
        &format!("站点 #{site} · 预约 #{visit}"),
        &day,
    )?;
    Ok(json!({"id":visit}))
}

#[derive(Deserialize)]
pub struct Command {
    action: String,
}
fn head(db: &Connection, site: i64, day: &str, stage: &str) -> ApiResult<Option<i64>> {
    Ok(db.query_row("SELECT id FROM visits v JOIN visit_sites vs ON vs.visit=v.id WHERE v.day=? AND stage=? AND vs.site=? ORDER BY joined,id LIMIT 1", params![day, stage, site], |r| r.get(0)).optional()?)
}
pub async fn change(
    api: Api,
    Path(id): Path<i64>,
    Input(cmd): Input<Command>,
) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| change_inner(db, u, id, cmd))
        .await
}
fn change_inner(db: &Connection, u: accounts::User, id: i64, cmd: Command) -> ApiResult<Value> {
    let (day, slot, stage, owner, num, site): (String, Option<i64>, String, i64, i64, i64) = db.query_row("SELECT v.day,v.slot,v.stage,v.owner,vs.number,vs.site FROM visits v JOIN visit_sites vs ON vs.visit=v.id WHERE v.id=?1 AND (?2 IS NULL OR owner=?2)", params![id, (u.role == "student").then_some(u.id)], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
    })?;
    let today = now().date_naive().to_string();
    if u.role != "student" {
        staff(&u, site)?;
    }
    if expired(&day, slot, &stage) {
        return Err(Error::conflict("该号已过期"));
    }
    let at = timestamp(now());
    let label = match (cmd.action.as_str(), stage.as_str()) {
        ("cancel", "booked" | "waiting") => {
            db.execute("UPDATE visits SET stage='cancelled' WHERE id=?", [id])?;
            "取消取号"
        }
        ("checkin", "booked") => {
            u.require_student()?;
            if day != today || minute() + 10 < slot.unwrap_or(1440) {
                return Err(Error::conflict("请于预约开始前 10 分钟至时段结束前签到"));
            }
            db.execute(
                "UPDATE visits SET stage='waiting',joined=? WHERE id=?",
                params![at, id],
            )?;
            "到站签到"
        }
        ("call", "waiting") => {
            staff(&u, site)?;
            if today != day
                || head(db, site, &day, "called")?.is_some()
                || head(db, site, &day, "waiting")? != Some(id)
            {
                return Err(Error::conflict("请按签到顺序叫号，先结束当前服务"));
            }
            db.execute(
                "UPDATE visits SET stage='called',called=? WHERE id=?",
                params![at, id],
            )?;
            let parcel: i64 = db.query_row(
                "SELECT parcel FROM visit_items WHERE visit=? LIMIT 1",
                [id],
                |r| r.get(0),
            )?;
            let desk: String =
                db.query_row("SELECT campus||name FROM sites WHERE id=?", [site], |r| {
                    r.get(0)
                })?;
            messages::send(
                db,
                owner,
                "parcel",
                parcel,
                "轮到你取件了",
                &format!("请 Q{num:03} 号到{desk}服务台，出示取件码。"),
            )?;
            "叫号"
        }
        ("finish", "called") | ("skip", "called") => {
            staff(&u, site)?;
            let finish = cmd.action == "finish";
            db.execute(
                "UPDATE visits SET stage=?,finished=? WHERE id=?",
                params![if finish { "done" } else { "cancelled" }, at, id],
            )?;
            if finish { "结束服务" } else { "过号" }
        }
        _ => return Err(Error::conflict("排队状态已更新，请刷新后重试")),
    };
    let code = format!("Q{num:03}");
    operations::log(db, "预约", label, &format!("站点 #{site} · {code}"), &day)?;
    Ok(json!({"code":code}))
}
