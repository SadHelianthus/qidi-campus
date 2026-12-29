//! SQLite online snapshots, serialized against restores and in-flight API transactions.
use crate::{Api, ApiResult, Error, Input, accounts, connect, now};
use axum::{
    Json,
    body::Bytes,
    extract::Path as Param,
    http::{StatusCode, header},
    response::IntoResponse,
};
use rusqlite::{Connection, backup::Progress};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex, RwLock},
    time::Instant,
};

pub static ACCESS: RwLock<()> = RwLock::new(());
static START: LazyLock<Instant> = LazyLock::new(Instant::now);
#[derive(Default)]
struct Route {
    count: u64,
    errors: u64,
    recent: VecDeque<u64>,
}
impl Route {
    fn push(&mut self, us: u64, error: bool) {
        self.count += 1;
        self.errors += u64::from(error);
        if self.recent.len() >= 200 {
            self.recent.pop_front();
        }
        self.recent.push_back(us);
    }
    fn p95(&self) -> f64 {
        let mut sorted: Vec<_> = self.recent.iter().copied().collect();
        sorted.sort_unstable();
        sorted
            .get((sorted.len() * 95).div_ceil(100).saturating_sub(1))
            .copied()
            .unwrap_or(0) as f64
            / 1000.
    }
}
#[derive(Default)]
struct Performance {
    overall: Route,
    routes: BTreeMap<String, Route>,
}
static METRICS: LazyLock<Mutex<Performance>> = LazyLock::new(|| Mutex::new(Performance::default()));
pub fn measure(key: String, us: u64, status: StatusCode) {
    let mut metrics = METRICS.lock().unwrap();
    let error = status.is_client_error() || status.is_server_error();
    metrics.overall.push(us, error);
    metrics.routes.entry(key).or_default().push(us, error);
}
fn folder(path: &Path) -> PathBuf {
    path.with_file_name(format!(
        "{}.backups",
        path.file_name().unwrap().to_string_lossy()
    ))
}
fn entries(path: &Path) -> ApiResult<Vec<Value>> {
    let dir = folder(path);
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).map_err(Error::internal)? {
        let e = entry.map_err(Error::internal)?;
        let name = e.file_name().to_string_lossy().into_owned();
        if !e.file_type().map_err(Error::internal)?.is_file()
            || !name.ends_with(".sqlite3")
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
        {
            continue;
        }
        files.push(json!({"file":name,"bytes":e.metadata().map_err(Error::internal)?.len()}));
    }
    files.sort_by(|a, b| b["file"].as_str().cmp(&a["file"].as_str()));
    Ok(files)
}
fn resolve(path: &Path, name: &str) -> ApiResult<PathBuf> {
    if !entries(path)?.iter().any(|v| v["file"] == name) {
        return Err(Error::missing());
    }
    Ok(folder(path).join(name))
}
fn save(path: &Path, db: &Connection, kind: &str) -> ApiResult<String> {
    let dir = folder(path);
    fs::create_dir_all(&dir).map_err(Error::internal)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(Error::internal)?;
    }
    let name = format!("{}-{}.sqlite3", now().format("%Y%m%d-%H%M%S-%f"), kind);
    let tmp = dir.join("building.tmp");
    db.backup("main", &tmp, None)?;
    {
        let copy = Connection::open(&tmp)?;
        copy.execute_batch("PRAGMA secure_delete=ON; DELETE FROM sessions; DELETE FROM passes; PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode=DELETE;")?;
    }
    fs::rename(tmp, dir.join(&name)).map_err(Error::internal)?;
    Ok(name)
}
pub fn schedule(path: PathBuf) {
    LazyLock::force(&START);
    let alerts_path = path.clone();
    tokio::spawn(async move {
        loop {
            let path = alerts_path.clone();
            if let Ok(Err(err)) = tokio::task::spawn_blocking(move || -> ApiResult<()> {
                let _guard = ACCESS.read().unwrap();
                let mut db = connect(&path)?;
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                crate::campus::alerts(&tx)?;
                let changed = tx.total_changes() > 0;
                tx.commit()?;
                if changed {
                    crate::live::publish("messages")
                }
                Ok(())
            })
            .await
            {
                eprintln!("提醒同步失败 {err}")
            }
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
    tokio::spawn(async move {
        loop {
            let p = path.clone();
            if let Ok(Err(e)) = tokio::task::spawn_blocking(move || daily(&p)).await {
                eprintln!("自动备份失败 {e}");
            }
            tokio::time::sleep(std::time::Duration::from_secs(900)).await;
        }
    });
}
fn daily(p: &Path) -> ApiResult<()> {
    let _guard = ACCESS.write().unwrap();
    // Archive independently; missing data must never prevent an automatic backup.
    let mut db = connect(p)?;
    if let Err(e) = crate::intelligence::center::archive(&mut db) {
        eprintln!("运营日报归档失败 {e}");
    }
    let today = now().format("%Y%m%d").to_string();
    let mut names = entries(p)?
        .into_iter()
        .filter_map(|v| Some(v["file"].as_str()?.to_string()))
        .filter(|s| s.ends_with("-auto.sqlite3"));
    if names.next().is_some_and(|s| s.starts_with(&today)) {
        return Ok(());
    }
    save(p, &db, "auto")?;
    for old in names.skip(5) {
        fs::remove_file(folder(p).join(old)).map_err(Error::internal)?;
    }
    Ok(())
}
pub async fn status(api: Api) -> ApiResult<Json<Value>> {
    let p = api.path.clone();
    api.authenticated(move |db, user| {
        user.require_admin()?;
        let (samples,mean,p95,routes)={
         let m=METRICS.lock().unwrap();
         let t=&m.overall.recent;
         let routes=m.routes.iter().map(|(key,r)|json!({"route":key,"count":r.count,"errors":r.errors,"p95":r.p95(),"rate":r.errors as f64*100./r.count.max(1) as f64})).collect::<Vec<_>>();
         (t.len(),t.iter().sum::<u64>()as f64/t.len().max(1) as f64/1000.,m.overall.p95(),routes)
        };
        let bytes: i64 = db.query_row("SELECT page_count*page_size FROM pragma_page_count,pragma_page_size", [], |r| r.get(0))?;
        let sessions: i64 = db.query_row("SELECT count(*) FROM sessions WHERE expires_at>?", [now().timestamp()], |r| r.get(0))?;

        Ok(json!({"uptime":START.elapsed().as_secs(),"bytes":bytes,"sessions":sessions,"mean":mean,
        "samples":samples,"p95":p95,"routes":routes,
        "model":crate::assistant::enabled(),"busy":crate::assistant::busy(),"voice":crate::vision::voice_available(),"files":entries(&p)?}))
    })
    .await
}
#[derive(Deserialize)]
pub struct Task {
    action: String,
    #[serde(default)]
    file: String,
    #[serde(default)]
    password: String,
}
fn schema(c: &Connection) -> ApiResult<Vec<String>> {
    Ok(c.prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY name")?.query_map([], |r| r.get(0))?.collect::<Result<Vec<_>, _>>()?)
}
fn validate(db: &Connection, p: &Path) -> ApiResult<()> {
    let s = Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    s.execute_batch("PRAGMA trusted_schema=OFF;")?;
    if schema(&s)? != schema(db)?
        || accounts::is_demo(&s)? != accounts::is_demo(db)?
        || !s.query_row("PRAGMA integrity_check", [], |r| Ok(r.get::<_, String>(0)? == "ok"))?
        || s.prepare("PRAGMA foreign_key_check")?.exists([])?
        || s.query_row("SELECT EXISTS(SELECT 1 FROM sessions) OR EXISTS(SELECT 1 FROM passes) OR NOT EXISTS(SELECT 1 FROM users WHERE enabled AND role='admin')", [], |r| r.get::<_, bool>(0))?
    {
        return Err(Error::bad("备份版本、模式或完整性校验失败"));
    }
    Ok(())
}
fn admin(db: &Connection, api: &Api) -> ApiResult<i64> {
    let user = accounts::current(db, &api.token_hash)?.ok_or_else(Error::forbidden)?;
    user.require_admin()?;
    Ok(user.id)
}
pub async fn manage(api: Api, Input(c): Input<Task>) -> ApiResult<Json<Value>> {
    tokio::task::spawn_blocking(move || {
        let _guard = ACCESS.write().unwrap();
        let mut db = connect(&api.path)?;
        let id = admin(&db, &api)?;
        match c.action.as_str() {
            "save" => Ok(Json(json!({"file":save(&api.path,&db,"manual")?}))),
            "restore" => {
                let hash: String =
                    db.query_row("SELECT password_hash FROM users WHERE id=?", [id], |r| {
                        r.get(0)
                    })?;
                if !accounts::verify(&hash, &c.password) {
                    return Err(Error::bad("管理员密码不正确"));
                }
                let source = resolve(&api.path, &c.file)?;
                validate(&db, &source)?;
                let file = save(&api.path, &db, "before")?;
                db.restore("main", source, None::<fn(Progress)>)?;
                db.execute_batch("PRAGMA journal_mode=WAL;")?;
                crate::live::changed();
                Ok(Json(json!({"file":file})))
            }
            _ => Err(Error::bad("未知操作")),
        }
    })
    .await
    .map_err(Error::internal)?
}
pub async fn upload(api: Api, body: Bytes) -> ApiResult<Json<Value>> {
    tokio::task::spawn_blocking(move || {
        let _guard = ACCESS.write().unwrap();
        let db = connect(&api.path)?;
        admin(&db, &api)?;
        if !body.starts_with(b"SQLite format 3\0") {
            return Err(Error::bad("请选择栖递备份文件"));
        }
        let dir = folder(&api.path);
        fs::create_dir_all(&dir).map_err(Error::internal)?;
        let temp = dir.join("upload.tmp");
        fs::write(&temp, body).map_err(Error::internal)?;
        if validate(&db, &temp).is_err() {
            let _ = fs::remove_file(temp);
            return Err(Error::bad("导入失败，请使用本版本相同模式的完整备份"));
        }
        let name = format!("{}-import.sqlite3", now().format("%Y%m%d-%H%M%S-%f"));
        fs::rename(temp, dir.join(&name)).map_err(Error::internal)?;
        Ok(Json(json!({"file":name})))
    })
    .await
    .map_err(Error::internal)?
}
pub async fn download(api: Api, Param(file): Param<String>) -> ApiResult<impl IntoResponse> {
    let p = api.path.clone();
    let Json(data) = api
        .authenticated(move |_, u| {
            u.require_admin()?;
            fs::read(resolve(&p, &file)?).map_err(Error::internal)
        })
        .await?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CONTENT_DISPOSITION, "attachment"),
        ],
        data,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_rotation_keeps_manual_and_seven_latest_days() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("rotation.db");
        crate::initialize(&path, true, None).unwrap();
        let dir = folder(&path);
        fs::create_dir(&dir).unwrap();
        for i in 1..=8 {
            fs::write(dir.join(format!("202001{i:02}-auto.sqlite3")), []).unwrap();
        }
        let manual = dir.join("20191231-manual.sqlite3");
        fs::write(&manual, []).unwrap();
        daily(&path).unwrap();
        let files = entries(&path).unwrap();
        daily(&path).unwrap();
        assert_eq!(files, entries(&path).unwrap());
        assert_eq!(files.len(), 8);
        assert!(manual.exists());
        assert!(!dir.join("20200102-auto.sqlite3").exists());
        assert!(dir.join("20200103-auto.sqlite3").exists());
        validate(
            &connect(&path).unwrap(),
            &dir.join(files[0]["file"].as_str().unwrap()),
        )
        .unwrap();
    }
}
