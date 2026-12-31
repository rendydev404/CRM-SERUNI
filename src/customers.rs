//! Pelanggan: satu baris per nomor HP, atau per akun Shopee / TikTok bila nomornya disensor. Ringkasan belanjanya dijaga trigger database (migrations/0001).
use crate::{auth::User, cache, channel, error::{ApiResult, AppError}, period::today, phone, state::AppState};
use axum::{Json, Router, extract::{Path, Query, State}, http::StatusCode, routing::{get, put}};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, QueryBuilder};
use ts_rs::TS;

// Hari sejak pesanan terakhir. Satu produk habis dalam 30 sampai 45 hari pemakaian. Angkanya juga disebut di layar.
pub const ACTIVE: &str = "c.last_order_at >= current_date - 30";
pub const GREET: &str = "c.last_order_at < current_date - 30 and c.last_order_at >= current_date - 90";
pub const LOST: &str = "c.last_order_at < current_date - 90";

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct CustomerRow {
    pub id: i64,
    pub name: String,
    /// Kosong bila nomornya disensor toko; orangnya dikenali dari `username`.
    pub phone: String,
    /// Username Shopee.
    pub username: Option<String>,
    /// Username TikTok. Baru diketahui bila orangnya pernah chat.
    pub tiktok_name: Option<String>,
    /// Chat TikTok terbarunya.
    pub shop_chat_id: Option<i64>,
    pub channel: String,
    pub city: String,
    pub orders_count: i32,
    pub total_spent: i64,
    /// Hari kalender sejak terakhir beli. null = belum ada pesanan di data.
    pub days: Option<i32>,
    pub opted_out: bool,
    /// Status pesan otomatis terakhir, null = belum pernah.
    pub wa_status: Option<String>,
}
pub const COLS: &str = "c.id, c.name, c.phone, c.username, c.tiktok_name, (select h.id from shop_chats h where h.user_id = c.tiktok_id order by h.last_at desc, h.id desc limit 1) as shop_chat_id, c.channel, c.city, c.orders_count, c.total_spent, current_date - c.last_order_at::date as days, c.opted_out, w.status as wa_status";

#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    #[serde(default)]
    pub segment: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub page: i64,
}
#[derive(Debug, Default, Serialize, Deserialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct CustomerCounts {
    pub all: i64,
    pub aktif: i64,
    pub sapa: i64,
    pub hilang: i64,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct CustomerPage {
    pub rows: Vec<CustomerRow>,
    pub counts: CustomerCounts,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}
const PER_PAGE: i64 = 25;

