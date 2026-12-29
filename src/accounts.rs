use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    extract::Path,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use rand::Rng;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{Api, ApiResult, Error, Input, field, now, phone};

pub const COOKIE: &str = "qidi_session";
const SESSION_SECONDS: i64 = 12 * 3600;
const USERS: &str = "SELECT id,username,name,coalesce((SELECT duty FROM staff WHERE user=users.id),role),phone,email,dorm,enabled,coalesce((SELECT site FROM staff WHERE user=users.id),0),
  coalesce((SELECT campus||' · '||name FROM sites JOIN staff ON sites.id=staff.site WHERE staff.user=users.id),''),
  (SELECT group_concat(permission) FROM staff_limits WHERE employee=users.id)
  FROM users";
// Demo databases can only run on loopback. Never infer eligibility from a
// username or an employee's current role, both of which can predate the demo.
const DEMO_ACCOUNTS: &str = "SELECT users.id FROM users JOIN hbeu_cast ON hbeu_cast.user=users.id
    WHERE users.role<>'admin' AND (SELECT demo FROM station)";

#[derive(Serialize)]
pub(crate) struct User {
    pub id: i64,
    username: String,
    name: String,
    pub role: String,
    pub site: i64,
    pub disabled: Vec<String>,
    #[serde(rename = "siteName")]
    site_name: String,
    phone: String,
    email: String,
    dorm: String,
    enabled: bool,
    #[serde(rename = "demoAccount", skip_serializing_if = "Option::is_none")]
    demo_account: Option<bool>,
}

impl User {
    fn row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            username: r.get(1)?,
            name: r.get(2)?,
            role: r.get(3)?,
            site: r.get(8)?,
            disabled: r
                .get::<_, Option<String>>(10)?
                .unwrap_or_default()
                .split(',')
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .collect(),
            site_name: r.get(9)?,
            phone: r.get(4)?,
            email: r.get(5)?,
            dorm: r.get(6)?,
            enabled: r.get(7)?,
            demo_account: None,
        })
    }
    // Role and station ownership are checked separately by each operation.
    pub fn permit(&self, key: &str) -> ApiResult<()> {
        if self.disabled.iter().any(|k| k == key) {
            return Err(Error::forbidden());
        }
        Ok(())
    }
    pub fn require_admin(&self) -> ApiResult<()> {
        if self.role != "admin" {
            return Err(Error::forbidden());
        }
        Ok(())
    }
    pub fn require_student(&self) -> ApiResult<()> {
        if self.role != "student" {
            return Err(Error::forbidden());
        }
        Ok(())
    }
    pub fn scope(&self) -> Option<i64> {
        (self.role != "admin").then_some(self.id)
    }
}

pub fn is_demo(db: &Connection) -> ApiResult<bool> {
    Ok(db.query_row("SELECT demo FROM station", [], |r| r.get(0))?)
}

fn get(db: &Connection, id: i64) -> ApiResult<User> {
    Ok(db.query_row(&format!("{USERS} WHERE id=?"), [id], User::row)?)
}

pub fn current(db: &Connection, token: &str) -> ApiResult<Option<User>> {
    Ok(db
        .query_row(
            &format!("{USERS} JOIN sessions s ON users.id=s.user_id WHERE enabled=1 AND token_hash=? AND expires_at>?"),
            params![token, now().timestamp()],
            User::row,
        )
        .optional()?)
}

pub fn hash(password: &str) -> ApiResult<String> {
    if !(8..=128).contains(&password.chars().count()) || password.trim().is_empty() {
        return Err(Error::bad("密码长度应为 8–128 个字符，不能全为空格"));
    }
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|hash| hash.to_string())
        .map_err(Error::internal)
}

pub(crate) fn verify(hash: &str, input: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| {
        Argon2::default()
            .verify_password(input.as_bytes(), &h)
            .is_ok()
    })
}

pub fn create_admin(db: &Connection, password: &str, name: &str) -> ApiResult<()> {
    db.execute(
        "INSERT INTO users(username,password_hash,name,role,phone,email,dorm)
      VALUES('admin',?,?,'admin','','','驿站值班室')",
        params![hash(password)?, name],
    )?;
    Ok(())
}

pub fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

fn session_response(user: Option<User>, demo: bool, token: &str) -> Response {
    let age = if user.is_some() { SESSION_SECONDS } else { 0 };
    let cookie = format!("{COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={age}");
    (
        [(header::SET_COOKIE, cookie)],
        Json(json!({"user":user,"demo":demo})),
    )
        .into_response()
}

