//! All forecasts use completed days only. Neither a model binary nor generated
//! values are needed to chart observed traffic, pressure or service quality.
pub(crate) mod center;
use crate::{Api, ApiResult, Error, now, timestamp};
use axum::{Json, extract::Query};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct Range {
    site: Option<i64>,
}

pub async fn insights(api: Api, Query(range): Query<Range>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, u| {
        u.permit("reports")?;
        let admin = u.role == "admin";
        let id = range.site.unwrap_or(if admin { 1 } else { u.site });
        if !admin && (u.role != "manager" || id != u.site) {
            return Err(Error::forbidden());
        }
        let mut result = snapshot(db, id, 0, 24)?;
        let sites = db
            .prepare("SELECT id,campus||' · '||name FROM sites WHERE ?1 OR id=?2 ORDER BY id")?
            .query_map(params![admin, id], |r| {
                Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        result["sites"] = json!(sites);
        Ok(result)
    })
    .await
}

#[derive(Debug, Default, Clone)]
struct Day {
    received: i64,
    picked: i64,
    incoming: i64,
    outgoing: i64,
    closed: i64,
    people: i64,
    hours: [i64; 24],
}
impl Day {
    fn net(&self) -> i64 {
        self.received + self.incoming - self.outgoing - self.closed - self.picked
    }
    fn events(&self) -> i64 {
        self.received + self.incoming + self.outgoing + self.closed + self.picked
    }
}

const DAYS: usize = 42;
fn samples(
    db: &Connection,
    site: i64,
    today: NaiveDate,
    start_hour: i64,
    end_hour: i64,
) -> ApiResult<Vec<Day>> {
    let start = today - Duration::days(DAYS as i64);
    let mut days = vec![Day::default(); DAYS + 1];
    let index = |s: &str| {
        NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .ok()
            .map(|d| (d - start).num_days() as usize)
    };
    let bounds = params![
        site,
        start.to_string(),
        (today + Duration::days(1)).to_string()
    ];
    let mut stmt = db.prepare(
        "SELECT substr(at,1,10),sum(kind='received'),sum(kind='picked'),
                    sum(kind='incoming'),sum(kind='outgoing'),sum(kind='closed')
                    FROM station_flow WHERE site=?1 AND at>=?2 AND at<?3 GROUP BY 1",
    )?;
    let mut rows = stmt.query(bounds)?;
    while let Some(r) = rows.next()? {
        if let Some(i) = index(&r.get::<_, String>(0)?)
            && let Some(day) = days.get_mut(i)
        {
            day.received = r.get(1)?;
            day.picked = r.get(2)?;
            day.incoming = r.get(3)?;
            day.outgoing = r.get(4)?;
            day.closed = r.get(5)?;
        }
    }
    // Count distinct recipients, not pieces. Dorm delivery does not cause a station visit.
    let mut stmt=db.prepare("WITH visits AS MATERIALIZED (
           SELECT substr(picked_at,1,10) d, cast(substr(picked_at,12,2) AS INTEGER) h,recipient_id uid
           FROM parcels p WHERE site_id=?1 AND picked_at>=?2 AND picked_at<?3
           AND NOT EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND kind='delivery' AND stage='done'))
        SELECT d,-1,count(DISTINCT uid) FROM visits WHERE h>=?4 AND h<?5 GROUP BY d
        UNION ALL SELECT d,h,count(DISTINCT uid) FROM visits WHERE h>=?4 AND h<?5 GROUP BY d,h")?;
    let mut rows = stmt.query(params![
        site,
        start.to_string(),
        (today + Duration::days(1)).to_string(),
        start_hour,
        end_hour
    ])?;
    while let Some(r) = rows.next()? {
        if let Some(i) = index(&r.get::<_, String>(0)?)
            && let Some(day) = days.get_mut(i)
        {
            let hour: i64 = r.get(1)?;
            if hour == -1 {
                day.people = r.get(2)?
            } else if let Some(n) = day.hours.get_mut(hour as usize) {
                *n = r.get(2)?
            }
        }
    }
    Ok(days)
}

fn mean(data: &[i64]) -> f64 {
    data.iter().sum::<i64>() as f64 / data.len().max(1) as f64
}

