//! Login dengan email + kata sandi, sesi di database (cookie HttpOnly), dan pengelolaan akun.
use crate::{error::{ApiResult, AppError, Fields}, state::AppState};
use argon2::{Argon2, password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash}};
use axum::{Json, Router, extract::{ConnectInfo, FromRequestParts, OptionalFromRequestParts, Path, Request, State}, http::{HeaderMap, HeaderValue, Method, header, request::Parts}, middleware::Next, response::{IntoResponse, Response}, routing::{get, post, put}};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{net::{IpAddr, SocketAddr}, sync::LazyLock, time::{Duration, Instant}};
use ts_rs::TS;

const COOKIE: &str = "crm_sesi";
const SESSION_DAYS: i32 = 14;
/// Salah masuk per email dari satu alamat, dan per alamat untuk semua email.
const MAX_TRIES: u32 = 8;
const MAX_TRIES_IP: u32 = 60;
const LOCK: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Me {
    pub id: i64,
    pub name: String,
    pub email: String,
    /// "admin" atau "cs"
    pub role: String,
    /// Tur panduan sudah dilihat atau dilewati.
    pub toured: bool,
}

/// Pengguna yang sedang masuk. Dipakai sebagai argumen handler: tanpa sesi yang sah permintaan ditolak 401.
#[derive(Debug, Clone)]
pub struct User(pub Me);
/// Sama, tetapi hanya untuk admin (403 untuk CS).
pub struct Admin(pub Me);

fn token(headers: &HeaderMap) -> Option<Vec<u8>> {
    let raw = headers.get_all(header::COOKIE).iter().filter_map(|h| h.to_str().ok()).flat_map(|h| h.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('='))?;
    let bytes = hex::decode(raw).ok().filter(|b| b.len() == 32)?;
    Some(Sha256::digest(&bytes).to_vec())
}

async fn session(headers: &HeaderMap, st: &AppState) -> ApiResult<Option<Me>> {
    let Some(hash) = token(headers) else { return Ok(None) };
    Ok(sqlx::query_as("select u.id, u.name, u.email, u.role, u.toured from sessions s join users u on u.id = s.user_id where s.token_hash = $1 and s.expires_at > now() and u.active")
        .bind(hash).fetch_optional(&st.db).await?)
}

impl FromRequestParts<AppState> for User {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> ApiResult<Self> {
        session(&parts.headers, st).await?.map(User).ok_or(AppError::Unauthorized)
    }
}
impl OptionalFromRequestParts<AppState> for User {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> ApiResult<Option<Self>> {
        Ok(session(&parts.headers, st).await?.map(User))
    }
}
impl FromRequestParts<AppState> for Admin {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> ApiResult<Self> {
        let me = session(&parts.headers, st).await?.ok_or(AppError::Unauthorized)?;
        if me.role == "admin" { Ok(Admin(me)) } else { Err(AppError::Forbidden) }
    }
}

/// Semua perubahan data wajib membawa header `X-CRM: 1`. Situs lain tidak bisa memasangnya tanpa izin CORS, jadi permintaan palsu ditolak.
pub async fn same_site(req: Request, next: Next) -> Response {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if !safe && !req.uri().path().contains("/webhooks/") && !req.headers().contains_key("x-crm") {
        return AppError::Forbidden.into_response();
    }
    next.run(req).await
}

pub async fn hash_password(plain: String) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || Argon2::default().hash_password(plain.as_bytes()).map(|h| h.to_string()).map_err(|e| anyhow::anyhow!("argon2: {e}"))).await?
}
/// Akun tidak ada tetap menghitung hash, supaya lama jawabannya tidak membocorkan email mana yang terdaftar.
async fn verify(plain: String, hash: Option<String>) -> anyhow::Result<bool> {
    static DUMMY: LazyLock<String> = LazyLock::new(|| Argon2::default().hash_password(b"bukan kata sandi siapa pun").expect("argon2").to_string());
    Ok(tokio::task::spawn_blocking(move || {
        let known = hash.is_some();
        let hash = hash.unwrap_or_else(|| DUMMY.clone());
        let ok = PasswordHash::new(&hash).is_ok_and(|h| Argon2::default().verify_password(plain.as_bytes(), &h).is_ok());
        known && ok
    }).await?)
}

fn cookie(st: &AppState, value: &str, max_age: i64) -> HeaderValue {
    let secure = if st.cfg.cookie_secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}")).expect("cookie ascii")
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct LoginInput {
    pub email: String,
    pub password: String,
}

