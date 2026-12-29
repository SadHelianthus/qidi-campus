//! Delivery appointments and dispatch. Every transition runs inside the
//! caller's immediate transaction and derives its owner and site from storage.
use super::{
    ApiResult, Connection, Error, Request, User, allowed, field, inform, manager, now, operations,
    params, parcels, timestamp,
};
use chrono::{Duration, NaiveDate, Timelike};
use rusqlite::OptionalExtension;
use std::collections::HashMap;

const NOW: &str = "尽快送达";
const SLOTS: [(u32, u32); 4] = [(9, 11), (12, 14), (15, 17), (18, 20)];

fn slot(window: &str) -> Option<(NaiveDate, u32, u32)> {
    let (day, period) = window.split_once(' ')?;
    let day = NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?;
    SLOTS
        .iter()
        .find(|&&(start, end)| period == format!("{start:02}:00–{end:02}:00"))
        .map(|&(start, end)| (day, start * 60, end * 60))
}

pub(super) fn window(value: &str) -> ApiResult<&str> {
    if value.is_empty() || value == NOW {
        return Ok(NOW);
    }
    let time = now();
    if let Some((day, _, end)) = slot(value)
        && day >= time.date_naive()
        && day <= time.date_naive() + Duration::days(6)
        && (day > time.date_naive() || time.hour() * 60 + time.minute() < end)
    {
        return Ok(value);
    }
    Err(Error::bad("配送时段已过或不可选，请选择七天内的有效时段"))
}

pub(super) fn windows() -> Vec<String> {
    let time = now();
    let mut choices = vec![NOW.to_string()];
    for offset in 0..7 {
        let day = time.date_naive() + Duration::days(offset);
        for (start, end) in SLOTS {
            if offset > 0 || time.hour() < end {
                choices.push(format!("{day} {start:02}:00–{end:02}:00"));
            }
        }
    }
    choices
}

fn building(address: &str) -> String {
    // Only an explicit building marker gives us a safe boundary. Never put
    // free-form rooms, phone numbers or delivery instructions in the map label.
    let compact: String = address.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(i) = compact.find(['栋', '楼', '幢']) else {
        return String::new();
    };
    let stem = compact[..i].trim_end_matches('号');
    let digits = "零一二三四五六七八九十";
    let start = stem
        .trim_end_matches(|c: char| c.is_ascii_digit() || digits.contains(c))
        .len();
    let (area, number) = stem.split_at(start);
    let area = match area.trim_end_matches('第') {
        "同大" => "同大公寓",
        "同大南公寓" | "同大南学生公寓" => "同大南",
        "东区" | "东区学生宿舍" => "东区宿舍",
        "西区" | "西区学生宿舍" => "西区宿舍",
        "三里" | "三里学生公寓" | "三里宿舍" | "三里学生宿舍" | "三里园学生公寓" => {
            "三里公寓"
        }
        other => other,
    };
    let number = match number {
        "十" => "10",
        "十一" => "11",
        "十二" => "12",
        s if s.contains('十') => return String::new(),
        s => s,
    };
    if number.is_empty()
        || number.chars().count() > 3
        || area.chars().count() > 12
        || area.chars().any(|c| !c.is_alphabetic())
    {
        return String::new();
    }
    let number = number
        .chars()
        .map(|c| {
            digits
                .chars()
                .position(|x| x == c)
                .map_or(c, |n| char::from(b'0' + n as u8))
        })
        .collect::<String>();
    let number = number.trim_start_matches('0');
    if number.is_empty() {
        String::new()
    } else {
        format!("{area}{number}栋")
    }
}

pub(super) fn schedule(db: &Connection, id: i64, c: &Request) -> ApiResult<()> {
    let address = field(&c.body, "宿舍地址", 3, 80)?;
    db.execute(
        "INSERT INTO delivery(job,window,building) VALUES(?,?,?)
        ON CONFLICT(job) DO UPDATE SET window=excluded.window,building=excluded.building,reason=''",
        params![id, window(&c.window)?, building(&address)],
    )?;
    Ok(())
}

