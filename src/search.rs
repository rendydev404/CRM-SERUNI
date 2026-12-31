//! Pencarian cepat di kotak atas: customer, pesanan, dan chat sekaligus, dipanggil sambil pengguna mengetik.
use crate::{auth::User, customers::like, error::ApiResult, phone, state::AppState};
use axum::{Json, Router, extract::{Query, State}, routing::get};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const CUSTOMERS: i64 = 6;
const ORDERS: i64 = 4;
const CHATS: i64 = 3;

#[derive(Debug, Default, Deserialize)]
struct SearchQuery {
    #[serde(default)]
    q: String,
}
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct FoundCustomer {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub username: Option<String>,
    pub tiktok_name: Option<String>,
    pub city: String,
    pub channel: String,
    pub orders_count: i32,
    pub total_spent: i64,
    /// Hari sejak terakhir beli.
    pub days: Option<i32>,
    pub last_summary: Option<String>,
    pub opted_out: bool,
}
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct FoundOrder {
    pub id: i64,
    pub order_no: String,
    pub tracking: String,
    pub channel: String,
    pub summary: String,
    pub total: i64,
    pub ordered_at: DateTime<Utc>,
    pub customer_id: i64,
    pub customer: String,
}
/// Chat dari orang yang belum ada di data customer.
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct FoundChat {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub snippet: String,
    pub last_at: DateTime<Utc>,
}
#[derive(Debug, Default, Serialize, TS)]
#[ts(export)]
pub struct Found {
    pub customers: Vec<FoundCustomer>,
    /// Masih ada customer lain yang cocok.
    pub more: bool,
    pub orders: Vec<FoundOrder>,
    pub chats: Vec<FoundChat>,
}

async fn search(_: User, State(st): State<AppState>, Query(q): Query<SearchQuery>) -> ApiResult<Json<Found>> {
    let text: String = q.q.trim().chars().take(80).collect();
    if text.chars().count() < 2 {
        return Ok(Json(Found::default()));
    }
    let any = like(&text);
    let digits = phone::digits(&text).map(|d| format!("%{d}%"));
    // Nama yang diawali ketikan didahulukan, lalu yang terakhir belanja.
    let customers = sqlx::query_as::<_, FoundCustomer>("select c.id, c.name, c.phone, c.username, c.tiktok_name, c.city, c.channel, c.orders_count, c.total_spent, current_date - c.last_order_at::date as days, c.opted_out,
            (select o.summary from orders o where o.customer_id = c.id and not o.cancelled order by o.ordered_at desc, o.id desc limit 1) as last_summary
        from (select * from customers where name ilike $1 or username ilike $1 or tiktok_name ilike $1 or phone_key like $2 order by name ilike $3 desc, last_order_at desc nulls last, id desc limit $4) c order by c.name ilike $3 desc, c.last_order_at desc nulls last, c.id desc")
        .bind(&any).bind(&digits).bind(&any[1..]).bind(CUSTOMERS + 1).fetch_all(&st.db);
    // Nomor pesanan dan resi selalu memuat angka; tanpa syarat ini setiap ketikan nama ikut mencari di semua pesanan.
    let number = (text.chars().count() >= 3 && text.chars().any(|c| c.is_ascii_digit())).then(|| any.clone());
    let orders = sqlx::query_as::<_, FoundOrder>("select o.id, o.order_no, o.tracking, o.channel, o.summary, o.total, o.ordered_at, o.customer_id, c.name as customer from orders o join customers c on c.id = o.customer_id
        where (o.order_no ilike $1 or (o.tracking <> '' and o.tracking ilike $1)) and o.order_no not like 'AUTO-%' order by o.ordered_at desc, o.id desc limit $2").bind(&number).bind(ORDERS).fetch_all(&st.db);
    let chats = sqlx::query_as::<_, FoundChat>("select h.id, coalesce(nullif(h.name, ''), h.phone) as name, h.phone, h.snippet, h.last_at from chats h where (h.name ilike $1 or h.phone_key like $2)
        and not exists (select 1 from customers c where c.phone_key = h.phone_key) order by h.last_at desc, h.id desc limit $3").bind(&any).bind(&digits).bind(CHATS).fetch_all(&st.db);
    let (mut customers, orders, chats) = tokio::try_join!(customers, orders, chats)?;
    let more = customers.len() as i64 > CUSTOMERS;
    customers.truncate(CUSTOMERS as usize);
    Ok(Json(Found { customers, more, orders, chats }))
}

pub fn router() -> Router<AppState> {
    Router::new().route("/search", get(search))
}
