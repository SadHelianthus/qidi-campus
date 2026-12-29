//! Site metrics, staff scheduling and optional in-app reminders.
use crate::{Api, ApiResult, Error, Input, now, operations, timestamp};
use axum::{Json, extract::Query};
use chrono::{Duration, NaiveDate, Timelike};
use rusqlite::{Connection, Params, params};
use serde::Deserialize;
use serde_json::{Value, json};

fn rows(db: &Connection, sql: &str, args: impl Params) -> ApiResult<Vec<Value>> {
    let mut st = db.prepare_cached(sql)?;
    let data = st.query_map(args, |r| r.get::<_, String>(0))?;
    data.map(|s| serde_json::from_str(&s?).map_err(Error::internal))
        .collect()
}

pub async fn campus(api: Api) -> ApiResult<Json<Value>> {
    api.authenticated(|db, u| {
        if !matches!(u.role.as_str(), "admin" | "manager") {
            return Err(Error::forbidden());
        }
        u.permit("reports")?;
        let today = now().date_naive().to_string();
        let sites = rows(
            db,
            "SELECT json_object('id',id,'campus',campus,'name',name,
            'capacity',CASE WHEN id=1 THEN (SELECT count(*) * 18 FROM rack_map) ELSE capacity END,
            'used',(SELECT count(*) FROM parcels WHERE site_id=s.id AND status='stored'),
            'waiting',(SELECT count(*) FROM visits v JOIN visit_sites vs ON v.id=vs.visit WHERE vs.site=s.id AND v.day=?2 AND stage IN ('waiting','called')),
            'lockers',(SELECT count(*) FROM jobs WHERE site=s.id AND kind='locker' AND finished IS NULL),
            'issues',(SELECT count(*) FROM tickets WHERE site=s.id AND stage!='done'),
            'delivery',(SELECT count(*) FROM jobs WHERE site=s.id AND kind='delivery' AND finished IS NULL),
            'incoming',(SELECT count(*) FROM jobs WHERE dest=s.id AND kind='transfer' AND finished IS NULL),
            'outgoing',(SELECT count(*) FROM jobs WHERE site=s.id AND kind='transfer' AND finished IS NULL),
            'transfers',(SELECT count(*) FROM jobs WHERE (site=s.id OR dest=s.id) AND kind='transfer' AND finished IS NULL),
            'anchor',(SELECT anchor FROM hbeu_sites WHERE site=s.id),
            'staff',(SELECT count(*) FROM staff st JOIN users u ON u.id=st.user WHERE st.site=s.id AND u.enabled),
            'onDuty',(SELECT count(DISTINCT sh.employee) FROM shifts sh JOIN users u ON sh.employee=u.id WHERE sh.site=s.id AND day=?2 AND start<=?3 AND end>?3 AND u.enabled))
            FROM sites s WHERE ?1=0 OR id=?1 ORDER BY id",
            params![u.site, today, now().hour() * 60 + now().minute()],
        )?;
        // Do not include names, room numbers, tracking IDs or locker credentials in the map.
        let trips = rows(
            db,
            "WITH trips AS (
            SELECT j.site,j.dest,j.stage,j.kind,CASE
                WHEN instr(d.building,char(0))>0 THEN ''
                WHEN d.building GLOB '同大公寓[1-9]栋' OR d.building GLOB '同大公寓1[0-2]栋'
                OR d.building GLOB '同大南[1-9]栋' OR d.building='同大南10栋'
                OR d.building GLOB '东区宿舍[1-6]栋' OR d.building GLOB '[松竹兰桃]苑[1-6]栋'
                OR d.building GLOB '西区宿舍[1-4]栋' OR d.building GLOB '三里公寓[1-4]栋'
                THEN d.building
                WHEN d.building GLOB '西区[1-4]栋' OR d.building GLOB '西区学生宿舍[1-4]栋'
                THEN '西区宿舍'||substr(d.building,-2)
                WHEN d.building GLOB '三里[1-4]栋' OR d.building GLOB '三里学生公寓[1-4]栋'
                OR d.building GLOB '三里宿舍[1-4]栋' OR d.building GLOB '三里学生宿舍[1-4]栋'
                OR d.building GLOB '三里园学生公寓[1-4]栋'
                THEN '三里公寓'||substr(d.building,-2) ELSE '' END AS label
            FROM jobs j LEFT JOIN delivery d ON d.job=j.id WHERE j.finished IS NULL AND j.kind!='locker'
            AND (?1=0 OR site=?1 OR dest=?1))
            SELECT json_object('site',site,'dest',dest,'building',label,'stage',stage,'kind',kind,'count',count(*))
            FROM trips GROUP BY site,dest,label,stage,kind ORDER BY count(*) DESC,site,dest,label,stage,kind",
            [u.site],
        )?;
        Ok(json!({"sites":sites,"trips":trips}))
    })
    .await
}