fn signed_in(db: &Connection, user: User, old: &str) -> ApiResult<Response> {
    let token = format!(
        "{:032x}{:032x}",
        OsRng.r#gen::<u128>(),
        OsRng.r#gen::<u128>()
    );
    let time = now().timestamp();
    db.execute(
        "INSERT INTO audit(actor,area,action,object,detail,at) VALUES(?,'账户','登录',?,'',?)",
        params![user.name, user.username, crate::timestamp(now())],
    )?;
    db.execute(
        "DELETE FROM sessions WHERE token_hash=? OR expires_at<=?",
        params![old, time],
    )?;
    db.execute(
        "INSERT INTO sessions(token_hash,user_id,expires_at) VALUES(?,?,?)",
        params![token_hash(&token), user.id, time + SESSION_SECONDS],
    )?;
    Ok(session_response(Some(user), is_demo(db)?, &token))
}

pub async fn session(api: Api) -> ApiResult<Json<Value>> {
    api.run(|db, token| Ok(Json(json!({"user":current(db,token)?,"demo":is_demo(db)?}))))
        .await
}

pub async fn logout(api: Api) -> ApiResult<Response> {
    api.run(|db, token| {
        db.execute("DELETE FROM sessions WHERE token_hash=?", [token])?;
        Ok(session_response(None, is_demo(db)?, ""))
    })
    .await
}

#[derive(Deserialize)]
pub struct Credentials {
    username: String,
    password: String,
}

pub async fn login(api: Api, Input(c): Input<Credentials>) -> ApiResult<Response> {
    api.run(move |db, token| {
        let candidate = db
            .query_row(
                "SELECT id,password_hash FROM users WHERE username=?",
                [c.username.trim()],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?;
        let (id, hash) = match candidate {
            Some(value) => value,
            None => (
                0,
                db.query_row(
                    "SELECT password_hash FROM users WHERE role='admin' LIMIT 1",
                    [],
                    |r| r.get(0),
                )?,
            ),
        };
        if !verify(&hash, &c.password) || id == 0 {
            return Err(Error(StatusCode::UNAUTHORIZED, "用户名或密码不正确".into()));
        }
        let user = get(db, id)?;
        if !user.enabled {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "账号已停用，请联系驿站管理员".into(),
            ));
        }
        signed_in(db, user, token)
    })
    .await
}

#[derive(Deserialize)]
pub struct Registration {
    username: String,
    password: String,
    name: String,
    phone: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    dorm: String,
}

fn email(s: &str) -> ApiResult<String> {
    let s = field(s, "邮箱", 0, 100)?;
    if !s.is_empty()
        && (s.contains(char::is_whitespace)
            || !s.split_once('@').is_some_and(|(name, domain)| {
                !name.is_empty()
                    && !domain.contains('@')
                    && domain.split('.').count() >= 2
                    && domain.split('.').all(|part| !part.is_empty())
            }))
    {
        return Err(Error::bad("请输入有效的邮箱地址"));
    }
    Ok(s)
}

pub async fn register(api: Api, Input(c): Input<Registration>) -> ApiResult<Response> {
    api.run(move |db, token| {
        let username = field(&c.username, "用户名", 3, 32)?;
        if !username.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)) {
            return Err(Error::bad("用户名只支持字母、数字、下划线和短横线"));
        }
        let name = field(&c.name, "姓名", 2, 32)?;
        let phone = phone(&c.phone)?;
        let email = email(&c.email)?;
        let dorm = field(&c.dorm, "所在楼栋", 0, 60)?;
        if db.query_row("SELECT EXISTS(SELECT 1 FROM users WHERE username=?)", [&username], |r| r.get::<_, bool>(0))? {
            return Err(Error::conflict("该用户名已注册"));
        }
        db.execute(
            "INSERT INTO users(username,password_hash,name,role,phone,email,dorm) VALUES(?,?,?,'student',?,?,?)",
            params![username, hash(&c.password)?, name, phone, email, dorm],
        )?;
        let user=get(db, db.last_insert_rowid())?;
        db.execute("INSERT INTO audit(actor,area,action,object,detail,at) VALUES(?,'账户','注册',?,'',?)",params![name,username,crate::timestamp(now())])?;
        let mut response = signed_in(db,user, token)?;
        *response.status_mut() = StatusCode::CREATED;
        Ok(response)
    })
    .await
}

