use crate::{Api, ApiResult, Error, Input, field, now, timestamp};
use axum::{Json, extract::Path, http::StatusCode};
use rusqlite::{Connection, Row, params};
use serde::Deserialize;
use serde_json::{Value, json};

/// Notifications and the business operation that triggered them share a transaction.
pub fn send(
    db: &Connection,
    user: i64,
    kind: &str,
    target: i64,
    title: &str,
    body: &str,
) -> ApiResult<()> {
    db.execute(
        "INSERT INTO messages(user_id,kind,target_id,title,body,created_at) VALUES(?,?,?,?,?,?)",
        params![user, kind, target, title, body, timestamp(now())],
    )?;
    Ok(())
}

const FIELDS:&str="m.id,CASE WHEN m.kind='notice' AND m.target_id<0 THEN 'ticket' ELSE m.kind END,
 m.target_id,m.title,m.body,m.created_at,m.read,(SELECT site FROM alert_station WHERE message=m.id)";
fn message(r: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
      "id":r.get::<_,i64>(0)?,"kind":r.get::<_,String>(1)?,"targetId":r.get::<_,i64>(2)?,
      "title":r.get::<_,String>(3)?,"body":r.get::<_,String>(4)?,"createdAt":r.get::<_,String>(5)?,
      "read":r.get::<_,bool>(6)?,"site":r.get::<_,Option<i64>>(7)?
    }))
}
fn snapshot(db: &Connection, owner: i64) -> ApiResult<Vec<Value>> {
    Ok(db
        .prepare(&format!(
            "SELECT {FIELDS} FROM messages m WHERE m.user_id=? ORDER BY m.created_at DESC,m.id DESC"
        ))?
        .query_map([owner], message)?
        .collect::<rusqlite::Result<_>>()?)
}
pub async fn inbox(api: Api) -> ApiResult<Json<Vec<Value>>> {
    api.authenticated(|db, user| snapshot(db, user.id)).await
}
#[derive(Deserialize)]
pub struct Since {
    after: i64,
}
pub async fn updates(
    api: Api,
    axum::extract::Query(Since { after }): axum::extract::Query<Since>,
) -> ApiResult<Json<Value>> {
    api.authenticated(move|db,user|{
 let revision:i64=db.query_row("SELECT coalesce(max(revision),1) FROM inbox_revision WHERE owner=?",[user.id],|r|r.get(0))?;
 let reset=after<1||after>revision;
 let mut items=Vec::new();
 let mut removed=Vec::<i64>::new();
 if reset {items=snapshot(db,user.id)?;}
 else if after<revision{
 let mut stmt=db.prepare(&format!("SELECT {FIELDS},c.message FROM inbox_revision c LEFT JOIN messages m ON m.id=c.message AND m.user_id=c.owner WHERE c.owner=? AND c.revision>?"))?;
 let mut rows=stmt.query(params![user.id,after])?;
 while let Some(r)=rows.next()?{
  if r.get::<_,Option<i64>>(0)?.is_some(){items.push(message(r)?);}
  else{removed.push(r.get(8)?);}
 }
 }
 Ok(json!({"owner":user.id,"revision":revision,"reset":reset,"items":items,"removed":removed}))
 }).await
}

pub async fn read_all(api: Api) -> ApiResult<Json<Value>> {
    api.authenticated(|db, user| {
        db.execute(
            "UPDATE messages SET read=1 WHERE user_id=? AND read=0",
            [user.id],
        )?;
        Ok(json!({"ok":true}))
    })
    .await
}

pub async fn read(api: Api, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, user| {
        if db.execute(
            "UPDATE messages SET read=1 WHERE user_id=? AND id=?",
            [user.id, id],
        )? == 0
        {
            return Err(Error::missing());
        }
        Ok(json!({"ok":true}))
    })
    .await
}

const SELECT: &str = "SELECT id,title,body,category,created_at FROM notices";
fn row(r: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, i64>(0)?,
        "title": r.get::<_, String>(1)?,
        "body": r.get::<_, String>(2)?,
        "category": r.get::<_, String>(3)?,
        "createdAt": r.get::<_, String>(4)?
    }))
}

pub fn recent(db: &Connection, limit: i64) -> ApiResult<Vec<Value>> {
    Ok(db
        .prepare(&format!(
            "{SELECT} ORDER BY created_at DESC,id DESC LIMIT ?"
        ))?
        .query_map([limit], row)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

pub async fn notices(api: Api) -> ApiResult<Json<Vec<Value>>> {
    api.authenticated(|db, _| recent(db, -1)).await
}

#[derive(Deserialize)]
pub struct Notice {
    title: String,
    body: String,
    category: String,
}

impl Notice {
    fn save(self, db: &Connection, id: Option<i64>) -> ApiResult<Value> {
        let title = field(&self.title, "公告标题", 2, 60)?;
        let body = field(&self.body, "公告内容", 2, 800)?;
        if !matches!(self.category.as_str(), "general" | "schedule" | "service") {
            return Err(Error::bad("请选择有效的公告分类"));
        }
        let time = timestamp(now());
        let id = if let Some(id) = id {
            if db.execute(
                "UPDATE notices SET title=?,body=?,category=? WHERE id=?",
                params![title, body, self.category, id],
            )? == 0
            {
                return Err(Error::missing());
            }
            db.execute(
                "UPDATE messages SET title=?,body=?,read=0,created_at=?
                        WHERE kind='notice' AND target_id=?",
                params![title, body, time, id],
            )?;
            id
        } else {
            db.execute(
                "INSERT INTO notices(title,body,category,created_at) VALUES(?,?,?,?)",
                params![title, body, self.category, time],
            )?;
            let id = db.last_insert_rowid();
            db.execute(
                "INSERT INTO messages(user_id,kind,target_id,title,body,created_at)
                SELECT id,'notice',?,?,?,? FROM users WHERE role='student' AND enabled AND id NOT IN (SELECT user FROM staff)",
                params![id, title, body, time],
            )?;
            id
        };
        Ok(db.query_row(&format!("{SELECT} WHERE id=?"), [id], row)?)
    }
}

pub async fn publish(
    api: Api,
    Input(draft): Input<Notice>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let value = api
        .authenticated(move |db, user| {
            user.require_admin()?;
            draft.save(db, None)
        })
        .await?;
    Ok((StatusCode::CREATED, value))
}

pub async fn edit(
    api: Api,
    Path(id): Path<i64>,
    Input(draft): Input<Notice>,
) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        draft.save(db, Some(id))
    })
    .await
}

pub async fn delete(api: Api, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        if db.execute("DELETE FROM notices WHERE id=?", [id])? == 0 {
            return Err(Error::missing());
        }
        db.execute(
            "DELETE FROM messages WHERE kind='notice' AND target_id=?",
            [id],
        )?;
        Ok(json!({"deleted":true}))
    })
    .await
}