// 'offset' counts days starting immediately after the last completed sample.
// Tomorrow has offset 2 because today's incomplete traffic is excluded.
fn predict(history: &[i64], offset: usize) -> (f64, f64) {
    let recent = &history[history.len().saturating_sub(14)..];
    let baseline = mean(recent);
    let mut peers = Vec::new();
    for (age, value) in history.iter().rev().enumerate() {
        if (age + offset).is_multiple_of(7) {
            peers.push(*value);
            if peers.len() == 4 {
                break;
            }
        }
    }
    let seasonal = if peers.is_empty() {
        baseline
    } else {
        mean(&peers) * 0.65 + mean(recent) * 0.35
    };
    (seasonal, baseline)
}

#[derive(Default)]
struct Validation {
    n: usize,
    weekday: f64,
    baseline: f64,
}
impl Validation {
    fn best(&self) -> bool {
        self.n < 7 || self.weekday <= self.baseline
    }
    fn error(&self, v: f64) -> Option<f64> {
        (self.n > 0).then(|| (v * 10. / self.n as f64).round() / 10.)
    }
}
fn validate(samples: &[i64]) -> Validation {
    let mut score = Validation::default();
    for i in samples.len().saturating_sub(14).max(15)..samples.len() {
        let (seasonal, baseline) = predict(&samples[..i - 1], 2);
        score.n += 1;
        score.weekday += (samples[i] as f64 - seasonal.round()).abs();
        score.baseline += (samples[i] as f64 - baseline.round()).abs();
    }
    score
}

// Hourly visits use the same day-of-week signal. Distinct accounts are
// counted separately within each hour, so hourly values need not sum to the day.
fn hourly(history: &[Day], offset: usize) -> (Option<usize>, Vec<i64>) {
    let mut peak = None;
    let mut greatest = 0.;
    let mut estimates = Vec::with_capacity(24);
    for hour in 0..24 {
        let visits: Vec<_> = history.iter().map(|d| d.hours[hour]).collect();
        let estimate = predict(&visits, offset).0;
        if estimate > greatest {
            greatest = estimate;
            peak = Some(hour);
        }
        estimates.push(estimate.round() as i64);
    }
    (peak, estimates)
}

fn capacity_risk(used: i64, capacity: i64, net: Option<f64>) -> (&'static str, Option<i64>) {
    let eta = if used >= capacity {
        Some(0)
    } else {
        net.filter(|v| *v > 0.)
            .map(|v| ((capacity - used) as f64 / v).ceil() as i64)
    };
    let risk = if used * 100 >= 90 * capacity || eta.is_some_and(|e| e <= 3) {
        "high"
    } else if used * 100 >= 75 * capacity || eta.is_some_and(|e| e <= 7) {
        "medium"
    } else if net.is_none() {
        "unknown"
    } else {
        "low"
    };
    (risk, eta)
}

