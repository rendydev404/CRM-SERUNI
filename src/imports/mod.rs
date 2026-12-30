//! Impor pelanggan dari berkas toko online: unggah -> cocokkan kolom + pratinjau (belum menulis apa pun) -> terapkan -> bisa dibatalkan.
pub mod parse;
pub mod table;

use crate::{auth::{Admin, User}, channel, error::{ApiResult, AppError}, phone, rules, state::AppState};
use axum::{Json, Router, extract::{DefaultBodyLimit, Multipart, Path, State}, http::StatusCode, routing::{get, post}};
use chrono::{DateTime, Utc};
use parse::{Mapping, Parsed, ParsedOrder, Skipped};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as Jsonb;
use std::collections::{HashMap, HashSet};
use ts_rs::TS;
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ImportRow {
    pub id: i64,
    pub channel: String,
    pub file_name: String,
    /// "applied" | "reverted"
    pub status: String,
    pub orders_new: i32,
    pub orders_updated: i32,
    pub customers_new: i32,
    pub messages: i32,
    pub skipped: i32,
    pub user_name: Option<String>,
    pub created_at: DateTime<Utc>,
}

async fn list(_: User, State(st): State<AppState>) -> ApiResult<Json<Vec<ImportRow>>> {
    Ok(Json(sqlx::query_as("select i.id, i.channel, i.file_name, i.status, i.orders_new, i.orders_updated, i.customers_new, i.messages, i.skipped, u.name as user_name, i.created_at
        from imports i left join users u on u.id = i.user_id order by i.id desc limit 50").fetch_all(&st.db).await?))
}

async fn upload(User(me): User, State(st): State<AppState>, mut form: Multipart) -> ApiResult<Json<Uuid>> {
    let bad = |_| AppError::bad("Berkas gagal diunggah. Ukuran paling besar 20 MB.");
    while let Some(field) = form.next_field().await.map_err(bad)? {
        if field.name() != Some("file") {
            continue;
        }
        let name: String = field.file_name().unwrap_or("berkas").chars().take(180).collect();
        let bytes = field.bytes().await.map_err(bad)?;
        let file = name.clone();
        // Membaca berkas besar memakan memori: paling banyak dua sekaligus.
        let _turn = st.heavy.acquire().await.map_err(anyhow::Error::from)?;
        let t = tokio::task::spawn_blocking(move || table::read(&file, &bytes, parse::score)).await.map_err(anyhow::Error::from)?.map_err(AppError::Bad)?;
        let token = Uuid::new_v4();
        sqlx::query("insert into import_uploads (token, user_id, file_name, header, rows) values ($1, $2, $3, $4, $5)").bind(token).bind(me.id).bind(name).bind(Jsonb(t.header)).bind(Jsonb(t.rows)).execute(&st.db).await?;
        return Ok(Json(token));
    }
    Err(AppError::bad("Pilih berkas dulu."))
}

#[derive(sqlx::FromRow)]
struct Upload {
    file_name: String,
    #[sqlx(json)]
    header: Vec<String>,
    #[sqlx(json)]
    rows: Vec<Vec<String>>,
}
/// Berkas mentah berisi data pribadi: yang tidak jadi diimpor dihapus setelah 24 jam (dipanggil berkala dari main).
pub async fn cleanup(db: &sqlx::PgPool) -> sqlx::Result<()> {
    sqlx::query("delete from import_uploads where created_at < now() - interval '1 day'").execute(db).await.map(|_| ())
}

/// Unggahan hanya bisa dibuka oleh yang mengunggah.
async fn load(st: &AppState, token: Uuid, user: i64) -> ApiResult<Upload> {
    sqlx::query_as("select file_name, header, rows from import_uploads where token = $1 and user_id = $2 and created_at > now() - interval '1 day'").bind(token).bind(user).fetch_optional(&st.db).await?
        .ok_or_else(|| AppError::bad("Unggahan ini sudah tidak ada. Unggah ulang berkasnya."))
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct UploadInfo {
    pub file_name: String,
    pub header: Vec<String>,
    /// 3 baris pertama, supaya mudah mencocokkan kolom.
    pub sample: Vec<Vec<String>>,
    pub rows: usize,
    pub mapping: Mapping,
    pub channel: String,
}
async fn info(User(me): User, State(st): State<AppState>, Path(token): Path<Uuid>) -> ApiResult<Json<UploadInfo>> {
    let u = load(&st, token, me.id).await?;
    Ok(Json(UploadInfo { mapping: parse::guess(&u.header), channel: parse::guess_channel(&u.header, &u.file_name).into(), sample: u.rows.iter().take(3).cloned().collect(), rows: u.rows.len(), file_name: u.file_name, header: u.header }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct PreviewInput {
    pub channel: String,
    pub mapping: Mapping,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct PreviewRow {
    pub name: String,
    pub phone: String,
    pub summary: String,
    pub total: i64,
    pub ordered_at: Option<DateTime<Utc>>,
    pub known: bool,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct Preview {
    pub orders_new: usize,
    pub orders_updated: usize,
    /// Pesanan batal: hanya memperbarui pesanan yang sudah tersimpan, tidak membuat pelanggan.
    pub cancelled: usize,
    pub customers_new: usize,
    pub customers_known: usize,
    /// Pelanggan di berkas ini yang bisa dikirimi WhatsApp dan tidak minta berhenti.
    pub messages: i64,
    /// Pesanan tanpa tanggal: akan dicatat pada hari impor.
    pub undated: usize,
    pub skipped: Skipped,
    pub rows: Vec<PreviewRow>,
}

fn check(input_channel: &str, m: &Mapping, width: usize) -> ApiResult<()> {
    if channel::label(input_channel).is_none() {
        return Err(AppError::field("channel", "Pilih sumber belanjanya."));
    }
    if m.phone.is_none() {
        return Err(AppError::field("phone", "Pilih kolom yang berisi nomor HP."));
    }
    let all = [m.phone, m.name, m.order_no, m.ordered_at, m.status, m.product, m.sku, m.qty, m.total, m.city, m.address];
    if all.iter().flatten().any(|c| *c >= width) { Err(AppError::bad("Kolom tidak dikenal.")) } else { Ok(()) }
}

async fn parsed(header: &[String], rows: Vec<Vec<String>>, m: Mapping) -> ApiResult<Parsed> {
    let per_item = parse::per_item(header, &m);
    tokio::task::spawn_blocking(move || parse::parse(&rows, &m, per_item)).await.map_err(anyhow::Error::from)?.map_err(AppError::Bad)
}

async fn preview(User(me): User, State(st): State<AppState>, Path(token): Path<Uuid>, Json(input): Json<PreviewInput>) -> ApiResult<Json<Preview>> {
    let u = load(&st, token, me.id).await?;
    check(&input.channel, &input.mapping, u.header.len())?;
    let Parsed { orders, cancelled, skipped } = parsed(&u.header, u.rows, input.mapping).await?;
    let nos: Vec<&str> = orders.iter().filter_map(|o| o.order_no.as_deref()).chain(cancelled.iter().map(String::as_str)).collect();
    let existing: HashSet<String> = sqlx::query_scalar::<_, String>("select order_no from orders where channel = $1 and order_no = any($2)").bind(&input.channel).bind(nos).fetch_all(&st.db).await?.into_iter().collect();
    let keys: Vec<&str> = orders.iter().map(|o| o.phone_key.as_str()).collect::<HashSet<_>>().into_iter().collect();
    // true = minta tidak dihubungi.
    let known: HashMap<String, bool> = sqlx::query_as::<_, (String, bool)>("select c.phone_key, c.opted_out from customers c where c.phone_key = any($1)")
        .bind(&keys).fetch_all(&st.db).await?.into_iter().collect();
    let has = |n: &String| existing.contains(n);
    let real = orders.iter().filter(|o| o.order_no.is_some());
    Ok(Json(Preview {
        orders_new: real.clone().filter(|o| !o.order_no.as_ref().is_some_and(has)).count(),
        orders_updated: real.clone().filter(|o| o.order_no.as_ref().is_some_and(has)).count() + cancelled.iter().filter(|n| has(n)).count(),
        undated: real.filter(|o| o.ordered_at.is_none()).count(),
        cancelled: cancelled.len(),
        customers_new: keys.len() - known.len(),
        customers_known: known.len(),
        messages: keys.iter().filter(|k| phone::whatsapp(k).is_some() && !known.get(**k).copied().unwrap_or(false)).count() as i64,
        rows: orders.iter().take(20).map(|o| PreviewRow { name: o.name.clone(), phone: o.phone.clone(), summary: o.summary(), total: o.total, ordered_at: o.ordered_at, known: known.contains_key(&o.phone_key) }).collect(),
        skipped,
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ApplyInput {
    pub channel: String,
    pub mapping: Mapping,
    /// Pelanggan di berkas ini boleh dikirimi pesan otomatis.
    pub send: bool,
    /// Wajib true bila `send`: pelanggannya sudah setuju dihubungi lewat WhatsApp.
    pub consent: bool,
}

async fn apply(User(me): User, State(st): State<AppState>, Path(token): Path<Uuid>, Json(input): Json<ApplyInput>) -> ApiResult<Json<ImportRow>> {
    let u = load(&st, token, me.id).await?;
    check(&input.channel, &input.mapping, u.header.len())?;
    if input.send && !input.consent {
        return Err(AppError::field("consent", "Centang persetujuan customer dulu sebelum mengirim pesan."));
    }
    let Parsed { orders, cancelled: gone, skipped } = parsed(&u.header, u.rows, input.mapping).await?;
    let ch = &input.channel;
    let mut tx = st.db.begin().await?;
    // Token dihapus di transaksi yang sama: tombol yang ditekan dua kali tidak mengimpor dua kali.
    if sqlx::query("delete from import_uploads where token = $1").bind(token).execute(&mut *tx).await?.rows_affected() == 0 {
        return Err(AppError::conflict("Berkas ini baru saja diimpor."));
    }
    let id: i64 = sqlx::query_scalar("insert into imports (channel, file_name, user_id, skipped) values ($1, $2, $3, $4) returning id").bind(ch).bind(&u.file_name).bind(me.id).bind(skipped.total() as i32).fetch_one(&mut *tx).await?;

    // Satu baris per pelanggan: data kontak dari pesanan terbarunya di berkas ini.
    let mut buyers: HashMap<&str, &ParsedOrder> = HashMap::new();
    for o in &orders {
        buyers.entry(&o.phone_key).and_modify(|b| if o.ordered_at > b.ordered_at { *b = o }).or_insert(o);
    }
    let mut b: Vec<&ParsedOrder> = buyers.into_values().collect();
    // Urutan tetap supaya dua impor bersamaan tidak saling mengunci.
    b.sort_by(|x, y| x.phone_key.cmp(&y.phone_key));
    let col = |f: fn(&ParsedOrder) -> &str| b.iter().map(|o| f(o).to_string()).collect::<Vec<_>>();
    let keys = col(|o| &o.phone_key);
    let customers_new = sqlx::query("insert into customers (phone_key, name, phone, channel, city, address) select k, n, p, $6, c, a from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[]) t(k, n, p, c, a) on conflict (phone_key) do nothing")
        .bind(&keys).bind(col(|o| &o.name)).bind(col(|o| &o.phone)).bind(col(|o| &o.city)).bind(col(|o| &o.address)).bind(ch).execute(&mut *tx).await?.rows_affected() as i32;
    // Pelanggan lama: hanya data dari pesanan yang lebih baru yang menggantikan, dan nama yang diperbaiki CS tidak disentuh.
    sqlx::query("update customers c set phone = t.p, name = case when c.name_edited or t.n = 'Customer' then c.name else t.n end, city = coalesce(nullif(t.c, ''), c.city), address = coalesce(nullif(t.a, ''), c.address)
        from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::timestamptz[]) t(k, n, p, c, a, at) where c.phone_key = t.k and t.at >= c.last_order_at")
        .bind(&keys).bind(col(|o| &o.name)).bind(col(|o| &o.phone)).bind(col(|o| &o.city)).bind(col(|o| &o.address)).bind(b.iter().map(|o| o.ordered_at).collect::<Vec<_>>()).execute(&mut *tx).await?;
    let ids: Vec<(String, i64)> = sqlx::query_as("select phone_key, id from customers where phone_key = any($1)").bind(&keys).fetch_all(&mut *tx).await?;
    let by_key: HashMap<&str, i64> = ids.iter().map(|r| (r.0.as_str(), r.1)).collect();
    let customer_ids: Vec<i64> = ids.iter().map(|r| r.1).collect();

    let real: Vec<&ParsedOrder> = orders.iter().filter(|o| o.order_no.is_some()).collect();
    let saved: Vec<(String, i64, bool)> = sqlx::query_as(
        "insert into orders (channel, order_no, customer_id, total, summary, ordered_at, dated, auto)
         select $1, no, c, t, s, coalesce(at, now()), at is not null, $7 from unnest($2::text[], $3::bigint[], $4::bigint[], $5::text[], $6::timestamptz[]) x(no, c, t, s, at)
         on conflict (channel, order_no) do update set customer_id = excluded.customer_id, total = excluded.total, summary = excluded.summary, cancelled = false, auto = orders.auto or excluded.auto,
            ordered_at = case when excluded.dated then excluded.ordered_at else orders.ordered_at end, dated = orders.dated or excluded.dated
         returning order_no, id, xmax = 0")
        .bind(ch).bind(real.iter().filter_map(|o| o.order_no.clone()).collect::<Vec<_>>()).bind(real.iter().map(|o| by_key[o.phone_key.as_str()]).collect::<Vec<_>>())
        .bind(real.iter().map(|o| o.total).collect::<Vec<_>>()).bind(real.iter().map(|o| o.summary()).collect::<Vec<_>>()).bind(real.iter().map(|o| o.ordered_at).collect::<Vec<_>>()).bind(input.send).fetch_all(&mut *tx).await?;
    let orders_new = saved.iter().filter(|r| r.2).count() as i32;
    let order_id: HashMap<&str, i64> = saved.iter().map(|r| (r.0.as_str(), r.1)).collect();

    let old: Vec<i64> = saved.iter().filter(|r| !r.2).map(|r| r.1).collect();
    sqlx::query("delete from order_items where order_id = any($1)").bind(old).execute(&mut *tx).await?;
    let (mut io, mut sku, mut name, mut qty) = (vec![], vec![], vec![], vec![]);
    for o in &real {
        for i in &o.items {
            io.push(order_id[o.order_no.as_deref().unwrap_or_default()]);
            sku.push(i.sku.clone());
            name.push(i.name.clone());
            qty.push(i.qty);
        }
    }
    sqlx::query("insert into order_items (order_id, sku, name, qty) select * from unnest($1::bigint[], $2::text[], $3::text[], $4::int[])").bind(io).bind(sku).bind(name).bind(qty).execute(&mut *tx).await?;

    sqlx::query("insert into import_orders (import_id, order_id) select $1, unnest($2::bigint[])").bind(id).bind(saved.iter().map(|r| r.1).collect::<Vec<_>>()).execute(&mut *tx).await?;
    sqlx::query("insert into import_customers (import_id, customer_id, send) select $1, unnest($2::bigint[]), $3").bind(id).bind(&customer_ids).bind(input.send).execute(&mut *tx).await?;

    // Pesanan batal hanya menandai pesanan yang sudah ada.
    let off: Vec<i64> = sqlx::query_scalar("update orders set cancelled = true where channel = $1 and order_no = any($2) and not cancelled returning customer_id").bind(ch).bind(&gone).fetch_all(&mut *tx).await?;
    sqlx::query("update imports set orders_new = $2, orders_updated = $3, customers_new = $4 where id = $1").bind(id).bind(orders_new).bind(saved.len() as i32 - orders_new + off.len() as i32).bind(customers_new).execute(&mut *tx).await?;
    tx.commit().await?;
    // Sistem langsung memilih siapa yang dikirimi dan pesan apa.
    let planned = rules::plan(&st).await?;
    let messages = customer_ids.iter().filter(|c| planned.contains(c)).count() as i32;
    let row = sqlx::query_as("update imports i set messages = $2 where id = $1
        returning i.id, i.channel, i.file_name, i.status, i.orders_new, i.orders_updated, i.customers_new, i.messages, i.skipped, null::text as user_name, i.created_at")
        .bind(id).bind(messages).fetch_one(&st.db).await?;
    Ok(Json(row))
}

/// Batalkan impor: yang dihapus hanya pesanan, pelanggan, dan pesan menunggu yang tidak dibawa impor lain yang masih berlaku.
/// Pelanggan yang sudah punya riwayat pesan, catatan, atau minta tidak dihubungi tetap disimpan.
async fn revert(_: Admin, State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let mut tx = st.db.begin().await?;
    if sqlx::query("update imports set status = 'reverted', reverted_at = now() where id = $1 and status = 'applied'").bind(id).execute(&mut *tx).await?.rows_affected() == 0 {
        return Err(AppError::conflict("Impor ini sudah dibatalkan."));
    }
    let orders: Vec<i64> = sqlx::query_scalar("delete from import_orders where import_id = $1 returning order_id").bind(id).fetch_all(&mut *tx).await?;
    let customers: Vec<i64> = sqlx::query_scalar("delete from import_customers where import_id = $1 returning customer_id").bind(id).fetch_all(&mut *tx).await?;
    sqlx::query("delete from orders o where o.id = any($1) and o.erp_id is null and not exists (select 1 from import_orders i where i.order_id = o.id)").bind(&orders).execute(&mut *tx).await?;
    sqlx::query("delete from wa_messages where customer_id = any($1) and status = 'scheduled' and order_id is null").bind(&customers).execute(&mut *tx).await?;
    sqlx::query("delete from customers c where c.id = any($1) and c.note = '' and not c.opted_out and not exists (select 1 from import_customers i where i.customer_id = c.id)
        and not exists (select 1 from orders o where o.customer_id = c.id) and not exists (select 1 from wa_messages w where w.customer_id = c.id)").bind(&customers).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/imports", get(list).post(upload).layer(DefaultBodyLimit::max(20 << 20)))
        .route("/imports/{id}/revert", post(revert))
        .route("/uploads/{token}", get(info))
        .route("/uploads/{token}/preview", post(preview))
        .route("/uploads/{token}/apply", post(apply))
}
