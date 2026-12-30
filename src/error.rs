use axum::{Json, http::StatusCode, response::{IntoResponse, Response}};
use serde_json::json;
use std::collections::BTreeMap;

pub type ApiResult<T> = Result<T, AppError>;

/// Pesannya tampil langsung ke pengguna: tulis dalam bahasa Indonesia yang jelas.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("belum login")]
    Unauthorized,
    #[error("tidak punya akses")]
    Forbidden,
    #[error("tidak ditemukan")]
    NotFound,
    #[error("{0}")]
    Bad(String),
    #[error("{0}")]
    Conflict(String),
    #[error("isian belum benar")]
    Fields(BTreeMap<String, String>),
    #[error("terlalu sering mencoba")]
    TooMany,
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl AppError {
    pub fn bad(m: impl Into<String>) -> Self {
        Self::Bad(m.into())
    }
    pub fn conflict(m: impl Into<String>) -> Self {
        Self::Conflict(m.into())
    }
    pub fn field(name: &str, m: impl Into<String>) -> Self {
        Self::Fields(BTreeMap::from([(name.to_string(), m.into())]))
    }
}

/// Pengumpul kesalahan isian: `f.check(syarat, "kolom", "pesan")?` di akhir `f.done()?`.
#[derive(Default)]
pub struct Fields(BTreeMap<String, String>);
impl Fields {
    pub fn check(&mut self, ok: bool, name: &str, message: &str) {
        if !ok {
            self.0.entry(name.to_string()).or_insert_with(|| message.to_string());
        }
    }
    pub fn done(self) -> ApiResult<()> {
        if self.0.is_empty() { Ok(()) } else { Err(AppError::Fields(self.0)) }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let server = "Ada gangguan di server. Coba lagi sebentar.";
        let (status, body) = match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, json!({"message": "Silakan masuk lagi."})),
            Self::Forbidden => (StatusCode::FORBIDDEN, json!({"message": "Akun ini tidak punya akses ke bagian tersebut."})),
            Self::NotFound | Self::Db(sqlx::Error::RowNotFound) => (StatusCode::NOT_FOUND, json!({"message": "Data tidak ditemukan."})),
            // Karakter NUL ditolak PostgreSQL: isian yang salah, bukan gangguan server.
            Self::Db(sqlx::Error::Database(e)) if matches!(e.code().as_deref(), Some("22021" | "22P05")) => {
                (StatusCode::BAD_REQUEST, json!({"message": "Isian memuat karakter yang tidak didukung."}))
            }
            Self::Bad(m) => (StatusCode::BAD_REQUEST, json!({"message": m})),
            Self::Conflict(m) => (StatusCode::CONFLICT, json!({"message": m})),
            Self::Fields(f) => {
                let first = f.values().next().cloned().unwrap_or_default();
                (StatusCode::UNPROCESSABLE_ENTITY, json!({"message": first, "fields": f}))
            }
            Self::TooMany => (StatusCode::TOO_MANY_REQUESTS, json!({"message": "Terlalu sering mencoba. Tunggu beberapa menit."})),
            Self::Db(e) => {
                tracing::error!(error = %e, "database");
                (StatusCode::INTERNAL_SERVER_ERROR, json!({"message": server}))
            }
            Self::Other(e) => {
                tracing::error!(error = %format!("{e:#}"), "kesalahan");
                (StatusCode::INTERNAL_SERVER_ERROR, json!({"message": server}))
            }
        };
        (status, Json(body)).into_response()
    }
}