/// Alamat pengunjung. X-Forwarded-For hanya dipercaya bila koneksinya datang dari proxy di jaringan sendiri, dan yang dipakai
/// entri terakhir (ditulis proxy itu), karena entri sebelumnya bisa dikarang pengirim.
fn client_ip(peer: Option<IpAddr>, headers: &HeaderMap) -> String {
    let proxied = match peer {
        Some(IpAddr::V4(a)) => a.is_loopback() || a.is_private(),
        Some(IpAddr::V6(a)) => a.is_loopback() || a.is_unique_local() || a.to_ipv4_mapped().is_some_and(|a| a.is_loopback() || a.is_private()),
        None => false,
    };
    let forwarded = headers.get_all("x-forwarded-for").iter().next_back().and_then(|h| h.to_str().ok()).and_then(|h| h.rsplit(',').next()?.trim().parse::<IpAddr>().ok());
    forwarded.filter(|_| proxied).or(peer).map(|a| a.to_string()).unwrap_or_default()
}

async fn login(State(st): State<AppState>, addr: Option<axum::Extension<ConnectInfo<SocketAddr>>>, headers: HeaderMap, Json(input): Json<LoginInput>) -> ApiResult<Response> {
    let wrong = || AppError::bad("Email atau kata sandi salah.");
    let email = input.email.trim().to_lowercase();
    if email.len() > 200 || input.password.len() > 800 {
        return Err(wrong());
    }
    let ip = client_ip(addr.map(|a| a.0.0.ip()), &headers);
    let who = format!("{email}|{ip}");
    {
        let mut tries = st.login_tries.lock().unwrap_or_else(|e| e.into_inner());
        tries.retain(|_, (_, at)| at.elapsed() < LOCK);
        // Dihitung sebelum kata sandi diperiksa, jadi banyak percobaan bersamaan tidak lolos dari batas.
        for (key, max) in [(ip.clone(), MAX_TRIES_IP), (who.clone(), MAX_TRIES)] {
            let e = tries.entry(key).or_insert((0, Instant::now()));
            if e.0 >= max {
                return Err(AppError::TooMany);
            }
            *e = (e.0 + 1, Instant::now());
        }
    }
    let _turn = tokio::time::timeout(Duration::from_secs(5), st.hashing.acquire()).await.map_err(|_| AppError::TooMany)?.map_err(anyhow::Error::from)?;
    let row: Option<(i64, String, String, String, String, bool)> = sqlx::query_as("select id, name, email, role, password_hash, toured from users where lower(email) = $1 and active").bind(&email).fetch_optional(&st.db).await?;
    if !verify(input.password, row.as_ref().map(|r| r.4.clone())).await? {
        return Err(wrong());
    }
    let (id, name, email, role, _, toured) = row.ok_or(AppError::Unauthorized)?;
    {
        let mut tries = st.login_tries.lock().unwrap_or_else(|e| e.into_inner());
        tries.remove(&who);
        tries.remove(&ip);
    }

    let mut raw = [0u8; 32];
    rand::rng().fill_bytes(&mut raw);
    sqlx::query("delete from sessions where expires_at < now()").execute(&st.db).await?;
    sqlx::query("insert into sessions (token_hash, user_id, expires_at) values ($1, $2, now() + make_interval(days => $3))")
        .bind(Sha256::digest(raw).to_vec()).bind(id).bind(SESSION_DAYS).execute(&st.db).await?;
    let mut res = Json(Me { id, name, email, role, toured }).into_response();
    res.headers_mut().insert(header::SET_COOKIE, cookie(&st, &hex::encode(raw), i64::from(SESSION_DAYS) * 86400));
    Ok(res)
}

async fn logout(State(st): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(hash) = token(&headers) {
        sqlx::query("delete from sessions where token_hash = $1").bind(hash).execute(&st.db).await?;
    }
    let mut res = axum::http::StatusCode::NO_CONTENT.into_response();
    res.headers_mut().insert(header::SET_COOKIE, cookie(&st, "", 0));
    Ok(res)
}

/// null bila belum masuk (bukan 401), supaya layar masuk tidak dianggap kesalahan.
async fn me(user: Option<User>) -> Json<Option<Me>> {
    Json(user.map(|u| u.0))
}