fn candidates(db: &Connection, site: i64, requested: &str) -> ApiResult<Vec<i64>> {
    let time = now();
    let day = time.date_naive();
    let minute = time.hour() * 60 + time.minute();
    let (date, mut start, mut end) = slot(requested).unwrap_or((day, minute, minute + 1));
    let mut date = date;
    if date < day || (date == day && end <= minute) {
        date = day;
        start = minute;
        end = minute + 1;
    }
    if date == day {
        start = start.max(minute);
    }
    let mut stmt=db.prepare(
      "SELECT s.user FROM staff s JOIN users u ON u.id=s.user
        WHERE s.site=?1 AND u.enabled AND s.duty='driver'
        AND NOT EXISTS(SELECT 1 FROM staff_limits l WHERE l.employee=s.user AND l.permission='manage_jobs')
        AND (NOT EXISTS(SELECT 1 FROM shifts h JOIN staff d ON d.user=h.employee
                         WHERE h.site=?1 AND d.duty='driver')
         OR EXISTS(SELECT 1 FROM shifts h WHERE h.site=?1 AND h.employee=s.user
                           AND h.day=?2 AND h.start<?4 AND h.end>?3))
        ORDER BY s.user")?;
    let ids = stmt
        .query_map(params![site, date.to_string(), start, end], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<i64>>>()?;
    Ok(ids)
}

// Prefer an existing trip to the same building and time, then the least loaded driver.
// Keep a bounded batch to prevent a single station monopolising the write transaction.
pub(super) fn dispatch(db: &Connection, u: &User, site: i64) -> ApiResult<i64> {
    allowed(manager(u, site))?;
    let mut load = HashMap::<i64, usize>::new();
    let mut trips = HashMap::new();
    let mut queue = Vec::new();
    let mut stmt=db.prepare(
        "SELECT j.id,j.parcel,j.driver,coalesce(d.window,'尽快送达'),coalesce(nullif(d.building,''),j.address),j.stage
         FROM jobs j LEFT JOIN delivery d ON d.job=j.id
         WHERE j.site=? AND j.kind='delivery' AND j.finished IS NULL
         AND j.stage IN ('waiting','onway','failed','returning','rebook') ORDER BY j.id")?;
    let mut rows = stmt.query([site])?;
    while let Some(row) = rows.next()? {
        let period: String = row.get(3)?;
        let building: String = row.get(4)?;
        let stage: String = row.get(5)?;
        if let Some(driver) = row.get::<_, Option<i64>>(2)? {
            *load.entry(driver).or_default() += 1;
            if stage == "onway" {
                trips.insert((period, building), driver);
            }
        } else if stage == "waiting" {
            queue.push((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                period,
                building,
            ))
        }
    }
    if queue.is_empty() {
        return Err(Error::conflict("当前站点没有待接单任务"));
    }
    let mut roster = HashMap::new();
    let mut assigned = 0;
    for (job, parcel, period, building) in queue {
        if assigned >= 80 {
            break;
        }
        if !roster.contains_key(&period) {
            roster.insert(period.clone(), candidates(db, site, &period)?);
        }
        let key = (period.clone(), building);
        let same = trips.get(&key);
        let driver = roster[&period]
            .iter()
            .filter(|id| load.get(id).copied().unwrap_or(0) < 12)
            .min_by_key(|id| (Some(*id) != same, load.get(id).copied().unwrap_or(0), **id));
        let Some(&driver) = driver else { continue };
        db.execute("UPDATE jobs SET driver=?,stage='onway' WHERE id=? AND stage='waiting' AND finished IS NULL",params![driver,job])?;
        inform(
            db,
            parcel,
            "已分配配送员",
            &format!("{period} · 可在站点服务中查看进度"),
        )?;
        trips.insert(key, driver);
        *load.entry(driver).or_default() += 1;
        assigned += 1;
    }
    if assigned == 0 {
        return Err(Error::conflict(
            "当前时段没有可用配送员，请检查排班、权限及在途单量",
        ));
    }
    Ok(assigned)
}

pub(super) fn accept(db: &Connection, site: i64, id: i64, driver: i64) -> ApiResult<()> {
    let period: String = db
        .query_row("SELECT window FROM delivery WHERE job=?", [id], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_default();
    if !candidates(db, site, &period)?.contains(&driver) {
        return Err(Error::conflict("当前配送时段不在你的班次内"));
    }
    let count: i64 = db.query_row(
        "SELECT count(*) FROM jobs WHERE driver=? AND kind='delivery' AND finished IS NULL
        AND stage IN ('onway','failed','returning','rebook') AND id!=?",
        params![driver, id],
        |r| r.get(0),
    )?;
    if count >= 12 {
        return Err(Error::conflict("在途任务已达 12 件，请先完成现有配送"));
    }
    Ok(())
}

pub(super) fn change(db: &Connection, u: &User, c: &Request) -> ApiResult<()> {
    let (pid,site,stage,driver,owner):(i64,i64,String,Option<i64>,i64)=db.query_row(
        "SELECT j.parcel,j.site,j.stage,j.driver,p.recipient_id FROM jobs j JOIN parcels p ON p.id=j.parcel
         WHERE j.id=? AND j.kind='delivery'",[c.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    db.execute("INSERT OR IGNORE INTO delivery(job) VALUES(?)", [c.id])?;
    let (next, title, detail) = match (c.action.as_str(), stage.as_str()) {
        ("score", "done") => {
            allowed(u.id == owner)?;
            if !(1..=5).contains(&c.rating)
                || db.execute(
                    "UPDATE delivery SET rating=? WHERE job=? AND rating IS NULL",
                    params![c.rating, c.id],
                )? == 0
            {
                return Err(Error::conflict("请对已签收且未评价的配送打 1–5 分"));
            }
            return Ok(());
        }
        ("fail", "onway") => {
            allowed(u.role == "driver" && u.site == site && driver == Some(u.id))?;
            if !matches!(
                c.kind.as_str(),
                "无人接听" | "地址有误" | "无法通行" | "收件人拒收"
            ) {
                return Err(Error::bad("请选择未送达原因"));
            }
            db.execute(
                "UPDATE delivery SET reason=? WHERE job=?",
                params![c.kind, c.id],
            )?;
            if c.kind == "收件人拒收" {
                ("returning", "配送拒收", "包裹将退回原站点".into())
            } else {
                (
                    "failed",
                    "配送未成功",
                    format!("{}，请选择改约或回站自取", c.kind),
                )
            }
        }
        ("retry", "failed") => {
            allowed(u.role == "driver" && u.site == site && driver == Some(u.id))?;
            accept(db, site, c.id, u.id)?;
            db.execute("UPDATE delivery SET reason='' WHERE job=?", [c.id])?;
            ("onway", "配送员重新出发", "正在重新配送，请保持联系".into())
        }
        ("refuse", "onway" | "arrived" | "failed") => {
            allowed(u.id == owner)?;
            db.execute(
                "UPDATE delivery SET reason=? WHERE job=?",
                params![
                    if stage == "failed" {
                        "改为自取"
                    } else {
                        "收件人拒收"
                    },
                    c.id
                ],
            )?;
            (
                "returning",
                "已申请回站自取",
                "等待站点确认包裹退回，暂不可取件".into(),
            )
        }
        ("reschedule", "failed" | "waiting") => {
            allowed(u.id == owner)?;
            schedule(db, c.id, c)?;
            db.execute(
                "UPDATE jobs SET address=? WHERE id=?",
                params![c.body.trim(), c.id],
            )?;
            let waiting = stage == "waiting";
            (
                if waiting { "waiting" } else { "rebook" },
                "已改约配送",
                format!(
                    "{} · {}",
                    window(&c.window)?,
                    if waiting {
                        "等待配送员接单"
                    } else {
                        "退回站点后重新派单"
                    }
                ),
            )
        }
        ("back", "returning" | "failed" | "rebook" | "onway" | "arrived") => {
            allowed(manager(u, site))?;
            let tracking: String = db.query_row(
                "SELECT tracking FROM parcels WHERE id=? AND status='stored'",
                [pid],
                |r| r.get(0),
            )?;
            if !c.body.trim().eq_ignore_ascii_case(&tracking) {
                return Err(Error::bad("请核对退回实物上的运单号"));
            }
            if stage == "rebook" {
                db.execute("UPDATE jobs SET driver=NULL WHERE id=?", [c.id])?;
                ("waiting", "改约件已回站", "已按新时段重新排队".into())
            } else {
                db.execute(
                    "UPDATE parcels SET pickup_code=? WHERE id=?",
                    params![parcels::pickup_code(db)?, pid],
                )?;
                (
                    "returned",
                    "配送件已回站",
                    "请使用新取件码到原站点领取".into(),
                )
            }
        }
        _ => return Err(Error::conflict("当前进度不允许此操作，请刷新")),
    };
    let done = (next == "returned").then(|| timestamp(now()));
    db.execute(
        "UPDATE jobs SET stage=?,finished=? WHERE id=?",
        params![next, done, c.id],
    )?;
    inform(db, pid, title, &detail)
}

pub(super) fn escalate(db: &Connection, u: &User, c: &Request) -> ApiResult<()> {
    let (parcel,site,stage,linked,status,kind):(i64,i64,String,Option<i64>,String,String)=db.query_row(
        "SELECT p.id,t.site,t.stage,l.incident,p.status,t.kind FROM tickets t JOIN ticket_links l ON l.ticket=t.id
         JOIN parcels p ON p.id=l.parcel AND p.recipient_id=t.owner AND p.site_id=t.site WHERE t.id=?",
        [c.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
    allowed(manager(u, site))?;
    if stage == "done" || status == "closed" {
        return Err(Error::conflict("工单或包裹已经结案"));
    }
    let at = timestamp(now());
    let note = field(&c.body, "核查记录", 2, 400)?;
    if c.action == "escalate" {
        if linked.is_some() {
            return Err(Error::conflict("工单已转异常"));
        }
        operations::ensure_clear(db, parcel)?;
        let kind = if kind == "丢件申诉" {
            "丢失"
        } else {
            "其他"
        };
        db.execute("DELETE FROM passes WHERE parcel_id=?", [parcel])?;
        db.execute("INSERT INTO incidents(parcel_id,creator,kind,note,created_at,updated_at) VALUES(?,?,?,?,?5,?5)",
            params![parcel,u.id,kind,note,at])?;
        let incident = db.last_insert_rowid();
        db.execute(
            "UPDATE ticket_links SET incident=? WHERE ticket=?",
            params![incident, c.id],
        )?;
        db.execute(
            "UPDATE incidents SET stage='handling',progress=?,updated_at=? WHERE id=?",
            params![note, at, incident],
        )?;
    } else {
        let incident = linked.ok_or_else(|| Error::bad("该工单尚未转入异常"))?;
        match c.kind.as_str() {
            "恢复正常" => {}
            "退回快递" | "确认丢失" if status != "picked" => {
                db.execute(
                    "UPDATE parcels SET status='closed',pickup_code=NULL,closed_at=? WHERE id=?",
                    params![at, parcel],
                )?;
            }
            _ => return Err(Error::bad("请选择有效的处理结果")),
        }
        if db.execute("UPDATE incidents SET stage='resolved',result=?,outcome=?,updated_at=? WHERE id=? AND stage='handling'",params![note,c.kind,at,incident])?!=1{
            return Err(Error::conflict("该异常已处理"))
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn building_labels_do_not_contain_rooms() {
        assert_eq!(building("同大公寓第十二栋 305"), "同大公寓12栋");
        assert_eq!(building("东区学生宿舍 3 号楼 204"), "东区宿舍3栋");
        assert_eq!(building("同大南公寓十栋305"), "同大南10栋");
        assert_eq!(building("同大 5 栋 406"), "同大公寓5栋");
        assert_eq!(building("西区 1 号楼 201 王同学"), "西区宿舍1栋");
        assert_eq!(building("西区学生宿舍第四幢 301"), "西区宿舍4栋");
        assert_eq!(building("三里二栋 316"), "三里公寓2栋");
        assert_eq!(building("三里学生公寓 04 栋 305"), "三里公寓4栋");
        assert_eq!(building("三里园学生公寓第3号楼"), "三里公寓3栋");
        for address in ["松苑 1 栋 101", "松苑第01号楼 412", "松苑一幢 303"] {
            assert_eq!(building(address), "松苑1栋");
        }
        for address in [
            "梅苑 202",
            "宿舍 3 号门",
            "请打 17000000000",
            "宿舍123456栋",
        ] {
            assert!(building(address).is_empty());
        }
    }

    #[test]
    fn windows_are_bounded_and_expired_dates_are_rejected() {
        let slots = windows();
        assert_eq!(slots.first().map(String::as_str), Some(NOW));
        assert!((25..=29).contains(&slots.len()));
        assert!(window(slots.last().unwrap()).is_ok());
        assert!(window("2000-01-01 09:00–11:00").is_err());
        assert!(
            window(&format!(
                "{} 09:00–11:00",
                now().date_naive() + Duration::days(7)
            ))
            .is_err()
        );
    }
}
