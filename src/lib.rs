pub mod ai;
pub mod auth;
pub mod cache;
pub mod channel;
pub mod chat;
pub mod chatgercep;
pub mod config;
pub mod contacts;
pub mod customers;
pub mod erp;
pub mod error;
pub mod home;
pub mod imports;
pub mod knowledge;
pub mod live;
pub mod market;
pub mod media;
pub mod outbox;
pub mod period;
pub mod phone;
pub mod rules;
pub mod search;
pub mod sendwia;
pub mod state;
pub mod templates;
pub mod wa;
mod web;

use axum::{Router, extract::{DefaultBodyLimit, State}, http::{HeaderValue, StatusCode, header}, middleware, routing::get};
use state::AppState;
use std::time::Duration;
use tower_http::{catch_panic::CatchPanicLayer, compression::CompressionLayer, set_header::SetResponseHeaderLayer, timeout::TimeoutLayer, trace::TraceLayer};

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!();

async fn health(State(st): State<AppState>) -> Result<&'static str, StatusCode> {
    sqlx::query("select 1").execute(&st.db).await.map(|_| "ok").map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
}

pub fn app(st: AppState) -> Router {
    let set = |name, value| SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value));
    let api = Router::new()
        .merge(auth::router()).merge(home::router()).merge(customers::router()).merge(imports::router()).merge(wa::router()).merge(templates::router()).merge(chat::router()).merge(market::api::router()).merge(contacts::router()).merge(rules::router()).merge(erp::router()).merge(search::router()).merge(live::router())
        .fallback(|| async { error::AppError::NotFound })
        .layer(middleware::from_fn(auth::same_site))
        .layer(DefaultBodyLimit::max(2 << 20))
        .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(120)))
        .layer(CompressionLayer::new())
        .layer(set(header::CACHE_CONTROL, "no-store"));
    Router::new()
        .nest("/api", api)
        .route("/healthz", get(health))
        .fallback(web::serve)
        .layer(set(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(set(header::X_FRAME_OPTIONS, "DENY"))
        .layer(set(header::REFERRER_POLICY, "same-origin"))
        .layer(set(header::CONTENT_SECURITY_POLICY, "default-src 'self'; img-src 'self' data: https://*.shopee.sg https://*.shopee.co.id https://*.shopeemobile.com https://*.susercontent.com https://*.tokopedia.com https://*.ibyteimg.com https://*.tiktokcdn.com https://media.sendwia.com; media-src https://media.sendwia.com https://*.susercontent.com https://*.tiktokcdn.com; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"))
        .layer(CatchPanicLayer::new())
        // Log hanya memuat metode dan jalur, tanpa isi kotak pencarian.
        .layer(TraceLayer::new_for_http().make_span_with(|r: &axum::http::Request<axum::body::Body>| tracing::info_span!("http", m = %r.method(), p = r.uri().path())))
        .with_state(st)
}