async fn toured(User(me): User, State(st): State<AppState>) -> ApiResult<axum::http::StatusCode> {
    sqlx::query("update users set toured = true where id = $1").bind(me.id).execute(&st.db).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct PasswordInput {
    pub current: String,
    pub new: String,
}

async fn change_password(User(me): User, State(st): State<AppState>, headers: HeaderMap, Json(input): Json<PasswordInput>) -> ApiResult<axum::http::StatusCode> {
    let hash: String = sqlx::query_scalar("select password_hash from users where id = $1").bind(me.id).fetch_one(&st.db).await?;
    if !verify(input.current, Some(hash)).await? {
        return Err(AppError::field("current", "Kata sandi sekarang salah."));
    }
    check_password(&input.new, "new")?;
    let hash = hash_password(input.new).await?;
    sqlx::query("update users set password_hash = $2 where id = $1").bind(me.id).bind(hash).execute(&st.db).await?;
    // Perangkat lain harus masuk lagi.
    sqlx::query("delete from sessions where user_id = $1 and token_hash <> $2").bind(me.id).bind(token(&headers)).execute(&st.db).await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

fn check_password(p: &str, field: &str) -> ApiResult<()> {
    if (8..=200).contains(&p.chars().count()) { Ok(()) } else { Err(AppError::field(field, "Kata sandi minimal 8 karakter.")) }
}

// ---------------------------------------------------------------------------
// Pengguna (admin)

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct UserRow {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub role: String,
    pub active: bool,
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct UserInput {
    pub name: String,
    pub email: String,
    pub role: String,
    pub active: bool,
    /// Wajib untuk akun baru. Kosong saat mengubah = kata sandi tidak diganti.
    pub password: String,
}

impl UserInput {
    fn clean(mut self, new: bool) -> ApiResult<Self> {
        self.name = self.name.trim().to_string();
        self.email = self.email.trim().to_lowercase();
        let mut f = Fields::default();
        f.check((1..=100).contains(&self.name.chars().count()), "name", "Isi nama.");
        f.check(self.email.len() <= 200 && self.email.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@')), "email", "Email belum benar.");
        f.check(matches!(self.role.as_str(), "admin" | "cs"), "role", "Pilih Admin atau CS.");
        f.done()?;
        if new || !self.password.is_empty() {
            check_password(&self.password, "password")?;
        }
        Ok(self)
    }
}

fn email_taken(e: sqlx::Error) -> AppError {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => AppError::field("email", "Email ini sudah dipakai akun lain."),
        _ => e.into(),
    }
}

async fn users(_: Admin, State(st): State<AppState>) -> ApiResult<Json<Vec<UserRow>>> {
    Ok(Json(sqlx::query_as("select id, name, email, role, active from users order by active desc, lower(name), id limit 500").fetch_all(&st.db).await?))
}

pub async fn insert_user(db: &sqlx::PgPool, input: UserInput) -> ApiResult<i64> {
    let u = input.clean(true)?;
    let hash = hash_password(u.password).await?;
    sqlx::query_scalar("insert into users (name, email, role, active, password_hash) values ($1, $2, $3, $4, $5) returning id")
        .bind(u.name).bind(u.email).bind(u.role).bind(u.active).bind(hash).fetch_one(db).await.map_err(email_taken)
}

async fn create_user(_: Admin, State(st): State<AppState>, Json(input): Json<UserInput>) -> ApiResult<Json<i64>> {
    Ok(Json(insert_user(&st.db, input).await?))
}

async fn update_user(Admin(me): Admin, State(st): State<AppState>, headers: HeaderMap, Path(id): Path<i64>, Json(input): Json<UserInput>) -> ApiResult<axum::http::StatusCode> {
    let u = input.clean(false)?;
    if me.id == id && (!u.active || u.role != "admin") {
        return Err(AppError::bad("Anda tidak bisa menonaktifkan atau menurunkan akun sendiri. Minta admin lain."));
    }
    let hash = if u.password.is_empty() { None } else { Some(hash_password(u.password).await?) };
    let mut tx = st.db.begin().await?;
    let n = sqlx::query("update users set name = $2, email = $3, role = $4, active = $5, password_hash = coalesce($6, password_hash) where id = $1")
        .bind(id).bind(u.name).bind(u.email).bind(u.role).bind(u.active).bind(&hash).execute(&mut *tx).await.map_err(email_taken)?.rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    if !u.active || hash.is_some() {
        // Kata sandi diganti atau akun dimatikan: semua perangkat harus masuk lagi, kecuali perangkat admin yang sedang dipakai ini.
        sqlx::query("delete from sessions where user_id = $1 and token_hash <> $2").bind(id).bind(token(&headers)).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/me", get(me)).route("/auth/toured", post(toured))
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/password", post(change_password))
        .route("/users", get(users).post(create_user))
        .route("/users/{id}", put(update_user))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alamat_pengunjung_tidak_bisa_dikarang() {
        let h = |v: &str| HeaderMap::from_iter([(header::HeaderName::from_static("x-forwarded-for"), HeaderValue::from_str(v).unwrap())]);
        let ip = |s: &str| Some(s.parse::<IpAddr>().unwrap());
        assert_eq!(client_ip(ip("9.9.9.9"), &h("1.1.1.1")), "9.9.9.9", "langsung dari internet: header diabaikan");
        assert_eq!(client_ip(ip("10.0.0.2"), &h("1.1.1.1, 7.7.7.7")), "7.7.7.7", "dari proxy: hanya entri terakhir");
        assert_eq!(client_ip(ip("10.0.0.2"), &h("ngawur")), "10.0.0.2");
    }
}
