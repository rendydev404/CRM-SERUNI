//! Pesanan dari database ERP Seruni (PostgreSQL), dibaca saja dan hanya yang berubah. Pembeli dikenali dari nomor HP, atau dari username untuk Shopee.
//! TikTok Shop menyensor nama dan nomor sekaligus: pembelinya dikenali dari `user_id`, yang ditanyakan ke TikTok (market/buyers.rs).
use crate::{auth::User, cache, channel, error::ApiResult, imports::parse::{Item, summary}, phone, rules, state::AppState};
use axum::{Json, Router, extract::State, routing::get};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{AssertSqlSafe, PgConnection, PgPool, postgres::{PgConnectOptions, PgPoolOptions}, types::Json as Jsonb};
use std::{collections::HashMap, str::FromStr, time::{Duration, Instant}};
use ts_rs::TS;

const BATCH: usize = 2000;
/// Pesanan yang pembelinya bisa dikenali dari isi ERP saja.
pub const KNOWN: &str = "(o.platform = 'shopee' and o.buyer_name <> '' and o.buyer_name not like '%*%' or o.buyer_phone <> '' and o.buyer_phone not like '%*%')";

/// Pengaman untuk database ERP: hanya bisa membaca, berhenti sendiri bila terlalu lama, dan tidak memakai lebih dari satu inti prosesor.
pub fn connect(url: &str) -> anyhow::Result<PgPool> {
    let opts = PgConnectOptions::from_str(url)?.application_name("crm-seruni")
        .options([("default_transaction_read_only", "on"), ("statement_timeout", "15000"), ("max_parallel_workers_per_gather", "0")]);
    Ok(PgPoolOptions::new().max_connections(2).acquire_timeout(Duration::from_secs(10)).idle_timeout(Duration::from_secs(300)).connect_lazy_with(opts))
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ErpOrder {
    pub id: i64,
    pub order_no: String,
    pub platform: String,
    /// Urutan toko di platform itu (TikTok Shop punya dua).
    pub slot: i32,
    pub crm_type: String,
    pub name: String,
    pub phone: String,
    pub city: String,
    pub courier: String,
    pub tracking: String,
    pub status: String,
    pub refunded: bool,
    pub total: i64,
    pub ordered_at: DateTime<Utc>,
    pub shipped_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    /// `user_id` pembeli TikTok. Tidak ada di ERP.
    #[sqlx(default)]
    pub buyer: String,
}
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ErpItem {
    pub order_id: i64,
    pub name: String,
    pub sku: String,
    pub qty: i32,
}

pub fn source(platform: &str, slot: i32, crm_type: &str) -> &'static str {
    match platform {
        "whatsapp" => if crm_type == "seller" { "seller" } else { "retail" },
        "shopee" => "shopee",
        "tiktok" => if slot == 2 { "tiktok2" } else { "tiktok" },
        "lazada" => "lazada",
        _ => "lainnya",
    }
}
/// Status asli marketplace menjadi tahap yang dipakai CRM, sama dengan src/lib/status.ts di ERP. Yang tidak dikenal dianggap sudah dibayar,
/// supaya pembelinya tidak pernah ditagih karena salah baca.
fn status(o: &ErpOrder) -> &'static str {
    let s = o.status.to_uppercase();
    match s.as_str() {
        _ if o.refunded => "refund",
        "UNPAID" | "INVOICE_PENDING" | "ON_HOLD" => "unpaid",
        "PROCESSED" | "AWAITING_COLLECTION" | "PACKED" => "packed",
        "SHIPPED" | "TO_CONFIRM_RECEIVE" | "IN_TRANSIT" | "DELIVERED" => "shipped",
        "COMPLETED" => "completed",
        _ if s.contains("CANCEL") => "cancelled",
        _ if s.contains("RETURN") || s.contains("REFUND") => "refund",
        _ => "paid",
    }
}