#[derive(Deserialize)]
pub struct Filter {
    day: String,
    site: i64,
}
fn valid_date(day: &str) -> ApiResult<NaiveDate> {
    NaiveDate::parse_from_str(day, "%Y-%m-%d").map_err(|_| Error::bad("请选择正确日期"))
}

pub async fn team(api: Api, Query(q): Query<Filter>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        let site = q.site;
        if u.role != "admin" && site != u.site {
            return Err(Error::forbidden());
        }
        if u.role == "student" {
            return Err(Error::forbidden());
        }
        let day = valid_date(&q.day)?;
        if !db.query_row("SELECT EXISTS(SELECT 1 FROM sites WHERE id=?)",[site],|r| r.get::<_,bool>(0))?{return Err(Error::missing());}
        let self_only = if matches!(u.role.as_str(), "admin" | "manager") { 0 } else { u.id };
        let employees = rows(
            db,
            "SELECT json_object('id',user,'name',name,'role',duty,'enabled',enabled,
         'disabled',(SELECT json_group_array(permission) FROM staff_limits WHERE employee=user),
         'intake',coalesce((SELECT sum(amount) FROM employee_events WHERE site=?1 AND employee=user AND day=?2 AND kind='intake'),0),
         'pickup',coalesce((SELECT sum(amount) FROM employee_events WHERE site=?1 AND employee=user AND day=?2 AND kind='pickup'),0),
         'handoff',coalesce((SELECT sum(amount) FROM employee_events WHERE site=?1 AND employee=user AND day=?2 AND kind='handoff'),0),
         'tickets',coalesce((SELECT sum(amount) FROM employee_events WHERE site=?1 AND employee=user AND day=?2 AND kind='ticket'),0),
         'delivered',(SELECT count(*) FROM jobs WHERE jobs.site=?1 AND driver=user AND stage='done' AND substr(finished,1,10)=?2),
         'assigned',(SELECT count(*) FROM jobs WHERE jobs.site=?1 AND driver=user AND (substr(finished,1,10)=?2 OR (finished IS NULL AND substr(at,1,10)=?2))),
         'minutes',(SELECT round(avg((julianday(finished)-julianday(at))*1440),1) FROM jobs WHERE jobs.site=?1 AND driver=user AND stage='done' AND substr(finished,1,10)=?2),
         'rating',(SELECT round(avg(rating),1) FROM jobs JOIN delivery ON job=jobs.id WHERE jobs.site=?1 AND driver=user AND stage='done' AND substr(finished,1,10)=?2))
         FROM staff JOIN users ON user=users.id WHERE site=?1 AND (?3=0 OR user=?3) ORDER BY duty,user",
            params![site, day.to_string(), self_only],
        )?;
        let shifts = rows(
            db,
            "SELECT json_object('id',id,'employee',employee,'day',day,'start',start,'end',end)
          FROM shifts WHERE site=?1 AND day BETWEEN ?2 AND ?3 AND (?4=0 OR employee=?4) ORDER BY day,start",
            params![site, day.to_string(), (day + Duration::days(6)).to_string(), self_only],
        )?;
        let counts = rows(db, "SELECT json_object('complaints',count(*) FILTER(WHERE kind='投诉'),'total',count(*),'rating',round(avg(rating),1)) FROM tickets WHERE site=? AND substr(at,1,10)=?", params![site, day.to_string()])?;
        Ok(json!({"employees":employees,"shifts":shifts,"service":if self_only==0 {counts.first()}else{None}}))
    })
    .await
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Change {
    action: String,
    employee: i64,
    id: i64,
    day: String,
    start: i64,
    end: i64,
    disabled: Vec<String>,
}
pub async fn change(api: Api, Input(c): Input<Change>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        if !matches!(u.role.as_str(),"admin"|"manager"){return Err(Error::forbidden());}
        let (site, duty, enabled): (i64, String, bool) = db.query_row("SELECT site,duty,enabled FROM staff JOIN users ON user=users.id WHERE user=?", [c.employee], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        if u.role != "admin" && !(u.role == "manager" && site == u.site) {
            return Err(Error::forbidden());
        }
        u.permit("plan")?;
        let label = match c.action.as_str() {
            "limits" => {
                u.require_admin()?;
                if duty == "driver" && c.disabled.iter().any(|v| v == "manage_jobs") && db.query_row("SELECT EXISTS(SELECT 1 FROM jobs WHERE driver=? AND finished IS NULL)", [c.employee], |r| r.get::<_, bool>(0))? {
                    return Err(Error::conflict("请先完成或撤回该员工的配送任务"));
                }
                db.execute("DELETE FROM staff_limits WHERE employee=?", [c.employee])?;
                for key in &c.disabled {
                    if !matches!(key.as_str(), "manage_jobs" | "manage_stock" | "manage_queue" | "manage_tickets" | "reports" | "plan") {
                        return Err(Error::bad("未知权限"));
                    }
                    db.execute("INSERT OR IGNORE INTO staff_limits VALUES(?,?)", params![c.employee, key])?;
                }
                "设置权限"
            }
            "add" => {
                let day = valid_date(&c.day)?.to_string();
                if !enabled || c.start < 0 || c.end > 1440 || c.end <= c.start {
                    return Err(Error::bad("请选择启用的员工和有效时段"));
                }
                if db.execute(
                    "INSERT INTO shifts(employee,site,day,start,end) SELECT ?1,?2,?3,?4,?5 WHERE NOT EXISTS(SELECT 1 FROM shifts WHERE employee=?1 AND day=?3 AND start<?5 AND end>?4)",
                    params![c.employee, site, day, c.start, c.end],
                )? == 0
                {
                    return Err(Error::conflict("该时段已有排班"));
                }
                "安排班次"
            }
            "remove" => {
                if db.execute("DELETE FROM shifts WHERE id=? AND employee=? AND site=?", params![c.id, c.employee, site])? != 1 {
                    return Err(Error::missing());
                }
                "撤销班次"
            }
            _ => return Err(Error::bad("不支持的操作")),
        };
        operations::log(db, "员工管理", label, &format!("员工 #{}", c.employee), &if c.action == "limits" { format!("关闭 {}", c.disabled.join("、")) } else { format!("{} {}-{} #{}", c.day, c.start, c.end, c.id) })?;
        Ok(json!({"ok":true}))
    })
    .await
}
pub async fn preferences(api: Api) -> ApiResult<Json<Vec<String>>> {
    api.authenticated(|db, u| {
        Ok(db
            .prepare("SELECT kind FROM muted WHERE owner=?")?
            .query_map([u.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    })
    .await
}
pub async fn mute(api: Api, Input(kinds): Input<Vec<String>>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        db.execute("DELETE FROM muted WHERE owner=?", [u.id])?;
        for kind in kinds {
            if !matches!(
                kind.as_str(),
                "visit" | "locker" | "late" | "delivery" | "ticket" | "capacity"
            ) {
                return Err(Error::bad("未知提醒类型"));
            }
            db.execute(
                "INSERT OR IGNORE INTO muted VALUES(?,?)",
                params![u.id, kind],
            )?;
        }
        Ok(json!({"ok":true}))
    })
    .await
}

// Only generate scheduled messages once per object and day. No outbound notifications.
pub fn alerts(db: &Connection) -> ApiResult<()> {
    alerts_at(db, now())
}

fn alerts_at(db: &Connection, time: chrono::DateTime<chrono::FixedOffset>) -> ApiResult<()> {
    let day = time.date_naive().to_string();
    let min = time.hour() * 60 + time.minute();
    let mut stmt = db.prepare(
        "SELECT owner,'visit',v.id,'预约即将开始',s.name||' · '||printf('%02d:%02d',slot/60,slot%60)||'，请留意叫号。',0,vs.site
     FROM visits v JOIN visit_sites vs ON v.id=vs.visit JOIN sites s ON s.id=vs.site WHERE v.day=?1 AND stage='booked' AND slot BETWEEN ?2 AND ?2+30
     UNION ALL SELECT p.recipient_id,'delivery',j.id,'配送时段即将开始',p.tracking||' · '||d.window||'，请留意配送消息。',p.id,j.site
     FROM jobs j JOIN delivery d ON d.job=j.id JOIN parcels p ON j.parcel=p.id
     WHERE j.stage='onway' AND j.finished IS NULL AND substr(d.window,1,10)=?1
     AND (CAST(substr(d.window,12,2) AS INTEGER)*60) BETWEEN ?2 AND ?2+15
     UNION ALL SELECT recipient_id,'locker',j.id,'智能柜取件提醒',tracking||' 已存柜满 24 小时，请及时领取。',p.id,j.site FROM jobs j JOIN parcels p ON p.id=j.parcel WHERE stage='locked' AND j.at<=?3
     UNION ALL SELECT recipient_id,'late',p.id,'滞留包裹提醒',tracking||' 已入库超过 72 小时。',p.id,p.site_id FROM parcels p WHERE status='stored' AND p.received_at<=?4 AND NOT EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND finished IS NULL) AND NOT EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved')
     UNION ALL SELECT u.id,'capacity',s.id,'站点容量预警',s.campus||' · '||s.name||' 的货位使用率已达到 85%，请检查库存。',0,s.id
     FROM sites s CROSS JOIN users u WHERE u.enabled AND (u.role='admin' OR EXISTS(SELECT 1 FROM staff WHERE user=u.id AND duty='manager' AND site=s.id)) AND
     (SELECT count(*) FROM parcels WHERE site_id=s.id AND status='stored')>=0.85*(CASE WHEN s.id=1 THEN (SELECT count(*)*18 FROM rack_map) ELSE s.capacity END)",
    )?;
    let pending = stmt.query_map(
        params![
            day,
            min,
            timestamp(time - Duration::hours(24)),
            timestamp(time - Duration::hours(72))
        ],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        },
    )?;
    for item in pending {
        let (owner, kind, object, title, body, target, site) = item?;
        if db.execute("INSERT OR IGNORE INTO sent_alerts SELECT ?1,?2,?3,?4 WHERE EXISTS(SELECT 1 FROM users WHERE id=?1 AND enabled) AND NOT EXISTS(SELECT 1 FROM muted WHERE owner=?1 AND kind=?2)", params![owner, kind, object, day])? == 1 {
            crate::messages::send(db, owner, if target == 0 { "notice" } else { "parcel" }, target, &title, &body)?;
            if target==0 {db.execute("INSERT INTO alert_station(message,site) VALUES(?,?)",params![db.last_insert_rowid(),site])?;}
        }
    }
    db.execute(
        "DELETE FROM sent_alerts WHERE day<?",
        [(time.date_naive() - Duration::days(7)).to_string()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use rusqlite::TransactionBehavior;
    use tempfile::TempDir;

    // Use the full migrations, including the message and station triggers.
    fn fixture() -> (TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("campus.sqlite3");
        crate::initialize(&path, false, Some("test-campus-1234")).unwrap();
        let db = crate::connect(&path).unwrap();
        db.execute_batch("
            INSERT INTO sites VALUES(2,'北校区','北站',4),(3,'西校区','西站',12);
            INSERT INTO users(username,password_hash,name,role,phone,email,dorm) VALUES
            ('student','','学生','student','','',''),('north','','北站长','student','','',''),
            ('west','','西站长','student','','',''),('driver','','配送员','student','','','');
            INSERT INTO staff VALUES(3,2,'manager'),(4,3,'manager'),(5,2,'driver');
            INSERT INTO sessions SELECT username,id,unixepoch()+300 FROM users;
            INSERT INTO visits VALUES(1,2,'2026-03-01',540,1,'booked',NULL,NULL,NULL);
            INSERT INTO visit_sites VALUES(1,2,'2026-03-01',1);
            INSERT INTO parcels(tracking,carrier,recipient_id,shelf,pickup_code,status,received_at,site_id) VALUES
            ('LATE','顺丰',2,'S2-1','123451','stored','2026-02-26T08:44:59.000+08:00',2),
            ('BOX','顺丰',2,'S2-2','123452','stored','2026-02-24T08:45:00.000+08:00',2),
            ('ROOM','顺丰',2,'S2-3','123453','stored','2026-02-24T08:45:00.000+08:00',2),
            ('ISSUE','顺丰',2,'S2-4','123454','stored','2026-02-24T08:45:00.000+08:00',2);
            INSERT INTO incidents(parcel_id,creator,kind,note,created_at,updated_at) VALUES(4,3,'破损','','2026-02-27','2026-02-27');
            INSERT INTO jobs(parcel,site,kind,stage,at) VALUES
            (2,2,'locker','locked','2026-02-28T08:45:00.000+08:00'),
            (3,2,'delivery','onway','2026-03-01T08:00:00.000+08:00');
            INSERT INTO delivery(job,window,building) VALUES(2,'2026-03-01 09:00–11:00','松苑2栋');
        ").unwrap();
        (dir, db)
    }

    fn api(dir: &TempDir, login: &str) -> Api {
        Api {
            path: dir.path().join("campus.sqlite3"),
            token_hash: login.to_owned(),
            topic: "preferences",
            behavior: TransactionBehavior::Immediate,
        }
    }

    fn tick(db: &Connection, time: &str) {
        let tx = db.unchecked_transaction().unwrap();
        alerts_at(&tx, chrono::DateTime::parse_from_rfc3339(time).unwrap()).unwrap();
        tx.commit().unwrap();
    }

    fn messages(db: &Connection) -> Vec<Value> {
        rows(db, "SELECT json_array(user_id,title,target_id,site) FROM messages LEFT JOIN alert_station ON message=messages.id ORDER BY user_id,title", []).unwrap()
    }

    #[test]
    fn alerts_follow_local_windows_and_deduplicate_per_owner_object_and_day() {
        let (_dir, db) = fixture();
        tick(&db, "2026-03-01T08:29:00+08:00");
        assert_eq!(
            Value::Array(messages(&db)),
            json!([[1, "站点容量预警", 0, 2], [3, "站点容量预警", 0, 2]])
        );
        tick(&db, "2026-03-01T08:30:00+08:00");
        assert_eq!(messages(&db)[1], json!([2, "预约即将开始", 0, 2]));
        tick(&db, "2026-03-01T08:44:00+08:00");
        assert_eq!(messages(&db).len(), 3);
        tick(&db, "2026-03-01T08:45:00+08:00");
        tick(&db, "2026-03-01T08:46:00+08:00");
        assert_eq!(
            Value::Array(messages(&db)),
            json!([
                [1, "站点容量预警", 0, 2],
                [2, "智能柜取件提醒", 2, null],
                [2, "滞留包裹提醒", 1, null],
                [2, "配送时段即将开始", 3, null],
                [2, "预约即将开始", 0, 2],
                [3, "站点容量预警", 0, 2]
            ])
        );
        tick(&db, "2026-03-02T00:00:00+08:00");
        assert_eq!(messages(&db).len(), 10);
    }

    #[tokio::test]
    async fn muted_alerts_do_not_consume_quota_or_suppress_mandatory_messages() {
        let (dir, db) = fixture();
        let kinds = ["visit", "late", "locker", "delivery", "ticket"]
            .map(str::to_owned)
            .to_vec();
        let _ = mute(api(&dir, "student"), Input(kinds)).await.unwrap();
        let _ = mute(api(&dir, "north"), Input(vec!["capacity".into()]))
            .await
            .unwrap();
        assert_eq!(
            mute(api(&dir, "student"), Input(vec!["invalid".into()]))
                .await
                .unwrap_err()
                .0,
            StatusCode::BAD_REQUEST
        );
        tick(&db, "2026-03-01T08:45:00+08:00");
        crate::messages::send(&db, 2, "notice", -1, "工单已办结", "").unwrap();
        crate::messages::send(&db, 2, "parcel", 3, "配送已送达", "").unwrap();
        crate::messages::send(&db, 2, "parcel", 3, "配送未成功", "").unwrap();
        assert_eq!(
            Value::Array(messages(&db)),
            json!([[1, "站点容量预警", 0, 2], [2, "配送未成功", 3, null]])
        );
        let _ = mute(api(&dir, "student"), Input(vec![])).await.unwrap();
        tick(&db, "2026-03-01T08:46:00+08:00");
        assert_eq!(messages(&db).len(), 6);
    }

    #[tokio::test]
    async fn managers_only_see_their_station_and_anonymised_trips() {
        let (dir, db) = fixture();
        db.execute_batch("
            UPDATE jobs SET address='学生姓名 302室',token='private' WHERE id=2;
            INSERT INTO jobs(parcel,site,kind,stage,driver,at,finished) VALUES
              (1,3,'delivery','done',5,'2026-03-01T08:00:00.000+08:00','2026-03-01T08:20:00.000+08:00');
            INSERT INTO employee_events(employee,site,day,kind,amount) VALUES
              (5,2,'2026-03-01','pickup',2),(5,3,'2026-03-01','pickup',99);
        ").unwrap();
        let north = campus(api(&dir, "north")).await.unwrap().0;
        assert_eq!(north["sites"].as_array().unwrap().len(), 1);
        assert_eq!(north["sites"][0]["id"], 2);
        assert_eq!(
            north["trips"],
            json!([{"site":2,"dest":null,"building":"松苑2栋","stage":"onway","kind":"delivery","count":1}])
        );
        for (label, expected) in [
            ("同大公寓12栋", "同大公寓12栋"),
            ("同大南10栋", "同大南10栋"),
            ("东区宿舍6栋", "东区宿舍6栋"),
            ("西区宿舍4栋", "西区宿舍4栋"),
            ("西区1栋", "西区宿舍1栋"),
            ("西区学生宿舍2栋", "西区宿舍2栋"),
            ("三里公寓4栋", "三里公寓4栋"),
            ("三里学生公寓3栋", "三里公寓3栋"),
            ("三里1栋", "三里公寓1栋"),
        ] {
            db.execute("UPDATE delivery SET building=?", [label])
                .unwrap();
            assert_eq!(
                campus(api(&dir, "north")).await.unwrap().0["trips"][0]["building"],
                expected
            );
        }
        for label in [
            "同大公寓12栋302室",
            "东区宿舍302栋",
            "同大南11栋",
            "西区宿舍5栋",
            "西区学生宿舍2栋王同学",
            "三里公寓0栋",
            "三里5栋",
            "三里公寓1栋\0姓名302室",
            "王同学三里公寓3栋",
            "三里学生公寓4栋401",
        ] {
            db.execute("UPDATE delivery SET building=?", [label])
                .unwrap();
            assert_eq!(
                campus(api(&dir, "north")).await.unwrap().0["trips"][0]["building"],
                ""
            );
        }
        db.execute("UPDATE delivery SET building='姓名302室'", [])
            .unwrap();
        assert_eq!(
            campus(api(&dir, "north")).await.unwrap().0["trips"][0]["building"],
            ""
        );
        assert_eq!(
            campus(api(&dir, "west")).await.unwrap().0["trips"],
            json!([])
        );
        assert_eq!(
            campus(api(&dir, "driver")).await.unwrap_err().0,
            StatusCode::FORBIDDEN
        );
        let filter = |site| {
            Query(Filter {
                day: "2026-03-01".into(),
                site,
            })
        };
        assert_eq!(
            team(api(&dir, "west"), filter(2)).await.unwrap_err().0,
            StatusCode::FORBIDDEN
        );
        let me = team(api(&dir, "driver"), filter(2)).await.unwrap().0;
        assert_eq!(me["employees"].as_array().unwrap().len(), 1);
        assert!(me["service"].is_null());
        assert_eq!(me["employees"][0]["pickup"], 2);
        assert_eq!(me["employees"][0]["delivered"], 0);
        assert_eq!(me["employees"][0]["assigned"], 0);
        assert!(me["employees"][0]["minutes"].is_null());
    }
}
