mod accounts;
mod assistant;
mod campus;
mod campus_map;
mod dashboard;
mod hbeu_sites;
mod intelligence;
mod live;
mod messages;
mod network;
mod operations;
mod orders;
mod parcels;
mod queue;
mod seed;
mod student;
mod system;
mod vision;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use accounts::User;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Request},
    http::{StatusCode, header, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
};
use chrono::{DateTime, FixedOffset, SecondsFormat, Utc};
use rusqlite::{Connection, TransactionBehavior};
use serde::de::DeserializeOwned;
use serde_json::json;
use tower_http::services::ServeDir;

pub fn app(path: PathBuf, demo: bool) -> Result<Router, Box<dyn std::error::Error>> {
    configured(path, demo, None)
}
pub fn configured(
    path: PathBuf,
    demo: bool,
    lan: Option<std::net::SocketAddr>,
) -> Result<Router, Box<dyn std::error::Error>> {
    if demo && lan.is_some() {
        return Err("局域网模式不支持演示账号".into());
    }
    initialize(
        &path,
        demo,
        std::env::var("QIDI_ADMIN_PASSWORD").ok().as_deref(),
    )?;
    Ok(routes(path, lan))
}

fn initialize(
    path: &Path,
    demo: bool,
    admin_password: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut conn = connect(path)?;
    // Do not update journal mode or add tables to a legacy SQLite database.
    let unfamiliar: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table')
         AND NOT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='station')",
        [],
        |row| row.get(0),
    )?;
    if unfamiliar {
        return Err("此数据库不是栖递 Rust 版的数据库，请使用新路径".into());
    }
    conn.execute_batch("PRAGMA journal_mode=WAL;")?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let upgrade:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('parcels')) AND NOT EXISTS(SELECT 1 FROM pragma_table_info('parcels') WHERE name='closed_at')",[],|r|r.get(0))?;
    if upgrade {
        tx.execute_batch("ALTER TABLE parcels RENAME TO parcels_v1;")?;
    }
    let schema = include_str!("schema.sql");
    tx.execute_batch(schema)?;
    if upgrade {
        tx.execute_batch(
            "INSERT INTO parcels SELECT *,NULL FROM parcels_v1; DROP TABLE parcels_v1;",
        )?;
        tx.execute_batch(schema)?;
    }
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM station)", [], |r| {
        r.get::<_, bool>(0)
    })? {
        if tx.query_row("SELECT EXISTS(SELECT 1 FROM users)", [], |r| {
            r.get::<_, bool>(0)
        })? {
            return Err("此数据库不是栖递 Rust 版的数据库，请使用新路径".into());
        }
        tx.execute("INSERT INTO station(id,demo) VALUES(1,?)", [demo])?;
        if demo {
            seed::populate(&tx)?;
        } else {
            let password = admin_password.ok_or("首次使用非演示模式请设置 QIDI_ADMIN_PASSWORD")?;
            accounts::create_admin(&tx, password, "驿站管理员")?;
        }
    } else if !demo && accounts::is_demo(&tx)? {
        return Err("不能用演示数据库启动非演示模式，请指定另一数据库路径".into());
    }
    tx.execute_batch(include_str!("operations.sql"))?;
    tx.execute_batch(include_str!("station.sql"))?;
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('parcels') WHERE name='site_id')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        tx.execute_batch("ALTER TABLE parcels ADD COLUMN site_id INTEGER NOT NULL DEFAULT 1;")?;
    }
    tx.execute_batch(include_str!("network.sql"))?;
    tx.execute_batch(include_str!("campus.sql"))?;
    tx.execute_batch(include_str!("inbox.sql"))?;
    tx.execute_batch(include_str!("branches.sql"))?;
    tx.execute_batch(include_str!("dispatch.sql"))?;
    tx.execute_batch(include_str!("intelligence.sql"))?;
    tx.execute_batch(include_str!("student.sql"))?;
    hbeu_sites::initialize(&tx)?;
    campus_map::initialize(&tx)?;
    tx.commit()?;
    Ok(())
}

