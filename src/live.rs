use crate::{Api, ApiResult, now};
use axum::{
    Json,
    response::{
        IntoResponse, Sse,
        sse::{Event, KeepAlive},
    },
};
use chrono::Duration;
use serde_json::{Value, json};
use std::{convert::Infallible, sync::LazyLock};
use tokio_stream::{
    StreamExt,
    wrappers::{BroadcastStream, WatchStream},
};

static VERSION: LazyLock<tokio::sync::watch::Sender<u64>> =
    LazyLock::new(|| tokio::sync::watch::channel(0).0);
static TOPICS: LazyLock<tokio::sync::broadcast::Sender<&'static str>> =
    LazyLock::new(|| tokio::sync::broadcast::channel(64).0);
pub fn topic(path: &str) -> &'static str {
    match path
        .trim_start_matches('/')
        .trim_start_matches("api/")
        .split('/')
        .next()
        .unwrap_or("")
    {
        "messages" => "messages",
        "session" => "session",
        "preferences" => "preferences",
        "users" | "profile" | "password" | "register" => "accounts",
        "team" => "team",
        "queue" => "queue",
        "orders" => "orders",
        "notices" => "notices",
        "assistant" if !path.ends_with("/reminders") => "assistant",
        "network" | "parcels" | "incidents" | "batch" | "verify" | "layout" | "checks"
        | "branches" => "station",
        _ => "refresh",
    }
}
pub fn changed() {
    publish("refresh")
}
pub fn publish(topic: &'static str) {
    if !matches!(topic, "preferences" | "messages" | "assistant" | "session") {
        VERSION.send_modify(|n| *n = n.wrapping_add(1));
    }
    let _ = TOPICS.send(topic);
}

// Only publish invalidations. The client needs a valid administrator session on every snapshot.
pub async fn changes(api: Api) -> ApiResult<impl IntoResponse> {
    let _ = api.authenticated(|_, user| user.require_admin()).await?;
    let stream = WatchStream::new(VERSION.subscribe())
        .map(|n| Ok::<_, Infallible>(Event::default().data(n.to_string())));
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}

pub async fn events(api: Api) -> ApiResult<impl IntoResponse> {
    let _ = api.authenticated(|_, _| Ok(())).await?;
    // A missed event or reconnect always invalidates the complete snapshot.
    let stream = tokio_stream::once("refresh")
        .chain(BroadcastStream::new(TOPICS.subscribe()).map(|s| s.unwrap_or("refresh")))
        .map(|topic| Ok::<_, Infallible>(Event::default().data(topic)));
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}
pub async fn snapshot(api: Api) -> ApiResult<Json<Value>> {
    api.authenticated(|db, user| {
        user.require_admin()?;
        let today = now().date_naive();
        let start = today - Duration::days(6);
        let end = (today + Duration::days(1)).to_string();
        let mut heat = [[0_i64; 24]; 7];
        let mut stmt = db.prepare(
            "SELECT substr(picked_at,1,10), CAST(substr(picked_at,12,2) AS INTEGER), count(*)
             FROM parcels WHERE picked_at >= ? AND picked_at < ? GROUP BY 1,2"
        )?;
        let mut rows = stmt.query([&start.to_string(), &end])?;
        while let Some(r) = rows.next()? {
            let date = chrono::NaiveDate::parse_from_str(&r.get::<_,String>(0)?, "%Y-%m-%d")
                .map_err(crate::Error::internal)?;
            let day = (date - start).num_days() as usize; let hour:usize = r.get(1)?;
            if let Some(slot) = heat.get_mut(day).and_then(|hours| hours.get_mut(hour)) {
                *slot = r.get(2)?;
            }
        }
        let mut inbound = [0_i64; 24];
        let mut stmt = db.prepare(
            "SELECT CAST(substr(received_at,12,2) AS INTEGER),count(*)
             FROM parcels WHERE received_at>=? AND received_at<? GROUP BY 1"
        )?;
        let mut rows = stmt.query([today.to_string(),end])?;
        while let Some(r) = rows.next()? {
            if let Some(slot) = inbound.get_mut(r.get::<_,usize>(0)?) {
                *slot = r.get(1)?;
            }
        }
        let feed = db.prepare(
            "SELECT * FROM (
             SELECT received_at t,'入库',carrier,shelf FROM parcels WHERE received_at IS NOT NULL
             UNION ALL SELECT picked_at,'取件',carrier,shelf FROM parcels WHERE picked_at IS NOT NULL
             UNION ALL SELECT created_at,'寄件',carrier,'' FROM orders
             UNION ALL SELECT updated_at,'异常',kind,'' FROM incidents) ORDER BY t DESC LIMIT 8"
        )?.query_map([], |r| Ok(json!({
            "time": r.get::<_,String>(0)?, "kind": r.get::<_,String>(1)?,
            "name": r.get::<_,String>(2)?, "shelf": r.get::<_,String>(3)?
        })))?.collect::<Result<Vec<_>,_>>()?;
        let issues:i64 = db.query_row(
            "SELECT count(*) FROM incidents WHERE stage!='resolved'", [], |r| r.get(0)
        )?;
        let zones = db.prepare(
            "SELECT substr(shelf,1,1),count(*) FROM parcels WHERE status='stored'
             AND substr(shelf,1,3) IN (SELECT code FROM rack_map) GROUP BY 1"
        )?.query_map([], |r| Ok((r.get::<_,String>(0)?, r.get::<_,i64>(1)?)))?
          .collect::<Result<std::collections::BTreeMap<_,_>,_>>()?;
        let capacities=db.prepare("SELECT substr(code,1,1),count(*)*18 FROM rack_map GROUP BY 1")?
             .query_map([], |r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?)))?.collect::<Result<std::collections::BTreeMap<_,_>,_>>()?;
        Ok(json!({"capacities":capacities,"heat":heat,"inbound":inbound,"feed":feed,"issues":issues,"zones":zones}))
    }).await
}
