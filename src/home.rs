//! Beranda: keadaan sekarang (pesan pertama, siapa yang perlu disapa) dan perkembangan satu periode. Semua dihitung PostgreSQL.
use crate::{auth::User, cache, channel, chat, customers::{COLS, CustomerRow, GREET}, error::ApiResult, market, period::{PeriodQuery, Range, today}, rules, state::AppState, wa::{self, WaCounts}};
use axum::{Json, Router, extract::{Query, State}, http::header, response::IntoResponse, routing::get};
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{AssertSqlSafe, PgPool};
use std::collections::HashMap;
use ts_rs::TS;

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct LastImport {
    pub channel: String,
    pub file_name: String,
    pub created_at: DateTime<Utc>,
    pub days: i32,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Now {
    pub customers: i64,
    pub wa: WaCounts,
    /// Pengiriman menyala, token terpasang, dan template terisi.
    pub wa_enabled: bool,
    pub wa_connected: bool,
    /// Ada jenis pesan yang siap dikirim.
    pub wa_ready: bool,
    pub wa_paused: String,
    pub last_import: Option<LastImport>,
    /// Chat customer yang belum dijawab AI maupun admin.
    pub chat_waiting: i64,
    pub greet: Vec<CustomerRow>,
}

async fn now(_: User, State(st): State<AppState>) -> ApiResult<Json<Now>> {
    let db = &st.db;
    let customers = sqlx::query_scalar("select count(*) from customers").fetch_one(db);
    let last = sqlx::query_as("select channel, file_name, created_at, current_date - created_at::date as days from imports where status = 'applied' order by id desc limit 1").fetch_optional(db);
    let greet = sqlx::query_as(AssertSqlSafe(format!("select {COLS} from customers c left join lateral (select * from wa_messages m where m.customer_id = c.id order by m.id desc limit 1) w on true where {GREET} and not c.opted_out and (c.phone_key is not null or c.username is not null) order by c.total_spent desc, c.id desc limit 6"))).fetch_all(db);
    let (customers, wa, s, last_import, greet, chat_waiting, ready, shops) = tokio::try_join!(customers, wa::counts(db), wa::settings(db), last, greet, chat::waiting(db), rules::ready(db), market::api::waiting(db))?;
    Ok(Json(Now { customers, wa, wa_enabled: s.enabled, wa_connected: st.cfg.wa.is_some(), wa_ready: !ready.is_empty(), wa_paused: s.paused_reason, last_import, chat_waiting: chat_waiting + shops.0 + shops.1, greet }))
}

#[derive(Debug, Clone, PartialEq, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ChannelTotal {
    pub channel: String,
    pub orders: i64,
    pub value: i64,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Compare {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub value: i64,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct TrendPoint {
    /// Hari itu, atau tanggal 1 bulannya bila `unit` = "month".
    pub at: NaiveDate,
    /// Nilai belanja per toko, urutannya sama dengan `channels`.
    pub values: Vec<i64>,
}
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct TopProduct {
    pub name: String,
    pub qty: i64,
}
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct TopCustomer {
    pub id: i64,
    pub name: String,
    pub orders: i64,
    pub total: i64,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Growth {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Terbesar dulu.
    pub channels: Vec<ChannelTotal>,
    pub previous: Option<Compare>,
    pub buyers: i64,
    /// Pembeli yang pernah belanja sebelum periode ini, atau belanja lebih dari sekali di dalamnya.
    pub returning: i64,
    /// "day" | "month"
    pub unit: String,
    pub trend: Vec<TrendPoint>,
    pub products: Vec<TopProduct>,
    pub customers: Vec<TopCustomer>,
}

/// Pembanding yang adil: bulan / tahun berjalan dengan tanggal yang sama di bulan / tahun lalu, selain itu rentang sepanjang sama tepat sebelumnya.
fn previous(period: &str, a: NaiveDate, b: NaiveDate) -> (NaiveDate, NaiveDate) {
    match period {
        "" | "month" => (a - Months::new(1), b - Months::new(1)),
        "last_month" => (a - Months::new(1), a - Days::new(1)),
        "year" => (a - Months::new(12), b - Months::new(12)),
        _ => {
            let days = Days::new((b - a).num_days().max(0) as u64 + 1);
            (a - days, b - days)
        }
    }
}

async fn value(db: &PgPool, range: Option<(NaiveDate, NaiveDate)>) -> sqlx::Result<Option<Compare>> {
    let Some((from, to)) = range else { return Ok(None) };
    let value = sqlx::query_scalar("select coalesce(sum(total), 0)::bigint from orders where ordered_at >= $1 and ordered_at < $2 and not cancelled").bind(from).bind(to + Days::new(1)).fetch_one(db).await?;
    Ok(Some(Compare { from, to, value }))
}

async fn growth(_: User, State(st): State<AppState>, Query(q): Query<PeriodQuery>) -> ApiResult<impl IntoResponse> {
    let range = q.range()?;
    let body = cache::json(&st, format!("growth {} {} {:?} {:?}", today(), q.period, range.from, range.to), compute(&st, &q, range)).await?;
    Ok(([(header::CONTENT_TYPE, "application/json")], body))
}

async fn compute(st: &AppState, q: &PeriodQuery, Range { from, to }: Range) -> ApiResult<Growth> {
    let db = &st.db;
    let to = to.unwrap_or_else(today);
    let from = match from {
        Some(d) => d,
        None => sqlx::query_scalar::<_, Option<NaiveDate>>("select min(ordered_at)::date from orders where not cancelled").fetch_one(db).await?.unwrap_or(to).min(to),
    };
    let end = to + Days::new(1);
    let monthly = (to - from).num_days() >= 62;
    let unit = if monthly { "month" } else { "day" };

    let channels = sqlx::query_as::<_, ChannelTotal>("select channel, count(*) as orders, coalesce(sum(total), 0)::bigint as value from orders where ordered_at >= $1 and ordered_at < $2 and not cancelled group by channel").bind(from).bind(end).fetch_all(db);
    let prev = value(db, (q.period != "all").then(|| previous(&q.period, from, to)));
    let buyers = sqlx::query_as::<_, (i64, i64)>("select count(*), count(*) filter (where t.n > 1 or c.first_order_at < $1) from (select customer_id, count(*) as n from orders where ordered_at >= $1 and ordered_at < $2 and not cancelled group by customer_id) t join customers c on c.id = t.customer_id").bind(from).bind(end).fetch_one(db);
    let points = sqlx::query_as::<_, (NaiveDate, String, i64)>("select date_trunc($3, ordered_at)::date as at, channel, sum(total)::bigint from orders where ordered_at >= $1 and ordered_at < $2 and not cancelled group by 1, 2").bind(from).bind(end).bind(unit).fetch_all(db);
    let products = sqlx::query_as::<_, TopProduct>("select i.name, sum(i.qty)::bigint as qty from orders o join order_items i on i.order_id = o.id where o.ordered_at >= $1 and o.ordered_at < $2 and not o.cancelled group by i.name order by qty desc, i.name limit 6").bind(from).bind(end).fetch_all(db);
    let top = sqlx::query_as::<_, TopCustomer>("select c.id, c.name, t.orders, t.total from (select customer_id, count(*) as orders, sum(total)::bigint as total from orders where ordered_at >= $1 and ordered_at < $2 and not cancelled
        group by customer_id order by total desc, customer_id limit 6) t join customers c on c.id = t.customer_id order by t.total desc, c.id").bind(from).bind(end).fetch_all(db);
    let (mut channels, previous, buyers, points, products, customers) = tokio::try_join!(channels, prev, buyers, points, products, top)?;

    // Urutan tetap, supaya susunan dan warna batang tidak berganti saat periodenya diganti.
    channels.sort_by_key(|c| channel::position(&c.channel));
    // Hari tanpa pesanan tetap tampil sebagai nol.
    let mut by: HashMap<(NaiveDate, String), i64> = points.into_iter().map(|(at, c, v)| ((at, c), v)).collect();
    let mut at = if monthly { from.with_day(1).unwrap_or(from) } else { from };
    let mut trend = vec![];
    while at <= to {
        trend.push(TrendPoint { at, values: channels.iter().map(|c| by.remove(&(at, c.channel.clone())).unwrap_or(0)).collect() });
        at = if monthly { at + Months::new(1) } else { at + Days::new(1) };
    }
    Ok(Growth { from, to, channels, previous, buyers: buyers.0, returning: buyers.1, unit: unit.into(), trend, products, customers })
}

pub fn router() -> Router<AppState> {
    Router::new().route("/home/now", get(now)).route("/home/growth", get(growth))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pembanding_periode() {
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        assert_eq!(previous("month", d("2026-03-01"), d("2026-03-31")), (d("2026-02-01"), d("2026-02-28")));
        assert_eq!(previous("last_month", d("2026-02-01"), d("2026-02-28")), (d("2026-01-01"), d("2026-01-31")));
        assert_eq!(previous("7d", d("2026-03-08"), d("2026-03-14")), (d("2026-03-01"), d("2026-03-07")));
    }
}