pub use system::schedule;
fn routes(path: PathBuf, lan: Option<std::net::SocketAddr>) -> Router {
    let api = Router::new()
        .route("/health", get(async || Json(json!({"app":"qidi-rust"}))))
        .route(
            "/session",
            get(accounts::session)
                .post(accounts::login)
                .delete(accounts::logout),
        )
        .route("/register", post(accounts::register))
        .route("/profile", patch(accounts::profile))
        .route("/password", patch(accounts::password))
        .route("/users", get(accounts::users))
        .route("/users/{id}", patch(accounts::enable))
        .route("/users/{id}/demo-password", patch(accounts::demo_password))
        .route("/student/activity", get(student::activity))
        .route("/student/group", post(student::issue))
        .route("/verify/group", post(student::verify))
        .route("/student/found", get(student::board).post(student::update))
        .route("/queue", get(queue::list).post(queue::book))
        .route("/queue/{id}", patch(queue::change))
        .route("/campus", get(campus::campus))
        .route("/campus-map", get(campus_map::read).patch(campus_map::save))
        .route("/team", get(campus::team).post(campus::change))
        .route("/preferences", get(campus::preferences).patch(campus::mute))
        .route("/branches", get(queue::branches).patch(queue::configure))
        .route("/insights", get(intelligence::insights))
        .route("/insights/center", get(intelligence::center::summary))
        .route("/network", get(network::snapshot).post(network::command))
        .route("/trace/{id}", get(network::trace))
        .route("/events", get(live::events))
        .route("/system", get(system::status).post(system::manage))
        .route(
            "/backup",
            post(system::upload).layer(DefaultBodyLimit::max(64 * 1024 * 1024)),
        )
        .route("/backup/{file}", get(system::download))
        .route("/layout", patch(operations::layout))
        .route("/checks", get(operations::checks).post(operations::check))
        .route("/warehouse", get(operations::warehouse))
        .route("/batch", post(parcels::batch))
        .route(
            "/passes/{id}",
            post(operations::issue).delete(operations::revoke),
        )
        .route("/verify", post(operations::verify))
        .route(
            "/incidents",
            get(operations::incidents).post(operations::report),
        )
        .route("/incidents/{id}", patch(operations::handle))
        .route("/audit", get(operations::history))
        .route("/live", get(live::snapshot))
        .route("/changes", get(live::changes))
        .route("/assistant/history", get(assistant::history))
        .route(
            "/assistant/history/{thread}",
            axum::routing::delete(assistant::forget),
        )
        .route("/assistant/stream", post(assistant::stream))
        .route("/assistant/reminders", post(assistant::notify))
        .route("/assistant", get(assistant::info).post(assistant::ask))
        .route("/dashboard", get(dashboard::report))
        .route("/parcels", get(parcels::list).post(parcels::create))
        .route("/parcels/lookup", post(parcels::lookup))
        .route("/parcels/search", get(parcels::search))
        .route(
            "/parcels/{id}",
            get(parcels::detail)
                .patch(parcels::update)
                .delete(parcels::delete),
        )
        .route("/orders", get(orders::list).post(orders::create))
        .route("/orders/{id}", patch(orders::update))
        .route("/orders/{id}/pay", post(orders::pay))
        .route("/notices", get(messages::notices).post(messages::publish))
        .route(
            "/notices/{id}",
            patch(messages::edit).delete(messages::delete),
        )
        .route("/messages", get(messages::inbox).patch(messages::read_all))
        .route("/messages/updates", get(messages::updates))
        .route("/messages/{id}", patch(messages::read))
        .fallback(async || Error::missing())
        .layer(DefaultBodyLimit::max(32 * 1024))
        .route(
            "/ocr",
            post(vision::recognize).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route(
            "/voice",
            post(vision::transcribe).layer(DefaultBodyLimit::max(1100000)),
        )
        .layer(middleware::from_fn(move |req: Request, next: Next| {
            same_origin(req, next, lan)
        }))
        .with_state(path);

    Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new("web/dist"))
}

