//! One read transaction per report. Only station aggregates leave SQLite. Historical
//! totals are reconstructed from recorded flow, never from today's inventory.
use super::{DAYS, Day, hourly, predict, validate};
use crate::{Api, ApiResult, Error, now, timestamp};
use axum::Json;
use chrono::{Duration, NaiveDate};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub async fn summary(api: Api) -> ApiResult<Json<Value>> {
    api.authenticated(|db, u| {
        u.require_admin()?;
        u.permit("reports")?;
        load(db, None)
    })
    .await
}

#[derive(Default, Clone)]
struct Record {
    day: Day,
    afternoon: i64,
    outside: i64,
}

// Require two weeks of completed days and a recent event of this kind. The
// weekday / rolling mean choice uses past errors for the same two-day horizon.
fn estimate(series: &[i64]) -> (Option<i64>, Option<f64>, bool) {
    if series.len() < 14 || !series.iter().rev().take(14).any(|v| *v > 0) {
        return (None, None, false);
    }
    let score = validate(series);
    let (weekday, mean) = predict(series, 2);
    let (value, error) = if score.best() {
        (weekday, score.weekday)
    } else {
        (mean, score.baseline)
    };
    (Some(value.round() as i64), score.error(error), score.best())
}

fn plan(history: &[Record], opens: i64, closes: i64, shifts: &[(i64, i64)]) -> Value {
    let arrivals: Vec<_> = history.iter().map(|r| r.day.received).collect();
    let afternoons: Vec<_> = history.iter().map(|r| r.afternoon).collect();
    let visitors: Vec<_> = history.iter().map(|r| r.day.people).collect();
    let (total, mae, weekday) = estimate(&arrivals);
    let (afternoon, _, _) = estimate(&afternoons);
    // Independent model selection must not put a window above its full-day estimate.
    let afternoon = afternoon.zip(total).map(|(part, all)| part.min(all));
    let (people, _, _) = estimate(&visitors);
    let days: Vec<_> = history.iter().map(|r| r.day.clone()).collect();
    let (_, hours) = hourly(&days, 2);
    let peak = hours
        .iter()
        .enumerate()
        .filter(|(hour, n)| {
            let h = (*hour as i64) * 60;
            people.is_some_and(|p| p > 0) && **n > 0 && h < closes && h + 60 > opens
        })
        .max_by_key(|(h, n)| (**n, std::cmp::Reverse(*h)))
        .map(|(h, n)| {
            let start = opens.max(h as i64 * 60);
            let end = closes.min(h as i64 * 60 + 60);
            let scheduled = shifts
                .iter()
                .filter(|(a, b)| *a <= start && *b >= end)
                .count() as i64;
            // 3 minutes per visitor is an explicit planning assumption, not a measured SLA.
            let needed = (n * 3 + end - start - 1) / (end - start);
            json!({"start":start,"end":end,"visits":n,"needed":needed,"scheduled":scheduled,
            "gap":(needed-scheduled).max(0)})
        });
    json!({"samples":history.len(),"total":total,"mae":mae,"weekday":weekday,
        "afternoon":afternoon,"people":people,"peak":peak})
}