/// Posisi pembacaan: `updated_at` ERP dan id pesanan terakhir yang sudah disalin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cursor {
    at: DateTime<Utc>,
    id: i64,
}
impl Default for Cursor {
    fn default() -> Self {
        Self { at: DateTime::UNIX_EPOCH, id: 0 }
    }
}
pub async fn saved<T: for<'a> Deserialize<'a> + Send + Unpin + 'static>(db: &PgPool, key: &str) -> sqlx::Result<Option<T>> {
    Ok(sqlx::query_scalar::<_, Jsonb<T>>("select value from settings where key = $1").bind(key).fetch_optional(db).await?.map(|j| j.0))
}
pub async fn keep(conn: &mut PgConnection, key: &str, value: serde_json::Value) -> sqlx::Result<()> {
    sqlx::query("insert into settings (key, value) values ($1, $2) on conflict (key) do update set value = excluded.value, updated_at = now()").bind(key).bind(Jsonb(value)).execute(conn).await.map(|_| ())
}

/// Sekali baca dari ERP.
pub struct Batch {
    pub rows: Vec<ErpOrder>,
    pub items: Vec<ErpItem>,
    pub next: Cursor,
    /// Masih ada yang belum dibaca.
    pub full: bool,
}
/// Pesanan yang berubah sesudah `cur` dan memenuhi `which`.
pub async fn read(erp: &PgPool, cur: &Cursor, which: &str, limit: usize) -> sqlx::Result<Batch> {
    let mut c = erp.acquire().await?;
    // Jam ERP diambil sebelum membaca, supaya yang berubah selama pembacaan tidak terlewat.
    let now: DateTime<Utc> = sqlx::query_scalar("select now()").fetch_one(&mut *c).await?;
    // Alamat Shopee: "…, KAB. BOGOR, KECAMATAN, JAWA BARAT, ID, 16810". Alamat TikTok: "Indonesia, Jawa Barat, Kab. Bogor, …".
    let rows: Vec<ErpOrder> = sqlx::query_as(AssertSqlSafe(format!("select o.id::bigint as id, o.order_ref as order_no, o.platform, coalesce(s.app_slot, 1)::int as slot, o.crm_type, o.buyer_name as name, o.buyer_phone as phone,
            coalesce(case o.platform when 'whatsapp' then o.crm_meta->>'kota' when 'tiktok' then split_part(o.address, ',', 3) else initcap(split_part(o.address, ',', -5)) end, '') as city, o.courier, o.tracking_number as tracking, o.mp_status as status,
            o.refund_completed_at is not null as refunded, round(o.subtotal)::bigint as total, o.ordered_at, o.shipped_at, o.updated_at
        from orders o left join shops s on s.id = o.shop_id where (o.updated_at, o.id) > ($1, $2) and not o.is_demo and {which} order by o.updated_at, o.id limit {limit}")))
        .bind(cur.at).bind(cur.id).fetch_all(&mut *c).await?;
    let items: Vec<ErpItem> = if rows.is_empty() { vec![] } else {
        sqlx::query_as("select order_id::bigint as order_id, name, sku, qty from order_items where order_id = any($1::int[]) order by order_id, id").bind(rows.iter().map(|r| r.id as i32).collect::<Vec<_>>()).fetch_all(&mut *c).await?
    };
    let full = rows.len() == limit;
    let next = match rows.last() {
        Some(l) if full => Cursor { at: l.updated_at, id: l.id },
        // Sudah sampai ujung. Mundur dua menit karena transaksi ERP bisa selesai belakangan; membaca ulang pesanan yang sama tidak mengubah apa pun.
        _ => Cursor { at: now - TimeDelta::minutes(2), id: 0 },
    };
    Ok(Batch { rows, items, next, full })
}
/// Setelah salinan pertama yang besar: tanpa ini PostgreSQL mengira tabelnya masih kosong dan harus memeriksa tiap baris, jadi layar pertama dibuka lambat.
pub async fn settle(db: &PgPool) -> sqlx::Result<()> {
    sqlx::query("vacuum (analyze) customers, orders, order_items").execute(db).await.map(|_| ())
}

/// Salin semua yang berubah sejak terakhir. Hasilnya jumlah pesanan yang dibaca.
pub async fn pull(db: &PgPool, erp: &PgPool) -> anyhow::Result<usize> {
    let mut cur = saved::<Cursor>(db, "erp_cursor").await?.unwrap_or_default();
    let mut count = 0;
    loop {
        let b = read(erp, &cur, KNOWN, BATCH).await?;
        count += b.rows.len();
        cur = b.next;
        let mut tx = db.begin().await?;
        store(&mut tx, &b.rows, b.items).await?;
        keep(&mut tx, "erp_cursor", serde_json::to_value(&cur)?).await?;
        tx.commit().await?;
        if !b.full {
            if count > 5000 {
                settle(db).await?;
            }
            return Ok(count);
        }
    }
}

/// Satu pesanan yang pembelinya dikenali.
struct Known<'a> {
    o: &'a ErpOrder,
    /// Sama dengan customers.buyer_key.
    key: String,
    phone_key: Option<String>,
    username: Option<String>,
    tiktok: Option<String>,
    name: String,
    city: String,
    items: Vec<Item>,
}
fn known(o: &ErpOrder, items: Vec<Item>) -> Option<Known<'_>> {
    let (name, city) = (o.name.trim(), o.city.trim());
    let phone_key = phone::key(&o.phone);
    let username = (phone_key.is_none() && o.platform == "shopee" && !name.is_empty() && !name.contains('*')).then(|| name.to_string());
    let tiktok = (phone_key.is_none() && o.platform == "tiktok" && !o.buyer.is_empty()).then(|| o.buyer.clone());
    let key = phone_key.clone().or_else(|| username.as_ref().map(|u| format!("shopee:{u}"))).or_else(|| tiktok.as_ref().map(|t| format!("tiktok:{t}")))?;
    // "P***i A***hra" masih membantu mengenali pembeli TikTok, "*****" tidak.
    let hidden = name.contains('*') && !(tiktok.is_some() && name.chars().any(char::is_alphabetic));
    Some(Known {
        o, key, phone_key, username, tiktok, items,
        name: if name.is_empty() || hidden { "Customer".into() } else { name.chars().take(120).collect() },
        city: if city.contains('*') || city.chars().any(|c| c.is_ascii_digit()) { String::new() } else { city.into() },
    })
}

pub async fn store(tx: &mut PgConnection, rows: &[ErpOrder], items: Vec<ErpItem>) -> anyhow::Result<()> {
    let mut by_order: HashMap<i64, Vec<Item>> = HashMap::new();
    for i in items {
        by_order.entry(i.order_id).or_default().push(Item { sku: i.sku, name: i.name, qty: i.qty.max(1) });
    }
    let mut list: Vec<Known> = rows.iter().filter_map(|r| known(r, by_order.remove(&r.id).unwrap_or_default())).collect();
    if list.is_empty() {
        return Ok(());
    }
    // Data kontak diambil dari pesanan terbaru tiap orang.
    list.sort_by(|a, b| (&a.key, a.o.ordered_at).cmp(&(&b.key, b.o.ordered_at)));
    let mut buyers: Vec<&Known> = vec![];
    for o in &list {
        match buyers.last_mut() {
            Some(b) if b.key == o.key => *b = o,
            _ => buyers.push(o),
        }
    }
    let ch = |k: &Known| source(&k.o.platform, k.o.slot, &k.o.crm_type).to_string();
    let col = |f: &dyn Fn(&Known) -> String| buyers.iter().map(|b| f(b)).collect::<Vec<_>>();
    let (keys, names, cities) = (col(&|b| b.key.clone()), col(&|b| b.name.clone()), col(&|b| b.city.clone()));
    // Nomor yang disensor toko tidak disimpan.
    let phones = col(&|b| if b.phone_key.is_some() { b.o.phone.trim().into() } else { String::new() });
    sqlx::query("insert into customers (phone_key, username, tiktok_id, name, phone, channel, city) select k, u, t, case when t is not null and n = 'Customer' then 'Pembeli TikTok ' || right(t, 6) else n end, p, ch, c
            from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[]) b (k, u, t, n, p, ch, c) on conflict (buyer_key) do nothing")
        .bind(buyers.iter().map(|b| b.phone_key.clone()).collect::<Vec<_>>()).bind(buyers.iter().map(|b| b.username.clone()).collect::<Vec<_>>()).bind(buyers.iter().map(|b| b.tiktok.clone()).collect::<Vec<_>>())
        .bind(&names).bind(&phones).bind(col(&ch)).bind(&cities).execute(&mut *tx).await?;
    sqlx::query("update customers c set phone = t.p, name = case when c.name_edited or c.tiktok_name is not null or t.n = 'Customer' then c.name else t.n end, city = coalesce(nullif(t.c, ''), c.city)
        from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::timestamptz[]) t(k, n, p, c, at) where c.buyer_key = t.k and (c.last_order_at is null or t.at >= c.last_order_at)
        and (c.phone, c.name, c.city) is distinct from (t.p, case when c.name_edited or c.tiktok_name is not null or t.n = 'Customer' then c.name else t.n end, coalesce(nullif(t.c, ''), c.city))")
        .bind(&keys).bind(&names).bind(&phones).bind(&cities).bind(buyers.iter().map(|b| b.o.ordered_at).collect::<Vec<_>>()).execute(&mut *tx).await?;

    let tiktok: Vec<String> = buyers.iter().filter_map(|b| b.tiktok.clone()).collect();
    if !tiktok.is_empty() {
        name_tiktok(&mut *tx, &tiktok).await?;
    }

    let row = |f: &dyn Fn(&Known) -> String| list.iter().map(f).collect::<Vec<_>>();
    // Yang tidak berubah tidak ditulis ulang, supaya ringkasan belanja pelanggan tidak dihitung ulang percuma.
    let changed: Vec<(i64, i64)> = sqlx::query_as("insert into orders as o (channel, order_no, customer_id, total, summary, ordered_at, status, cancelled, courier, tracking, shipped_at, erp_id, auto)
        select t.ch, t.no, c.id, t.total, t.s, t.at, t.st, t.st in ('unpaid', 'cancelled', 'refund'), t.co, t.tr, t.sh, t.erp, c.tiktok_id is null
        from unnest($1::text[], $2::text[], $3::text[], $4::bigint[], $5::text[], $6::timestamptz[], $7::text[], $8::text[], $9::text[], $10::timestamptz[], $11::bigint[]) t(ch, no, k, total, s, at, st, co, tr, sh, erp) join customers c on c.buyer_key = t.k
        on conflict (channel, order_no) do update set customer_id = excluded.customer_id, total = excluded.total, summary = excluded.summary, ordered_at = excluded.ordered_at, dated = true, status = excluded.status, cancelled = excluded.cancelled,
            courier = excluded.courier, tracking = excluded.tracking, shipped_at = excluded.shipped_at, erp_id = excluded.erp_id, auto = excluded.auto
        where (o.customer_id, o.total, o.summary, o.ordered_at, o.status, o.courier, o.tracking, o.shipped_at, o.erp_id, o.auto)
            is distinct from (excluded.customer_id, excluded.total, excluded.summary, excluded.ordered_at, excluded.status, excluded.courier, excluded.tracking, excluded.shipped_at, excluded.erp_id, excluded.auto)
        returning o.id, o.erp_id")
        .bind(row(&ch)).bind(row(&|k| k.o.order_no.clone())).bind(row(&|k| k.key.clone())).bind(list.iter().map(|k| k.o.total.max(0)).collect::<Vec<_>>()).bind(row(&|k| summary(&k.items)))
        .bind(list.iter().map(|k| k.o.ordered_at).collect::<Vec<_>>()).bind(row(&|k| status(k.o).into())).bind(row(&|k| k.o.courier.trim().into())).bind(row(&|k| k.o.tracking.trim().into()))
        .bind(list.iter().map(|k| k.o.shipped_at).collect::<Vec<_>>()).bind(list.iter().map(|k| k.o.id).collect::<Vec<_>>()).fetch_all(&mut *tx).await?;
    if changed.is_empty() {
        return Ok(());
    }
    let ids: HashMap<i64, i64> = changed.iter().map(|c| (c.1, c.0)).collect();
    sqlx::query("delete from order_items where order_id = any($1)").bind(changed.iter().map(|c| c.0).collect::<Vec<_>>()).execute(&mut *tx).await?;
    let (mut io, mut sku, mut name, mut qty) = (vec![], vec![], vec![], vec![]);
    for k in &list {
        let Some(id) = ids.get(&k.o.id) else { continue };
        for i in &k.items {
            io.push(*id);
            sku.push(i.sku.clone());
            name.push(i.name.clone());
            qty.push(i.qty);
        }
    }
    sqlx::query("insert into order_items (order_id, sku, name, qty) select * from unnest($1::bigint[], $2::text[], $3::text[], $4::int[])").bind(io).bind(sku).bind(name).bind(qty).execute(&mut *tx).await?;
    Ok(())
}

/// Username dari chat menjadi nama pembeli TikTok, seperti username pembeli Shopee.
pub async fn name_tiktok(conn: &mut PgConnection, ids: &[String]) -> sqlx::Result<()> {
    sqlx::query("update customers c set tiktok_name = h.name, name = case when c.name_edited then c.name else h.name end
        from (select distinct on (user_id) user_id, name from shop_chats where user_id = any($1) and name <> '' order by user_id, last_at desc, id desc) h
        where c.tiktok_id = h.user_id and c.tiktok_name is distinct from h.name").bind(ids).execute(conn).await.map(|_| ())
}

/// Pesanan WhatsApp yang dihapus di ERP ikut dihapus. Daftar kosong dianggap gangguan, bukan semua pesanan hilang.
pub async fn prune(db: &PgPool, erp: &PgPool) -> anyhow::Result<u64> {
    let ids: Vec<i64> = sqlx::query_scalar("select id::bigint from orders where platform = 'whatsapp' and not is_demo").fetch_all(erp).await?;
    if ids.is_empty() {
        return Ok(0);
    }
    Ok(sqlx::query("delete from orders where erp_id is not null and channel in ('retail', 'seller') and erp_id <> all($1)").bind(ids).execute(db).await?.rows_affected())
}

/// Pesanan satu sumber di ERP, dan berapa yang pembelinya bisa dikenali.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ErpCoverage {
    pub channel: String,
    pub orders: i64,
    pub known: i64,
}
pub async fn coverage(db: &PgPool, erp: &PgPool) -> anyhow::Result<()> {
    let rows: Vec<(String, i32, String, i64, i64)> = sqlx::query_as(AssertSqlSafe(format!("select o.platform, coalesce(s.app_slot, 1)::int, o.crm_type, count(*), count(*) filter (where {KNOWN})
        from orders o left join shops s on s.id = o.shop_id where not o.is_demo group by 1, 2, 3"))).fetch_all(erp).await?;
    let mut list: Vec<ErpCoverage> = vec![];
    for (platform, slot, crm_type, orders, known) in rows {
        let ch = source(&platform, slot, &crm_type);
        match list.iter_mut().find(|c| c.channel == ch) {
            Some(c) => (c.orders, c.known) = (c.orders + orders, c.known + known),
            None => list.push(ErpCoverage { channel: ch.into(), orders, known }),
        }
    }
    list.sort_by_key(|c| channel::position(&c.channel));
    keep(&mut *db.acquire().await?, "erp_coverage", serde_json::to_value(list)?).await?;
    Ok(())
}

/// Tiap menit: salin yang berubah, lalu biarkan sistem memilih pesannya.
pub async fn worker(st: AppState) {
    let mut pruned = None::<Instant>;
    loop {
        if let Some(erp) = &st.erp {
            let result = async {
                let n = pull(&st.db, erp).await?;
                if pruned.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) {
                    prune(&st.db, erp).await?;
                    coverage(&st.db, erp).await?;
                    pruned = Some(Instant::now());
                }
                anyhow::Ok(n)
            }.await;
            let error = result.as_ref().err().map(|e| {
                tracing::warn!("ERP: {e:#}");
                "Database ERP tidak bisa dibaca. Dicoba lagi tiap menit."
            });
            let note = async { keep(&mut *st.db.acquire().await?, "erp_sync", json!({"at": Utc::now(), "error": error})).await }.await;
            if let Err(e) = note {
                tracing::error!("ERP: {e}");
            }
        }
        if let Err(e) = rules::plan(&st).await {
            tracing::error!("memilih pesan otomatis: {e:#}");
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

#[derive(Debug, Deserialize)]
struct Note {
    at: DateTime<Utc>,
    error: Option<String>,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ErpState {
    /// Akses ERP sudah dipasang di server.
    pub connected: bool,
    pub at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub orders: i64,
    pub customers: i64,
    /// Dihitung ulang tiap jam. Kosong = belum pernah.
    pub coverage: Vec<ErpCoverage>,
}
async fn state(_: User, State(st): State<AppState>) -> ApiResult<Json<ErpState>> {
    let (note, coverage) = tokio::try_join!(saved::<Note>(&st.db, "erp_sync"), saved::<Vec<ErpCoverage>>(&st.db, "erp_coverage"))?;
    type Counts = (Vec<(String, i64)>, i64);
    let counts = cache::json::<Counts, sqlx::Error>(&st, "erp".into(), async {
        let orders = sqlx::query_as("select channel, count(*) from orders where erp_id is not null group by channel").fetch_all(&st.db);
        let customers = sqlx::query_scalar("select count(*) from customers c where exists (select 1 from orders o where o.customer_id = c.id and o.erp_id is not null)").fetch_one(&st.db);
        tokio::try_join!(orders, customers)
    }).await?;
    let (by, customers): Counts = serde_json::from_slice(&counts).expect("JSON");
    let mut coverage = coverage.unwrap_or_default();
    // Pembeli TikTok dikenali di sini, bukan dari isi ERP.
    for c in coverage.iter_mut().filter(|c| c.channel.starts_with("tiktok")) {
        c.known = by.iter().find(|b| b.0 == c.channel).map_or(0, |b| b.1.min(c.orders));
    }
    Ok(Json(ErpState { connected: st.erp.is_some(), at: note.as_ref().map(|n| n.at), error: note.and_then(|n| n.error), orders: by.iter().map(|b| b.1).sum(), customers, coverage }))
}
pub fn router() -> Router<AppState> {
    Router::new().route("/erp", get(state))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn order(platform: &str, name: &str, phone: &str, status: &str) -> ErpOrder {
        let t = DateTime::UNIX_EPOCH;
        ErpOrder { id: 1, order_no: "A".into(), platform: platform.into(), slot: 1, crm_type: "retail".into(), name: name.into(), phone: phone.into(), city: "Kab. Bogor".into(), courier: String::new(), tracking: String::new(), status: status.into(), refunded: false, total: 1, ordered_at: t, shipped_at: None, updated_at: t, buyer: String::new() }
    }
    #[test]
    fn pembeli_dikenali_dari_nomor_atau_username() {
        let key = |o: &ErpOrder| known(o, vec![]).map(|k| k.key);
        assert_eq!(key(&order("shopee", "sari_ayu", "******21", "COMPLETED")).as_deref(), Some("shopee:sari_ayu"));
        assert_eq!(key(&order("whatsapp", "Sari", "0812-3456-7890", "UNPAID")).as_deref(), Some("81234567890"));
        assert_eq!(key(&order("shopee", "s***u", "******21", "COMPLETED")), None);
        assert_eq!(key(&order("tiktok", "Sari", "(+62)812*****90", "COMPLETED")), None, "nama TikTok bukan pengenal");
        let tiktok = |name: &str| known(&ErpOrder { buyer: "7494000000000123456".into(), ..order("tiktok", name, "(+62)812*****90", "COMPLETED") }, vec![]).map(|k| (k.key, k.name));
        assert_eq!(tiktok("P***i A***"), Some(("tiktok:7494000000000123456".into(), "P***i A***".into())));
        assert_eq!(tiktok("*****").unwrap().1, "Customer");
    }
    #[test]
    fn status_marketplace() {
        let s = |v: &str| status(&order("shopee", "a", "", v));
        assert_eq!(["UNPAID", "READY_TO_SHIP", "PROCESSED", "TO_CONFIRM_RECEIVE", "COMPLETED", "IN_CANCEL", "TO_RETURN", "APA_INI"].map(s), ["unpaid", "paid", "packed", "shipped", "completed", "cancelled", "refund", "paid"]);
        assert_eq!(status(&ErpOrder { refunded: true, ..order("shopee", "a", "", "COMPLETED") }), "refund");
    }
}