async fn same_origin(req: Request, next: Next, lan: Option<std::net::SocketAddr>) -> Response {
    let headers = req.headers();
    // HTTP/2 clients generally send :authority in place of the Host header.
    let header_host = headers.get(header::HOST).and_then(|s| s.to_str().ok());
    let authority = req.uri().authority().map(|a| a.as_str());
    if let (Some(a), Some(b)) = (authority, header_host)
        && a != b
    {
        return Error::forbidden().into_response();
    }
    let host = authority.or(header_host).unwrap_or_default();
    let valid = match lan {
        Some(addr) => {
            host == addr.to_string() || (addr.port() == 443 && host == addr.ip().to_string())
        }
        None => matches!(host.split(':').next(), Some("127.0.0.1" | "localhost")),
    };
    let protocol = if lan.is_some() { "https" } else { "http" };
    if !valid
        || (!req.method().is_safe()
            && headers
                .get(header::ORIGIN)
                .is_some_and(|origin| origin != &format!("{protocol}://{host}")))
    {
        return Error::forbidden().into_response();
    }
    let start = std::time::Instant::now();
    // Only capture the template, never identifiers or search parameters.
    let path = req
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|p| p.as_str())
        .unwrap_or("unmatched");
    let route = format!(
        "{} {}",
        if matches!(
            req.method().as_str(),
            "GET" | "POST" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "PUT"
        ) {
            req.method().as_str()
        } else {
            "OTHER"
        },
        path
    );
    let mut response = next.run(req).await;
    system::measure(route, start.elapsed().as_micros() as u64, response.status());
    if lan.is_some()
        && let Some(cookie) = response.headers_mut().get_mut(header::SET_COOKIE)
    {
        *cookie = format!("{}; Secure", cookie.to_str().unwrap_or_default())
            .parse()
            .unwrap();
    }
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

pub(crate) fn now() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap())
}

fn timestamp(time: DateTime<FixedOffset>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, false)
}

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    Ok(db)
}

pub(crate) type ApiResult<T> = Result<T, Error>;

#[derive(Debug)]
struct Error(StatusCode, String);

impl Error {
    fn bad(msg: impl Into<String>) -> Self {
        Self(StatusCode::BAD_REQUEST, msg.into())
    }
    fn forbidden() -> Self {
        Self(StatusCode::FORBIDDEN, "当前账号无权执行此操作".into())
    }
    fn missing() -> Self {
        Self(StatusCode::NOT_FOUND, "未找到该记录".into())
    }
    fn conflict(msg: &str) -> Self {
        Self(StatusCode::CONFLICT, msg.into())
    }
    fn internal(e: impl std::fmt::Display) -> Self {
        eprintln!("服务异常 {e}");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "服务暂不可用，请稍后重试".into(),
        )
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.1.fmt(f)
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Self::missing(),
            other => Self::internal(other),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}

struct Input<T>(T);
impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Input<T> {
    type Rejection = Error;
    async fn from_request(req: Request, state: &S) -> ApiResult<Self> {
        Json::<T>::from_request(req, state)
            .await
            .map(|Json(t)| Input(t))
            .map_err(|_| Error::bad("请检查必填项和数据格式"))
    }
}

struct Api {
    topic: &'static str,
    path: PathBuf,
    token_hash: String,
    behavior: TransactionBehavior,
}

impl FromRequestParts<PathBuf> for Api {
    type Rejection = Error;
    async fn from_request_parts(req: &mut Parts, path: &PathBuf) -> ApiResult<Self> {
        let token = req
            .headers
            .get(header::COOKIE)
            .and_then(|s| s.to_str().ok())
            .and_then(|s| {
                s.split(';')
                    .filter_map(|c| c.trim().split_once('='))
                    .find_map(|(name, value)| (name == accounts::COOKIE).then_some(value))
            })
            .unwrap_or_default();
        Ok(Self {
            path: path.clone(),
            token_hash: accounts::token_hash(token),
            topic: live::topic(req.uri.path()),
            behavior: if req.method.is_safe() {
                TransactionBehavior::Deferred
            } else {
                TransactionBehavior::Immediate
            },
        })
    }
}