/// Pola ILIKE yang mencari teks apa adanya (% dan _ bukan wildcard).
pub fn like(text: &str) -> String {
    format!("%{}%", text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

fn filter(b: &mut QueryBuilder<Postgres>, q: &ListQuery) {
    b.push(" where true");
    if channel::label(&q.channel).is_some() {
        b.push(" and c.channel = ").push_bind(q.channel.clone());
    }
    let text = q.q.trim();
    if !text.is_empty() {
        b.push(" and (c.name ilike ").push_bind(like(text)).push(" or c.username ilike ").push_bind(like(text)).push(" or c.tiktok_name ilike ").push_bind(like(text));
        if let Some(d) = phone::digits(text) {
            b.push(" or c.phone_key like ").push_bind(format!("%{d}%"));
        }
        b.push(")");
    }
}

async fn list(_: User, State(st): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<Json<CustomerPage>> {
    let mut b = QueryBuilder::new(format!("select count(*) as all, count(*) filter (where {ACTIVE}) as aktif, count(*) filter (where {GREET}) as sapa, count(*) filter (where {LOST}) as hilang from customers c"));
    filter(&mut b, &q);
    // Tanggal ikut di kuncinya: kelompok customer bergeser tiap ganti hari.
    let key = format!("customers {} {} {}", today(), q.channel, q.q.trim());
    let counts = cache::json::<CustomerCounts, sqlx::Error>(&st, key, async { b.build_query_as().fetch_one(&st.db).await }).await?;
    let counts: CustomerCounts = serde_json::from_slice(&counts).expect("JSON");
    let (total, segment) = match q.segment.as_str() {
        "aktif" => (counts.aktif, Some(ACTIVE)),
        "sapa" => (counts.sapa, Some(GREET)),
        "hilang" => (counts.hilang, Some(LOST)),
        _ => (counts.all, None),
    };
    let page = q.page.clamp(1, ((total + PER_PAGE - 1) / PER_PAGE).max(1));

    let mut b = QueryBuilder::new(format!("select {COLS} from customers c left join lateral (select * from wa_messages m where m.customer_id = c.id order by m.id desc limit 1) w on true"));
    filter(&mut b, &q);
    if let Some(s) = segment {
        b.push(" and ").push(s);
    }
    b.push(match q.sort.as_str() {
        "belanja" => " order by c.total_spent desc, c.id desc",
        "sering" => " order by c.orders_count desc, c.id desc",
        _ => " order by c.last_order_at desc nulls last, c.id desc",
    });
    b.push(" limit ").push_bind(PER_PAGE).push(" offset ").push_bind((page - 1) * PER_PAGE);
    let rows = b.build_query_as().fetch_all(&st.db).await?;
    Ok(Json(CustomerPage { rows, counts, total, page, per_page: PER_PAGE }))
}

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct CustomerProfile {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub username: Option<String>,
    pub tiktok_name: Option<String>,
    pub shop_chat_id: Option<i64>,
    pub channel: String,
    pub city: String,
    pub address: String,
    pub note: String,
    pub opted_out: bool,
    pub orders_count: i32,
    pub total_spent: i64,
    pub first_order_at: Option<DateTime<Utc>>,
    pub last_order_at: Option<DateTime<Utc>>,
    pub wa_status: Option<String>,
    pub wa_body: Option<String>,
    pub wa_error: Option<String>,
    pub wa_at: Option<DateTime<Utc>>,
    pub chat_id: Option<i64>,
}
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct CustomerOrder {
    pub id: i64,
    pub channel: String,
    pub order_no: String,
    pub cancelled: bool,
    /// Dari ERP: unpaid, paid, packed, shipped, completed, cancelled, atau refund. null = dari berkas.
    pub status: Option<String>,
    pub tracking: String,
    pub summary: String,
    pub total: i64,
    pub ordered_at: DateTime<Utc>,
}
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct Favourite {
    pub name: String,
    pub qty: i64,
    pub orders: i64,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct CustomerDetail {
    pub profile: CustomerProfile,
    /// 50 pesanan terbaru, termasuk yang batal.
    pub orders: Vec<CustomerOrder>,
    pub orders_total: i64,
    pub favourites: Vec<Favourite>,
}

async fn show(_: User, State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<Json<CustomerDetail>> {
    let profile = sqlx::query_as("select c.id, c.name, c.phone, c.username, c.tiktok_name, (select h.id from shop_chats h where h.user_id = c.tiktok_id order by h.last_at desc, h.id desc limit 1) as shop_chat_id, c.channel, c.city, c.address, c.note, c.opted_out, c.orders_count, c.total_spent, c.first_order_at, c.last_order_at,
        w.status as wa_status, w.body as wa_body, w.error as wa_error, coalesce(w.sent_at, w.send_at) as wa_at, (select h.id from chats h where h.phone_key = c.phone_key and h.sort_at is not null) as chat_id from customers c left join lateral (select * from wa_messages m where m.customer_id = c.id order by m.id desc limit 1) w on true where c.id = $1").bind(id).fetch_one(&st.db);
    let orders = sqlx::query_as("select id, channel, order_no, cancelled, status, tracking, summary, total, ordered_at from orders where customer_id = $1 order by ordered_at desc, id desc limit 50").bind(id).fetch_all(&st.db);
    let total = sqlx::query_scalar("select count(*) from orders where customer_id = $1").bind(id).fetch_one(&st.db);
    let fav = sqlx::query_as("select i.name, sum(i.qty)::bigint as qty, count(distinct i.order_id) as orders from orders o join order_items i on i.order_id = o.id
        where o.customer_id = $1 and not o.cancelled group by i.name order by qty desc, i.name limit 5").bind(id).fetch_all(&st.db);
    let (profile, orders, orders_total, favourites) = tokio::try_join!(profile, orders, total, fav)?;
    Ok(Json(CustomerDetail { profile, orders, orders_total, favourites }))
}

/// Hanya isian yang diubah yang dikirim, jadi dua orang yang membuka pelanggan yang sama tidak saling menimpa.
#[derive(Deserialize, TS)]
#[ts(export, optional_fields)]
pub struct CustomerInput {
    pub name: Option<String>,
    pub note: Option<String>,
    pub opted_out: Option<bool>,
}
async fn save(_: User, State(st): State<AppState>, Path(id): Path<i64>, Json(input): Json<CustomerInput>) -> ApiResult<StatusCode> {
    let (name, note) = (input.name.map(|s| s.trim().to_string()), input.note.map(|s| s.trim().to_string()));
    let mut f = crate::error::Fields::default();
    f.check(name.as_ref().is_none_or(|n| (1..=120).contains(&n.chars().count())), "name", "Isi nama customer.");
    f.check(note.as_ref().is_none_or(|n| n.chars().count() <= 2000), "note", "Catatan paling panjang 2.000 karakter.");
    f.done()?;
    let mut tx = st.db.begin().await?;
    let n = sqlx::query("update customers set name = coalesce($2, name), name_edited = name_edited or $2 is not null, note = coalesce($3, note), opted_out = coalesce($4, opted_out) where id = $1")
        .bind(id).bind(name).bind(note).bind(input.opted_out).execute(&mut *tx).await?.rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    if input.opted_out == Some(true) {
        crate::wa::skip_opted_out(&mut tx).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> Router<AppState> {
    Router::new().route("/customers", get(list)).route("/customers/{id}", put(save).get(show))
}