pub(crate) fn snapshot(
    db: &Connection,
    site: i64,
    start_hour: i64,
    end_hour: i64,
) -> ApiResult<Value> {
    let now = now();
    let today = now.date_naive();
    let (name,capacity):(String,i64)=db.query_row(
        "SELECT campus||' · '||name,CASE WHEN id=1 THEN (SELECT count(*)*18 FROM rack_map) ELSE capacity END FROM sites WHERE id=?",
        [site],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let days = samples(db, site, today, start_hour, end_hour)?;
    let first = days.iter().position(|d| d.events() > 0).unwrap_or(DAYS);
    let history = &days[first..DAYS];
    let current = &days[DAYS];
    let people = history.iter().map(|d| d.people).collect::<Vec<_>>();
    let score = validate(&people);
    let ready = history.len() >= 14 && history.iter().rev().take(14).any(|d| d.people > 0);
    let mut forecast = vec![];
    for offset in 1..=7 {
        let date = today + Duration::days(offset as i64);
        let (weekday, baseline) = predict(&people, offset + 1);
        let predicted = if score.best() { weekday } else { baseline };
        let (peak, hours) = if ready && predicted.round() > 0. {
            hourly(history, offset + 1)
        } else {
            (None, Vec::new())
        };
        forecast.push(
            json!({"date":date.to_string(),"day":date.weekday().num_days_from_monday(),
            "people":ready.then_some(predicted.round() as i64),
            "peak":peak,"hours":hours,
            "weekday":ready.then_some(weekday.round() as i64),
            "baseline":ready.then_some(baseline.round() as i64)}),
        );
    }
    let (used,overdue,locker,delivery,moving,issues):(i64,i64,i64,i64,i64,i64)=db.query_row(
        "SELECT count(*),count(*) FILTER (WHERE p.received_at<?2 AND j.id IS NULL AND i.id IS NULL),
             count(*) FILTER(WHERE j.kind='locker'), count(*) FILTER(WHERE j.kind='delivery'),
             count(*) FILTER(WHERE j.kind='transfer'),count(i.id)
         FROM parcels p LEFT JOIN jobs j ON j.parcel=p.id AND j.finished IS NULL
             LEFT JOIN incidents i ON i.parcel_id=p.id AND i.stage!='resolved'
         WHERE p.site_id=?1 AND p.status='stored'",
         params![site,timestamp(now-Duration::hours(72))],
         |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
    let eligible: i64 = db.query_row(
        "SELECT count(*) FROM reminder_candidates WHERE site_id=?1 AND received_at<?2
         AND (last_sent IS NULL OR last_sent<?3)",
        params![
            site,
            timestamp(now - Duration::hours(72)),
            today.to_string()
        ],
        |r| r.get(0),
    )?;
    let (open,slow,rating,votes):(i64,i64,Option<f64>,i64)=db.query_row(
        "SELECT count(*) FILTER(WHERE stage!='done'),count(*) FILTER(WHERE stage!='done' AND at<?2),
                round(avg(rating) FILTER(WHERE updated>=?3),1),count(rating) FILTER(WHERE updated>=?3)
         FROM tickets WHERE site=?1",
         params![site,timestamp(now-Duration::hours(24)),(today-Duration::days(29)).to_string()],
         |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    let (late_tasks,late_boxes):(i64,i64)=db.query_row(
        "SELECT count(*) FILTER(WHERE kind!='locker' AND at<?2),
             count(*) FILTER(WHERE kind='locker' AND at<?3) FROM jobs WHERE site=?1 AND finished IS NULL",
        params![site,timestamp(now-Duration::hours(24)),timestamp(now-Duration::hours(72))],
        |r|Ok((r.get(0)?,r.get(1)?)))?;
    let daily_net = (history.len() >= 7)
        .then(|| history.iter().rev().take(7).map(Day::net).sum::<i64>() as f64 / 7.);
    let (risk, eta) = capacity_risk(used, capacity, daily_net);
    let free = (capacity - used).max(0);
    let mut actions = Vec::new();
    if matches!(risk, "high" | "medium") {
        actions.push(format!(
            "剩余 {free} 个货位，请核对今日交接单，优先安排邻站分流。"
        ))
    }
    if overdue > 0 {
        actions.push(format!(
            "有 {overdue} 件可自取包裹已超过 72 小时，今天还可人工提醒 {eligible} 件。"
        ))
    }
    if slow + late_tasks + late_boxes > 0 {
        actions.push(format!(
            "跟进 {slow} 张超时工单、{late_tasks} 项超时配送或调拨及 {late_boxes} 个滞留柜件。"
        ))
    }
    if issues > 0 {
        actions.push(format!(
            "请核实 {issues} 件异常在库包裹，处理完成后再安排交付。"
        ))
    }
    if let Some(hour) = forecast[0]["peak"].as_i64() {
        actions.push(format!("明天预计 {hour:02} 时段客流较多，可提前安排人手。"))
    }
    if actions.is_empty() {
        actions.push("目前没有需要优先处理的预警，请按常规班次核对交接与盘点。".to_string())
    }
    let summary = format!(
        "今日入库 {} 件，签收 {} 件，调入 {} 件，调出 {} 件，异常出库 {} 件。当前占用 {used} 个货位，剩余 {free} 个。",
        current.received, current.picked, current.incoming, current.outgoing, current.closed
    );
    let daily:Vec<Value>=(0..7).map(|i|{
        let d=&days[DAYS-i];
        json!({"date":(today-Duration::days(i as i64)).to_string(),"received":d.received,"picked":d.picked,"incoming":d.incoming,
        "outgoing":d.outgoing,"closed":d.closed,"net":d.net(),"people":d.people})
    }).collect();
    let outlook = match eta {
        Some(0) => "当前已满仓".to_owned(),
        Some(n) => format!("按近 7 个完整自然日净增量估算，约 {n} 天后满仓"),
        None if daily_net.is_some() => "近 7 个完整自然日库存未净增".to_owned(),
        None => "完整记录不足 7 天，暂不估算满仓时间".to_owned(),
    };
    let risk_label = match risk {
        "high" => "高风险",
        "medium" => "需关注",
        "low" => "平稳",
        _ => "样本不足",
    };
    let mut report = vec![
        format!("{name}  运营日报"),
        format!("统计截至 {}（北京时间）", now.format("%Y-%m-%d %H:%M")),
        summary.clone(),
        format!(
            "今日到站 {} 人，库存净变化 {:+} 件。容量{}，{outlook}。",
            current.people,
            current.net(),
            risk_label
        ),
        format!(
            "在库异常 {issues} 件，配送中 {delivery} 件，调拨中 {moving} 件，存柜 {locker} 件。"
        ),
        format!(
            "未结工单 {open} 张，其中超过 24 小时 {slow} 张。近 30 天工单评价 {votes} 条，平均分{}。",
            rating
                .map(|v| format!("{v:.1}"))
                .unwrap_or_else(|| "暂无".into())
        ),
        "值班建议".to_owned(),
    ];
    report.extend(
        actions
            .iter()
            .enumerate()
            .map(|(i, text)| format!("{}. {text}", i + 1)),
    );
    if ready {
        report.push("未来七天客流预测（按收件账号去重，排除宿舍配送）".to_string());
        for f in &forecast {
            let peak = f["peak"]
                .as_u64()
                .map(|h| format!("，高峰 {h:02}:00–{:02}:00", h + 1))
                .unwrap_or_default();
            report.push(format!(
                "{}  约 {} 人{peak}",
                f["date"].as_str().unwrap_or_default(),
                f["people"]
            ));
        }
        report.push(format!(
            "参考 {} 个完整自然日，采用{}。课表和假期变化可能影响实际到站人数。",
            history.len(),
            if score.best() {
                "同星期加权"
            } else {
                "14 日均值"
            }
        ));
        if let (Some(w), Some(b)) = (score.error(score.weekday), score.error(score.baseline)) {
            report.push(format!(
                "明日预测回测 {} 天，平均绝对误差为同星期加权 {w:.1} 人、14 日均值 {b:.1} 人。",
                score.n
            ));
        }
    } else {
        report.push("到站样本不足，暂不预测客流。".to_string());
    }
    Ok(json!({
        "report":report.join("\n"),"outlook":outlook,"eligible":eligible,
        "site":site,"name":name,"used":used,"capacity":capacity,"overdue":overdue,"risk":risk,"daysToFull":eta,
        "net":daily_net.map(|n|(n*10.).round()/10.),"tomorrow":forecast[0]["people"],"forecast":forecast,
        "summary":summary,"actions":actions,"daily":daily,"locker":locker,"moving":moving,"delivery":delivery,
        "issues":issues,"open":open,"slow":slow,"stale":late_tasks,"lateBoxes":late_boxes,"rating":rating,"votes":votes,
        "today":today.to_string(),"at":timestamp(now),"sampleDays":history.len(),
        "validation":{"n":score.n,"weekday":score.error(score.weekday),"baseline":score.error(score.baseline),"seasonal":score.best()}
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weekday_signal_and_rolling_backtest_do_not_use_future_samples() {
        let mut counts: Vec<_> = (0..29).map(|i| if i % 7 == 0 { 70 } else { 0 }).collect();
        let s = validate(&counts);
        assert_eq!(s.n, 14);
        assert!(s.weekday < s.baseline);
        assert_eq!(predict(&counts[..27], 2), (49., 10.));
        counts[28] = 100;
        assert!(validate(&counts).weekday > s.weekday);
        assert_eq!(predict(&counts[..27], 2), (49., 10.));
        assert_eq!(validate(&counts[..14]).n, 0);
    }
    #[test]
    fn occupancy_and_net_trend_both_drive_risk() {
        assert_eq!(capacity_risk(20, 100, None), ("unknown", None));
        assert_eq!(capacity_risk(20, 100, Some(-2.)), ("low", None));
        assert_eq!(capacity_risk(80, 100, Some(4.)), ("medium", Some(5)));
        assert_eq!(capacity_risk(95, 100, None), ("high", None));
        assert_eq!(capacity_risk(100, 100, None), ("high", Some(0)));
    }

    #[tokio::test]
    async fn branch_isolation_multi_hop_attribution_and_unique_visitors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("insights.db");
        crate::initialize(&path, false, Some("demo-test-1234")).unwrap();
        let db = crate::connect(&path).unwrap();
        db.execute_batch("
            INSERT INTO sites VALUES(2,'南校区','竹苑',20),(3,'西校区','西门',10);
            INSERT INTO users(username,password_hash,name,role,phone,email,dorm) VALUES
              ('manager','','经理','student','','',''),('one','','小周','student','','',''),('two','','小陈','student','','','');
            INSERT INTO staff VALUES(2,2,'manager');
            INSERT INTO sessions VALUES('branch',2,unixepoch()+120),('student',3,unixepoch()+120);
        ").unwrap();
        let api = |id: &str| Api {
            path: path.clone(),
            topic: "insights",
            token_hash: id.to_string(),
            behavior: rusqlite::TransactionBehavior::Deferred,
        };
        let branch = || insights(api("branch"), Query(Range { site: None }));
        let empty = branch().await.unwrap().0;
        assert!(empty["tomorrow"].is_null());
        assert_eq!(empty["risk"], "unknown");
        assert_eq!(empty["sites"].as_array().unwrap().len(), 1);
        for (role, site) in [("branch", 1), ("student", 2)] {
            assert_eq!(
                insights(api(role), Query(Range { site: Some(site) }))
                    .await
                    .unwrap_err()
                    .0,
                axum::http::StatusCode::FORBIDDEN
            );
        }
        // One parcel was received in site 3, passed through site 1 and was collected
        // in site 2 with another parcel from the same account. A third was delivered.
        let day = now().date_naive() - Duration::days(1);
        let at = format!("{day}T14:00:00.000+08:00");
        db.execute("INSERT INTO parcels(tracking,carrier,recipient_id,shelf,status,received_at,picked_at,site_id) VALUES
            ('WEST-001','顺丰',3,'S2-1','picked',?1,?1,2),
            ('SOUTH-01','顺丰',3,'S2-2','picked',?1,?1,2),
            ('SOUTH-02','顺丰',4,'S2-3','picked',?1,?1,2)",[&at]).unwrap();
        db.execute(
            "INSERT INTO jobs(parcel,site,dest,kind,stage,at,finished) VALUES
            (1,3,1,'transfer','done',?1,?1),(1,1,2,'transfer','done',?1,?1),
            (3,2,NULL,'delivery','done',?1,?1)",
            [&at],
        )
        .unwrap();
        let report = branch().await.unwrap().0;
        let row = &report["daily"][1];
        assert_eq!(row["received"], 2);
        assert_eq!(row["incoming"], 1);
        assert_eq!(row["picked"], 3);
        assert_eq!(row["people"], 1);
        assert_eq!(row["net"], 0);
        let middle = snapshot(&db, 1, 0, 24).unwrap();
        assert_eq!(middle["daily"][1]["received"], 0);
        assert_eq!(middle["daily"][1]["outgoing"], 1);
        assert_eq!(middle["daily"][1]["incoming"], 1);
        assert_eq!(snapshot(&db, 3, 0, 24).unwrap()["daily"][1]["received"], 1);
        let morning = samples(&db, 2, day, 8, 12).unwrap();
        assert_eq!(morning[DAYS].people, 0);
        assert_eq!(hourly(&morning, 1).0, None);
        assert_eq!(
            hourly(&samples(&db, 2, day, 12, 18).unwrap(), 1).0,
            Some(14)
        );
        db.execute("INSERT INTO staff_limits VALUES(2,'reports')", [])
            .unwrap();
        assert_eq!(
            branch().await.unwrap_err().0,
            axum::http::StatusCode::FORBIDDEN
        );
    }
}