// SQLite WAL has one writer. Wait fairly on the async side rather than
// occupying multiple blocking threads in SQLite's busy retry loop.
static WRITER: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

impl Api {
    // SQLite and password hashing are synchronous. Never block an async worker.
    // Acquiring the write lock before checking state serializes concurrent pickups/payments.
    async fn run<T, F>(self, f: F) -> ApiResult<T>
    where
        F: FnOnce(&Connection, &str) -> ApiResult<T> + Send + 'static,
        T: Send + 'static,
    {
        let permit = if matches!(self.behavior, TransactionBehavior::Immediate) {
            Some(WRITER.acquire().await.map_err(Error::internal)?)
        } else {
            None
        };
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let _guard = system::ACCESS.read().unwrap();
            let mut conn = connect(&self.path)?;
            let tx = conn.transaction_with_behavior(self.behavior)?;
            let result = f(&tx, &self.token_hash)?;
            let changed = tx.total_changes() > 0;
            tx.commit()?;
            if changed {
                live::publish(self.topic);
            }
            Ok(result)
        })
        .await
        .map_err(Error::internal)?
    }

    async fn authenticated<T, F>(self, f: F) -> ApiResult<Json<T>>
    where
        F: FnOnce(&Connection, User) -> ApiResult<T> + Send + 'static,
        T: Send + 'static,
    {
        let writing = matches!(self.behavior, TransactionBehavior::Immediate);
        self.run(move |db, token| {
            let user = accounts::current(db, token)?
                .ok_or_else(|| Error(StatusCode::UNAUTHORIZED, "请先登录".into()))?;
            if writing {
                db.execute("INSERT INTO acting_user VALUES(?)", [user.id])?;
            }
            let response = f(db, user)?;
            if writing {
                db.execute("DELETE FROM acting_user", [])?;
            }
            Ok(Json(response))
        })
        .await
    }
}

fn field(value: &str, label: &str, min: usize, max: usize) -> ApiResult<String> {
    let value = value.trim();
    if !(min..=max).contains(&value.chars().count()) || value.contains('\0') {
        return Err(Error::bad(format!("{label}长度应为 {min}–{max} 个字符")));
    }
    Ok(value.to_owned())
}

fn phone(value: &str) -> ApiResult<String> {
    let value = field(value, "联系电话", 7, 20)?;
    if value.bytes().filter(u8::is_ascii_digit).count() < 7
        || !value
            .bytes()
            .all(|c| c.is_ascii_digit() || b"+()- ".contains(&c))
    {
        return Err(Error::bad("请输入有效的联系电话"));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_station_does_not_seed_or_reset_on_restart() {
        let folder = tempfile::tempdir().unwrap();
        let db = folder.path().join("private.sqlite3");
        assert!(initialize(&db, false, None).is_err());
        assert!(initialize(&db, false, Some("short")).is_err());
        initialize(&db, false, Some("station-test-password")).unwrap();
        let users = || {
            let conn = connect(&db).unwrap();
            assert!(!accounts::is_demo(&conn).unwrap());
            let count: i64 = conn
                .query_row("SELECT count(*) FROM users", [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 1);
            conn.query_row(
                "SELECT password_hash FROM users WHERE username='admin'",
                [],
                |r| r.get::<_, String>(0),
            )
            .unwrap()
        };
        let hash = users();
        assert!(hash.starts_with("$argon2id$"));
        initialize(&db, false, None).unwrap();
        initialize(&db, true, None).unwrap();
        assert_eq!(hash, users());
    }

    #[test]
    fn refuse_unrelated_databases() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("legacy.sqlite3");
        let db = connect(&path).unwrap();
        db.execute("CREATE TABLE legacy (id INTEGER)", []).unwrap();
        assert!(initialize(&path, true, None).is_err());
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type='table'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
}