type History = BTreeMap<i64, Vec<Record>>;
fn records(db: &Connection, today: NaiveDate, site: Option<i64>) -> ApiResult<History> {
    let first = today - Duration::days(DAYS as i64);
    let mut results = History::new();
    let bounds = params![
        first.to_string(),
        (today + Duration::days(1)).to_string(),
        site
    ];
    let mut flow = db.prepare(
        "SELECT site,substr(at,1,10),sum(kind='received'),sum(kind='picked'),
         sum(kind='incoming'),sum(kind='outgoing'),sum(kind='closed'),
         sum(kind='received' AND substr(at,12,2)>='12' AND substr(at,12,2)<'18')
         FROM station_flow WHERE at>=?1 AND at<?2 AND (?3 IS NULL OR site=?3) GROUP BY 1,2",
    )?;
    let mut rows = flow.query(bounds)?;
    let index = |s: &str| {
        NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .ok()
            .map(|d| (d - first).num_days() as usize)
    };
    while let Some(r) = rows.next()? {
        let Some(i) = index(&r.get::<_, String>(1)?) else {
            continue;
        };
        let items = results
            .entry(r.get(0)?)
            .or_insert_with(|| vec![Record::default(); DAYS + 1]);
        if let Some(item) = items.get_mut(i) {
            item.day.received = r.get(2)?;
            item.day.picked = r.get(3)?;
            item.day.incoming = r.get(4)?;
            item.day.outgoing = r.get(5)?;
            item.day.closed = r.get(6)?;
            item.afternoon = r.get(7)?;
        }
    }
    // Count distinct visitors separately each day and hour. A delivery or locker
    // pickup after closing is not evidence of a staffed-window exception.
    let mut visits=db.prepare(
        "WITH seen AS MATERIALIZED (
          SELECT p.site_id site,substr(p.picked_at,1,10) d,cast(substr(p.picked_at,12,2) AS INTEGER) h,
            p.recipient_id uid,
            ((cast(substr(p.picked_at,12,2) AS INTEGER)*60+cast(substr(p.picked_at,15,2) AS INTEGER))
            NOT BETWEEN b.opens AND b.closes-1 AND NOT EXISTS(
              SELECT 1 FROM jobs WHERE parcel=p.id AND kind='locker' AND stage='done')) outside
          FROM parcels p JOIN branch_hours b ON p.site_id=b.site
          WHERE picked_at>=?1 AND picked_at<?2 AND (?3 IS NULL OR p.site_id=?3)
          AND NOT EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND kind='delivery' AND stage='done'))
          SELECT site,d,-1,count(DISTINCT uid),sum(outside) FROM seen GROUP BY site,d
          UNION ALL SELECT site,d,h,count(DISTINCT uid),0 FROM seen GROUP BY site,d,h")?;
    let mut rows = visits.query(bounds)?;
    while let Some(r) = rows.next()? {
        let Some(i) = index(&r.get::<_, String>(1)?) else {
            continue;
        };
        if let Some(day) = results
            .get_mut(&r.get::<_, i64>(0)?)
            .and_then(|items| items.get_mut(i))
        {
            let h: i64 = r.get(2)?;
            if h < 0 {
                day.day.people = r.get(3)?;
                day.outside = r.get(4)?;
            } else if let Some(v) = day.day.hours.get_mut(h as usize) {
                *v = r.get(3)?;
            }
        }
    }
    Ok(results)
}

