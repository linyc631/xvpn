mod dashboard;
mod network;
mod routing;
mod stats;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use chrono::{DateTime, Utc};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{
    FromRow, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{
    collections::HashMap,
    env, fs,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, Notify, Semaphore};

struct Context {
    db: PgPool,
    host: String,
    key: String,
    db_ip: String,
    attempts: Mutex<HashMap<String, (Instant, u32)>>,
    workers: Semaphore,
    notify: Notify,
    status: Mutex<network::Status>,
}
type App = Arc<Context>;
type Result<T> = std::result::Result<T, Failure>;
#[derive(Debug)]
struct Failure(StatusCode, &'static str);
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":self.1}))).into_response()
    }
}
impl From<sqlx::Error> for Failure {
    fn from(e: sqlx::Error) -> Self {
        if e.as_database_error()
            .is_some_and(|x| x.is_unique_violation())
        {
            return Failure(StatusCode::CONFLICT, "用户名已存在");
        }
        eprintln!("database action failed: {:?}", std::mem::discriminant(&e));
        Failure(StatusCode::SERVICE_UNAVAILABLE, "数据库暂时不可用")
    }
}
fn bad(s: &'static str) -> Failure {
    Failure(StatusCode::BAD_REQUEST, s)
}
fn denied() -> Failure {
    Failure(StatusCode::UNAUTHORIZED, "请重新登录")
}
fn busy() -> Failure {
    Failure(StatusCode::TOO_MANY_REQUESTS, "操作过于频繁，请稍后重试")
}
fn missing() -> Failure {
    Failure(StatusCode::NOT_FOUND, "订阅或用户不存在")
}
#[derive(FromRow, Serialize, Clone)]
struct User {
    id: i64,
    username: String,
    admin: bool,
    enabled: bool,
    expires_at: Option<DateTime<Utc>>,
    quota: i64,
    used: i64,
    #[serde(skip)]
    generation: i64,
    #[serde(skip)]
    smart_routing: bool,
    #[serde(skip)]
    note: String,
}
#[derive(Serialize)]
struct ListedUser {
    id: i64,
    username: String,
    admin: bool,
    enabled: bool,
    expires_at: Option<DateTime<Utc>>,
    quota: i64,
    used: i64,
    note: String,
}
impl From<User> for ListedUser {
    fn from(u: User) -> Self {
        Self {
            id: u.id,
            username: u.username,
            admin: u.admin,
            enabled: u.enabled,
            expires_at: u.expires_at,
            quota: u.quota,
            used: u.used,
            note: u.note,
        }
    }
}
impl User {
    fn active(&self) -> bool {
        self.enabled
            && !self.admin
            && self.expires_at.is_none_or(|x| x > Utc::now())
            && (self.quota == 0 || self.used < self.quota)
    }
}
#[derive(FromRow, Serialize)]
struct Node {
    label: String,
    enabled: bool,
    revision: i64,
    watermark: i64,
}
#[derive(FromRow, Serialize)]
struct Audit {
    actor: String,
    action: String,
    subject: String,
    at: DateTime<Utc>,
}
fn digest(s: &str) -> String {
    B64.encode(Sha256::digest(s.as_bytes()))
}
fn cookie(h: &HeaderMap) -> String {
    h.get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .find_map(|s| s.trim().strip_prefix("__Host-xvpn="))
        .unwrap_or("")
        .to_string()
}
fn check_post(h: &HeaderMap) -> Result<()> {
    if h.get("x-xvpn").is_none_or(|v| v != "1") {
        return Err(bad("请求缺少校验标识"));
    }
    Ok(())
}
async fn current(s: &App, h: &HeaderMap, admin: bool) -> Result<User> {
    let value = cookie(h);
    if value.len() != 43 {
        return Err(denied());
    }
    let u=sqlx::query_as::<_,User>("select u.* from dev.xvpn_sessions t join dev.xvpn_users u on u.id=t.uid where digest=$1 and t.expires_at>now() and u.enabled")
 .bind(digest(&value)).fetch_optional(&s.db).await?.ok_or_else(denied)?;
    if admin && !u.admin {
        return Err(Failure(StatusCode::FORBIDDEN, "仅管理员可访问"));
    }
    Ok(u)
}
fn hash_pass(password: &str) -> anyhow::Result<String> {
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|x| x.to_string())
        .map_err(|_| anyhow::anyhow!("password hash failed"))
}
async fn new_hash(s: &App, password: String) -> Result<String> {
    if !(12..=128).contains(&password.len()) {
        return Err(bad("密码须为 12 至 128 字节"));
    }
    let _permit = s.workers.try_acquire().map_err(|_| busy())?;
    tokio::task::spawn_blocking(move || hash_pass(&password))
        .await
        .map_err(|_| busy())?
        .map_err(|_| busy())
}
#[derive(Deserialize)]
struct Login {
    username: String,
    password: String,
}
async fn login(State(s): State<App>, h: HeaderMap, Json(p): Json<Login>) -> Result<Response> {
    check_post(&h)?;
    let ip = h
        .get("x-client-ip")
        .and_then(|x| x.to_str().ok())
        .unwrap_or("local")
        .to_owned();
    {
        let mut m = s.attempts.lock().await;
        m.retain(|_, v| v.0.elapsed().as_secs() < 60);
        if m.len() > 4096 {
            return Err(busy());
        }
        let entry = m.entry(ip).or_insert((Instant::now(), 0));
        entry.1 += 1;
        if entry.1 > 10 {
            return Err(busy());
        }
    }
    let _permit = s.workers.try_acquire().map_err(|_| busy())?;
    let row = sqlx::query_as::<_, (i64, String, bool)>(
        "select id,passhash,admin from dev.xvpn_users where username=$1 and enabled",
    )
    .bind(&p.username)
    .fetch_optional(&s.db)
    .await?;
    let stored = row.as_ref().map(|r| r.1.clone());
    let verified = tokio::task::spawn_blocking(move || {
        if let Some(x) = stored {
            PasswordHash::new(&x).is_ok_and(|ph| {
                Argon2::default()
                    .verify_password(p.password.as_bytes(), &ph)
                    .is_ok()
            })
        } else {
            let _ = hash_pass(&p.password);
            false
        }
    })
    .await
    .map_err(|_| busy())?;
    let Some((id, ph, admin)) = row.filter(|_| verified) else {
        return Err(Failure(StatusCode::UNAUTHORIZED, "账号或密码错误"));
    };
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token = B64.encode(bytes);
    let count=sqlx::query("insert into dev.xvpn_sessions(digest,uid,expires_at) select $1,id,now()+interval '12 hours' from dev.xvpn_users where id=$2 and passhash=$3 and enabled")
 .bind(digest(&token)).bind(id).bind(ph).execute(&s.db).await?.rows_affected();
    if count != 1 {
        return Err(denied());
    }
    Ok((
        [(
            header::SET_COOKIE,
            format!(
                "__Host-xvpn={token}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=43200"
            ),
        )],
        Json(json!({"admin":admin})),
    )
        .into_response())
}
async fn logout(State(s): State<App>, h: HeaderMap) -> Result<Response> {
    check_post(&h)?;
    sqlx::query("delete from dev.xvpn_sessions where digest=$1 or expires_at<=now()")
        .bind(digest(&cookie(&h)))
        .execute(&s.db)
        .await?;
    Ok((
        [(
            header::SET_COOKIE,
            "__Host-xvpn=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0",
        )],
        Json(json!({})),
    )
        .into_response())
}
async fn summary(State(s): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let me = current(&s, &h, false).await?;
    let node = sqlx::query_as::<_, Node>("select * from dev.xvpn_node where id=1")
        .fetch_one(&s.db)
        .await?;
    let status = s.status.lock().await.view();
    if me.admin {
        let (users, logs) = tokio::try_join!(
            sqlx::query_as::<_, User>(
                "select * from dev.xvpn_users where not admin order by id desc"
            )
            .fetch_all(&s.db),
            sqlx::query_as::<_, Audit>("select * from dev.xvpn_audit order by id desc limit 25")
                .fetch_all(&s.db)
        )?;
        let users: Vec<ListedUser> = users.into_iter().map(ListedUser::from).collect();
        Ok(Json(
            json!({"me":me,"users":users,"logs":logs,"node":node,"status":status}),
        ))
    } else {
        Ok(Json(
            json!({"me":me,"node":node,"status":status,"profile":network::info(&s,&me,&node)}),
        ))
    }
}
async fn details(State(s): State<App>, h: HeaderMap, Path(id): Path<i64>) -> Result<Json<Value>> {
    current(&s, &h, true).await?;
    let u = sqlx::query_as::<_, User>("select * from dev.xvpn_users where id=$1 and not admin")
        .bind(id)
        .fetch_optional(&s.db)
        .await?
        .ok_or_else(missing)?;
    let n = sqlx::query_as::<_, Node>("select * from dev.xvpn_node where id=1")
        .fetch_one(&s.db)
        .await?;
    Ok(Json(network::info(&s, &u, &n)))
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Edit {
    action: String,
    id: i64,
    username: String,
    password: String,
    enabled: bool,
    quota: i64,
    expires_at: Option<DateTime<Utc>>,
    label: String,
    note: String,
}
fn valid_name(n: &str) -> bool {
    (3..=32).contains(&n.len())
        && n.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}
fn normalize_note(n: &str) -> Result<String> {
    let note = n.trim();
    if note.chars().count() > 200 || note.chars().any(|c| c.is_control() && c != '\n') {
        return Err(bad("备注最多 200 字，且不能包含换行以外的控制字符"));
    }
    Ok(note.to_string())
}
async fn manage(State(s): State<App>, h: HeaderMap, Json(p): Json<Edit>) -> Result<Json<Value>> {
    check_post(&h)?;
    let me = current(&s, &h, p.action != "password").await?;
    if !(0..=9_000_000_000_000_000).contains(&p.quota) {
        return Err(bad("流量限制无效"));
    }
    let mut tx = s.db.begin().await?;
    let subject: String;
    match p.action.as_str() {
        "create" => {
            if !valid_name(&p.username) {
                return Err(bad("用户名为 3–32 位英文、数字、点、横线或下划线"));
            }
            let ph = new_hash(&s, p.password).await?;
            sqlx::query("insert into dev.xvpn_users(username,passhash,expires_at,quota,smart_routing) values($1,$2,$3,$4,true)").bind(&p.username).bind(ph).bind(p.expires_at).bind(p.quota).execute(&mut *tx).await?;
            subject = p.username;
        }
        "password" => {
            let ph = new_hash(&s, p.password).await?;
            sqlx::query("update dev.xvpn_users set passhash=$1 where id=$2")
                .bind(ph)
                .bind(me.id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("delete from dev.xvpn_sessions where uid=$1")
                .bind(me.id)
                .execute(&mut *tx)
                .await?;
            subject = me.username.clone();
        }
        "node" => {
            if p.label.trim().is_empty()
                || p.label.len() > 64
                || p.label.chars().any(char::is_control)
            {
                return Err(bad("节点名称无效"));
            }
            sqlx::query(
                "update dev.xvpn_node set label=$1,enabled=$2,revision=revision+1 where id=1",
            )
            .bind(p.label.trim())
            .bind(p.enabled)
            .execute(&mut *tx)
            .await?;
            subject = p.label;
        }
        "edit" | "rotate" | "reset" | "reset_password" | "delete" | "note" => {
            subject = sqlx::query_scalar(
                "select username from dev.xvpn_users where id=$1 and not admin for update",
            )
            .bind(p.id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(missing)?;
            if p.action == "note" {
                let note = normalize_note(&p.note)?;
                sqlx::query("update dev.xvpn_users set note=$2 where id=$1")
                    .bind(p.id)
                    .bind(note)
                    .execute(&mut *tx)
                    .await?;
            } else {
                let q = match p.action.as_str() {
                    "edit" => sqlx::query(
                        "update dev.xvpn_users set enabled=$2,quota=$3,expires_at=$4 where id=$1",
                    )
                    .bind(p.id)
                    .bind(p.enabled)
                    .bind(p.quota)
                    .bind(p.expires_at),
                    "rotate" => {
                        sqlx::query("update dev.xvpn_users set generation=generation+1 where id=$1")
                            .bind(p.id)
                    }
                    "reset" => {
                        sqlx::query("update dev.xvpn_users set used=0 where id=$1").bind(p.id)
                    }
                    "reset_password" => {
                        sqlx::query("update dev.xvpn_users set passhash=$2 where id=$1")
                            .bind(p.id)
                            .bind(new_hash(&s, p.password).await?)
                    }
                    _ => sqlx::query("delete from dev.xvpn_users where id=$1").bind(p.id),
                };
                q.execute(&mut *tx).await?;
                if p.action == "reset_password" || (p.action == "edit" && !p.enabled) {
                    sqlx::query("delete from dev.xvpn_sessions where uid=$1")
                        .bind(p.id)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
        _ => return Err(bad("不支持的操作")),
    }
    sqlx::query("insert into dev.xvpn_audit(actor,action,subject) values($1,$2,$3)")
        .bind(me.username)
        .bind(&p.action)
        .bind(subject)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    if p.action != "note" {
        s.notify.notify_one();
    }
    Ok(Json(json!({"ok":true})))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let opts = PgConnectOptions::new()
        .host(&env::var("DB_HOST")?)
        .port(env::var("DB_PORT")?.parse()?)
        .username(&env::var("DB_USER")?)
        .database(&env::var("DB_NAME")?)
        .password(&fs::read_to_string("/secrets/db_password")?)
        .ssl_mode(PgSslMode::VerifyFull)
        .ssl_root_cert("/secrets/db.crt")
        .statement_cache_capacity(64);
    let db = PgPoolOptions::new()
        .max_connections(6)
        .min_connections(2)
        .acquire_timeout(Duration::from_secs(15))
        .connect_with(opts)
        .await?;
    let mut tx = db.begin().await?;
    sqlx::raw_sql(include_str!("../migrations/001.sql"))
        .execute(&mut *tx)
        .await?;
    if !sqlx::query_scalar::<_, bool>("select exists(select 1 from dev.xvpn_users where admin)")
        .fetch_one(&mut *tx)
        .await?
    {
        let ph = hash_pass(fs::read_to_string("/secrets/bootstrap")?.trim())?;
        sqlx::query("insert into dev.xvpn_users(username,passhash,admin) values('admin',$1,true)")
            .bind(ph)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    let s = Arc::new(Context {
        db,
        host: env::var("PUBLIC_HOST")?,
        key: fs::read_to_string("/secrets/key")?,
        db_ip: env::var("DB_IP")?,
        attempts: Mutex::default(),
        workers: Semaphore::new(2),
        notify: Notify::new(),
        status: Mutex::default(),
    });
    tokio::spawn(network::sync(s.clone()));
    let app = Router::new()
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/summary", get(summary))
        .route("/api/manage", post(manage))
        .route("/api/profile/{id}", get(details))
        .route("/api/stats", get(stats::overview))
        .route("/api/stats/{id}", get(stats::user))
        .route("/api/dashboard", get(dashboard::overview))
        .route("/api/routing", post(routing::set_mode))
        .route("/rules/shadowrocket.conf", get(routing::shadowrocket))
        .route("/sub/{token}", get(network::subscription))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(8192))
        .with_state(s);
    axum::serve(tokio::net::TcpListener::bind("0.0.0.0:3000").await?, app).await?;
    Ok(())
}
#[test]
fn names() {
    assert!(valid_name("test-01"));
    assert!(!valid_name("a/b"));
    assert!(!valid_name("x"));
}
#[test]
fn notes() {
    assert_eq!(normalize_note("  办公室备用  ").unwrap(), "办公室备用");
    assert_eq!(normalize_note("").unwrap(), "");
    assert_eq!(normalize_note("第一行\n第二行").unwrap(), "第一行\n第二行");
    assert!(normalize_note(&"字".repeat(200)).is_ok());
    assert!(normalize_note(&"字".repeat(201)).is_err());
    assert!(normalize_note("坏\u{0007}备注").is_err());
}