#[derive(Deserialize)]
pub struct Profile {
    name: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    dorm: Option<String>,
}

pub async fn profile(api: Api, Input(c): Input<Profile>) -> ApiResult<Json<User>> {
    api.authenticated(move |db, mut user| {
        if let Some(s) = c.name {
            user.name = field(&s, "姓名", 2, 32)?;
        }
        if let Some(s) = c.phone {
            user.phone = if s.trim().is_empty() {
                String::new()
            } else {
                phone(&s)?
            };
        }
        if let Some(s) = c.email {
            user.email = email(&s)?;
        }
        if let Some(s) = c.dorm {
            user.dorm = field(&s, "所在楼栋", 0, 60)?;
        }
        db.execute(
            "UPDATE users SET name=?,phone=?,email=?,dorm=? WHERE id=?",
            params![user.name, user.phone, user.email, user.dorm, user.id],
        )?;
        Ok(user)
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Password {
    old_password: String,
    new_password: String,
}

pub async fn password(api: Api, Input(c): Input<Password>) -> ApiResult<Json<Value>> {
    let current_token = api.token_hash.clone();
    api.authenticated(move |db, user| {
        let stored: String = db.query_row(
            "SELECT password_hash FROM users WHERE id=?",
            [user.id],
            |r| r.get(0),
        )?;
        if !verify(&stored, &c.old_password) {
            return Err(Error::bad("原密码不正确"));
        }
        if c.new_password == c.old_password {
            return Err(Error::bad("新密码不能与原密码相同"));
        }
        db.execute(
            "UPDATE users SET password_hash=? WHERE id=?",
            params![hash(&c.new_password)?, user.id],
        )?;
        db.execute(
            "DELETE FROM sessions WHERE user_id=? AND token_hash<>?",
            params![user.id, current_token],
        )?;
        Ok(json!({"ok":true}))
    })
    .await
}

pub async fn users(api: Api) -> ApiResult<Json<Vec<User>>> {
    api.authenticated(|db, user| {
        user.require_admin()?;
        Ok(db
            .prepare(&format!(
                "SELECT u.*, u.id IN ({DEMO_ACCOUNTS}) AS demo_account FROM ({USERS}) u ORDER BY u.id"
            ))?
            .query_map([], |row| {
                let mut account = User::row(row)?;
                account.demo_account = row.get::<_, bool>("demo_account")?.then_some(true);
                Ok(account)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    })
    .await
}

pub async fn demo_password(
    api: Api,
    Path(id): Path<i64>,
    Input(c): Input<Password>,
) -> ApiResult<Json<Value>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        let eligible: bool =
            db.query_row(&format!("SELECT ? IN ({DEMO_ACCOUNTS})"), [id], |r| {
                r.get(0)
            })?;
        if !eligible {
            return Err(Error::forbidden());
        }
        let stored: String = db.query_row(
            "SELECT password_hash FROM users WHERE id=?",
            [user.id],
            |r| r.get(0),
        )?;
        if !verify(&stored, &c.old_password) {
            return Err(Error::bad("管理员密码不正确"));
        }
        if c.new_password == c.old_password {
            return Err(Error::bad("演示密码不能与管理员密码相同"));
        }
        db.execute(
            "UPDATE users SET password_hash=? WHERE id=?",
            params![hash(&c.new_password)?, id],
        )?;
        db.execute("DELETE FROM sessions WHERE user_id=?", [id])?;
        Ok(json!({"ok":true}))
    })
    .await
}

#[derive(Deserialize)]
pub struct Enable {
    enabled: bool,
}

pub async fn enable(
    api: Api,
    Path(id): Path<i64>,
    Input(c): Input<Enable>,
) -> ApiResult<Json<User>> {
    api.authenticated(move |db, user| {
        user.require_admin()?;
        let target = get(db, id)?;
        if target.role == "admin" {
            return Err(Error::forbidden());
        }
        if !c.enabled
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM jobs WHERE driver=? AND finished IS NULL)",
                [id],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::conflict("请先完成配送或由管理员撤回任务"));
        }
        db.execute(
            "UPDATE users SET enabled=? WHERE id=?",
            params![c.enabled, id],
        )?;
        if !c.enabled {
            db.execute("DELETE FROM sessions WHERE user_id=?", [id])?;
        }
        get(db, id)
    })
    .await
}