// Run at startup and on each daily backup check. If the application slept
// through midnight, only the previous completed day is frozen. Earlier days
// without a snapshot are labelled as reconstructed on the client.
pub(crate) fn archive(db: &mut Connection) -> ApiResult<()> {
    let at = now();
    let yesterday = at.date_naive() - Duration::days(1);
    let key = yesterday.to_string();
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM ops_daily WHERE day=?1)",
        [&key],
        |row| row.get::<_, bool>(0),
    )? {
        return Ok(());
    }
    let tx = db.transaction()?;
    let mut series = records(&tx, yesterday, None)?;
    let ids = tx
        .prepare("SELECT id FROM sites")?
        .query_map([], |r| r.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids {
        let rec = series
            .remove(&id)
            .and_then(|mut rows| rows.pop())
            .unwrap_or_default();
        let d = rec.day;
        tx.execute("INSERT INTO ops_daily(day,site,received,picked,visits,incoming,outgoing,closed,outside,captured)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10) ON CONFLICT(day,site) DO NOTHING",
            params![key,id,d.received,d.picked,d.people,d.incoming,d.outgoing,d.closed,rec.outside,timestamp(at)])?;
    }
    tx.execute(
        "DELETE FROM ops_daily WHERE day<?1",
        [(yesterday - Duration::days(12)).to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

fn archived(
    db: &Connection,
    today: NaiveDate,
    site: Option<i64>,
) -> ApiResult<BTreeMap<(i64, String), Value>> {
    let mut q = db.prepare(
        "SELECT day,site,received,picked,visits,incoming,outgoing,closed,outside,captured
        FROM ops_daily WHERE day>=?1 AND day<?2 AND (?3 IS NULL OR site=?3)",
    )?;
    let mut rows = q.query(params![
        (today - Duration::days(13)).to_string(),
        today.to_string(),
        site
    ])?;
    let mut result = BTreeMap::new();
    while let Some(r) = rows.next()? {
        let date = r.get::<_, String>(0)?;
        let day = Day {
            received: r.get(2)?,
            picked: r.get(3)?,
            people: r.get(4)?,
            incoming: r.get(5)?,
            outgoing: r.get(6)?,
            closed: r.get(7)?,
            ..Default::default()
        };
        result.insert((r.get(1)?,date.clone()), json!({"date":date,"received":day.received,"picked":day.picked,"visits":day.people,"incoming":day.incoming,"outgoing":day.outgoing,"closed":day.closed,"net":day.net(),"outside":r.get::<_,i64>(8)?,"captured":r.get::<_,String>(9)?}));
    }
    Ok(result)
}

pub(crate) fn load(db: &Connection, site: Option<i64>) -> ApiResult<Value> {
    let at = now();
    let today = at.date_naive();
    let tomorrow = (today + Duration::days(1)).to_string();
    let mut series = records(db, today, site)?;
    let mut past = archived(db, today, site)?;
    let mut shifts = BTreeMap::<i64, Vec<(i64, i64)>>::new();
    let mut roster = db.prepare(
        "SELECT sh.site,sh.start,sh.end FROM shifts sh
        JOIN users u ON u.id=sh.employee JOIN staff f ON f.user=u.id
        WHERE day=?1 AND u.enabled AND f.duty!='driver' AND f.site=sh.site
        AND NOT EXISTS(SELECT 1 FROM staff_limits WHERE employee=u.id AND permission='manage_stock')
        AND (?2 IS NULL OR sh.site=?2)",
    )?;
    let mut entries = roster.query(params![tomorrow, site])?;
    while let Some(r) = entries.next()? {
        shifts
            .entry(r.get(0)?)
            .or_default()
            .push((r.get(1)?, r.get(2)?));
    }
    let mut query=db.prepare(
        "WITH stock AS (
           SELECT p.site_id site,count(*) used,
              sum(p.received_at<?1 AND j.id IS NULL AND i.id IS NULL) late,
              sum(j.kind='transfer') outbound
           FROM parcels p LEFT JOIN jobs j ON j.parcel=p.id AND j.finished IS NULL
              LEFT JOIN incidents i ON i.parcel_id=p.id AND i.stage!='resolved'
           WHERE p.status='stored' AND (?2 IS NULL OR p.site_id=?2) GROUP BY p.site_id
        ), counts AS (
           SELECT b.site,s.report,row_number() OVER(PARTITION BY b.site,s.rack ORDER BY s.id DESC) AS idx
           FROM stock_checks s JOIN branch_checks b ON b.record=s.id
           WHERE s.checked_at>=?3 AND json_valid(s.report) AND (?2 IS NULL OR b.site=?2)
        )
        SELECT s.id,s.campus,s.name,CASE WHEN s.id=1 THEN (SELECT count(*)*18 FROM rack_map) ELSE s.capacity END,
          b.opens,b.closes,coalesce(t.used,0),coalesce(t.late,0),coalesce(t.outbound,0),
          (SELECT count(*) FROM jobs WHERE dest=s.id AND kind='transfer' AND finished IS NULL),
          (SELECT count(*) FROM visits v JOIN visit_sites vs ON vs.visit=v.id
           WHERE vs.site=s.id AND v.day=?4 AND v.stage IN ('waiting','called')),
          (SELECT count(*) FROM incidents i JOIN parcels p ON i.parcel_id=p.id WHERE p.site_id=s.id AND i.stage!='resolved'),
          (SELECT count(*) FROM counts WHERE site=s.id AND idx=1 AND
             (json_array_length(report,'$.missing')>0 OR json_array_length(report,'$.extra')>0)),
          (SELECT count(*) FROM tickets WHERE site=s.id AND stage!='done' AND at<?5)
        FROM sites s JOIN branch_hours b ON s.id=b.site LEFT JOIN stock t ON s.id=t.site
        WHERE ?2 IS NULL OR s.id=?2 ORDER BY s.id")?;
    let mut rows = query.query(params![
        timestamp(at - Duration::hours(72)),
        site,
        timestamp(at - Duration::days(7)),
        today.to_string(),
        timestamp(at - Duration::hours(24))
    ])?;
    let mut sites = vec![];
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        let items = series
            .remove(&id)
            .unwrap_or_else(|| vec![Record::default(); DAYS + 1]);
        let first = items
            .iter()
            .position(|r| r.day.events() > 0)
            .unwrap_or(DAYS);
        let history = &items[first..DAYS];
        let forecast = plan(
            history,
            r.get(4)?,
            r.get(5)?,
            shifts.get(&id).map(Vec::as_slice).unwrap_or_default(),
        );
        let daily:Vec<_>=items.iter().rev().take(14).enumerate().map(|(i,rec)|{
            let day=&rec.day;
            let date=(today-Duration::days(i as i64)).to_string();
            if let Some(snapshot)=past.remove(&(id,date.clone())) {return snapshot}
            json!({"date":date,"received":day.received,
                "picked":day.picked,"visits":day.people,"incoming":day.incoming,"outgoing":day.outgoing,"closed":day.closed,
                "net":day.net(),"outside":rec.outside})
        }).collect();
        sites.push(json!({"id":id,"name":r.get::<_,String>(2)?,"campus":r.get::<_,String>(1)?,
            "capacity":r.get::<_,i64>(3)?,"used":r.get::<_,i64>(6)?,"late":r.get::<_,i64>(7)?,
            "outgoing":r.get::<_,i64>(8)?,"incoming":r.get::<_,i64>(9)?,"waiting":r.get::<_,i64>(10)?,
            "issues":r.get::<_,i64>(11)?,"discrepancies":r.get::<_,i64>(12)?,"slow":r.get::<_,i64>(13)?,
            "forecast":forecast,"daily":daily}));
    }
    if sites.is_empty() {
        return Err(Error::missing());
    }
    // Eligibility grouped by carrier only. Never send parcel or student identifiers.
    let mut eligible=db.prepare(
        "SELECT p.site_id,p.carrier,count(*) FROM parcels p WHERE p.status='stored' AND (?1 IS NULL OR p.site_id=?1)
        AND NOT EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND finished IS NULL)
        AND NOT EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved')
        AND NOT EXISTS(SELECT 1 FROM visit_items vi JOIN visits v ON vi.visit=v.id
            WHERE vi.parcel=p.id AND v.day>=?2 AND v.stage IN ('booked','waiting','called'))
        GROUP BY p.site_id,p.carrier ORDER BY p.site_id,p.carrier")?;
    let stock = eligible
        .query_map(params![site, today.to_string()], |r| {
            Ok(json!({
        "site":r.get::<_,i64>(0)?,"carrier":r.get::<_,String>(1)?,"quantity":r.get::<_,i64>(2)?}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"at":timestamp(at),"tomorrow":tomorrow,"sites":sites,"stock":stock}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_freezes_yesterday_without_modifying_inventory() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("archive.sqlite3");
        crate::initialize(&path, true, None).unwrap();
        let mut db = crate::connect(&path).unwrap();
        let before = load(&db, None).unwrap();
        let day = before["sites"][0]["daily"][1]["date"].clone();
        assert!(before["sites"][0]["daily"][1]["captured"].is_null());
        archive(&mut db).unwrap();
        let after = load(&db, None).unwrap();
        assert_eq!(before["stock"], after["stock"]);
        for (i, site) in after["sites"].as_array().unwrap().iter().enumerate() {
            let saved = &site["daily"][1];
            assert!(saved["captured"].is_string());
            assert_eq!(saved["date"], day);
            for key in [
                "received", "picked", "visits", "incoming", "outgoing", "net", "closed", "outside",
            ] {
                assert_eq!(before["sites"][i]["daily"][1][key], saved[key]);
            }
        }
        archive(&mut db).unwrap();
        assert_eq!(load(&db, None).unwrap()["sites"], after["sites"]);
        assert_eq!(
            load(&db, Some(1)).unwrap()["sites"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn sparse_and_unstaffed_windows() {
        let mut r = Record::default();
        r.day.received = 34;
        r.afternoon = 15;
        r.day.people = 24;
        r.day.hours[9] = 24;
        let records = vec![r; 28];
        let base = plan(&records[..13], 510, 1200, &[]);
        assert!(base["total"].is_null());
        let expected = plan(&records, 570, 1200, &[(570, 600), (580, 600)]);
        assert_eq!(expected["total"], 34);
        assert_eq!(expected["afternoon"], 15);
        assert_eq!(expected["peak"]["visits"], 24);
        assert_eq!(expected["peak"]["gap"], 2);
        assert_eq!(expected["mae"], 0.);
    }
}
