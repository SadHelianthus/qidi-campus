use axum::{Json, extract::Query};
use chrono::Duration;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Api, ApiResult, Error, messages, now, parcels, timestamp};

#[derive(Deserialize)]
pub struct Range {
    days: Option<String>,
}

#[derive(Serialize)]
struct Daily {
    date: String,
    label: String,
    received: i64,
    picked: i64,
    closed: i64,
    orders: i64,
    revenue: f64,
}

fn change(current: i64, prior: i64) -> Option<i64> {
    if prior == 0 {
        return (current == 0).then_some(0);
    }
    Some(((current - prior) as f64 * 100.0 / prior as f64).round() as i64)
}

// Dates without activity are included. Revenue uses the payment date and excludes refunded orders.
// ?1 = inclusive start, ?2 = exclusive end, ?3 = student ID or NULL for all students.
const DAILY: &str = "
WITH RECURSIVE dates(day) AS (
    VALUES(?1)
    UNION ALL SELECT date(day,'+1 day') FROM dates WHERE date(day,'+1 day') < ?2
)
SELECT day,
    (SELECT count(*) FROM parcels
     WHERE received_at >= day AND received_at < date(day,'+1 day')
       AND (?3 IS NULL OR recipient_id = ?3)),
    (SELECT count(*) FROM parcels
     WHERE picked_at >= day AND picked_at < date(day,'+1 day')
       AND (?3 IS NULL OR recipient_id = ?3)),
    (SELECT count(*) FROM orders
     WHERE created_at >= day AND created_at < date(day,'+1 day')
       AND (?3 IS NULL OR sender_id = ?3)),
    (SELECT coalesce(sum(fee_cents),0) FROM orders
     WHERE paid_at >= day AND paid_at < date(day,'+1 day') AND refunded_at IS NULL
       AND (?3 IS NULL OR sender_id = ?3)),
    (SELECT count(*) FROM parcels
     WHERE closed_at >= day AND closed_at < date(day,'+1 day')
       AND received_at IS NOT NULL AND (?3 IS NULL OR recipient_id = ?3))
FROM dates ORDER BY day";

pub async fn report(api: Api, Query(range): Query<Range>) -> ApiResult<Json<Value>> {
    let days = match range.days.as_deref().unwrap_or("7") {
        "7" => 7,
        "14" => 14,
        "30" => 30,
        _ => return Err(Error::bad("统计范围支持最近 7、14 或 30 天")),
    };
    api.authenticated(move |db, user| {
        let time = now();
        let start = time.date_naive() - Duration::days(days - 1);
        let end = time.date_naive() + Duration::days(1);
        let scope = user.scope();
        let bounds = params![start.to_string(), end.to_string(), scope];

        let mut trend = Vec::new();
        let mut statement = db.prepare(DAILY)?;
        let mut rows = statement.query(bounds)?;
        while let Some(row) = rows.next()? {
            let date = start + Duration::days(trend.len() as i64);
            trend.push(Daily {
                date: row.get(0)?,
                label: date.format("%-m/%-d").to_string(),
                received: row.get(1)?,
                picked: row.get(2)?,
                closed: row.get(5)?,
                orders: row.get(3)?,
                revenue: row.get::<_, i64>(4)? as f64 / 100.0,
            });
        }

        let carriers = db
            .prepare(
                "SELECT carrier, count(*) FROM parcels
                 WHERE received_at >= ?1 AND received_at < ?2 AND (?3 IS NULL OR recipient_id = ?3)
                 GROUP BY carrier ORDER BY count(*) DESC, carrier",
            )?
            .query_map(bounds, |r| {
                Ok(json!({"name": r.get::<_, String>(0)?, "count": r.get::<_, i64>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let active: i64 = db.query_row(
            "SELECT count(*) FROM (
                SELECT recipient_id FROM parcels
                WHERE picked_at >= ?1 AND picked_at < ?2 AND (?3 IS NULL OR recipient_id = ?3)
                UNION SELECT sender_id FROM orders
                WHERE created_at >= ?1 AND created_at < ?2 AND status <> 'cancelled'
                  AND (?3 IS NULL OR sender_id = ?3)
            )",
            bounds,
            |r| r.get(0),
        )?;
        let pending: i64 = db.query_row(
            "SELECT count(*) FROM orders WHERE status='pending' AND (?1 IS NULL OR sender_id=?1)",
            [scope],
            |r| r.get(0),
        )?;
        let (awaiting, overdue): (i64, i64) = db.query_row(
            "SELECT count(*), count(*) FILTER (WHERE received_at < ?1)
             FROM parcels WHERE status='stored' AND (?2 IS NULL OR recipient_id = ?2)",
            params![timestamp(time - Duration::hours(72)), scope],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        let today = &trend[trend.len() - 1];
        let yesterday = &trend[trend.len() - 2];
        let previous_stock = awaiting - today.received + today.picked + today.closed;
        Ok(json!({
            "trend": trend,
            "carriers": carriers,
            "recent": parcels::query(db, scope, true)?,
            "notices": messages::recent(db, 4)?,
            "stats": {
                "receivedToday": today.received,
                "pickedToday": today.picked,
                "awaiting": awaiting,
                "todayOrders": today.orders,
                "receivedChange": change(today.received, yesterday.received),
                "pickedChange": change(today.picked, yesterday.picked),
                "orderChange": change(today.orders, yesterday.orders),
                "awaitingChange": change(awaiting, previous_stock),
                "pendingOrders": pending,
                "overdue": overdue,
                "revenueToday": today.revenue,
                "activeUsers": active
            }
        }))
    })
    .await
}
