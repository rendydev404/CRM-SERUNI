//! Mengirim pesan WhatsApp otomatis lewat nomor resmi Meta di SendWia (template). Siapa dikirimi apa dipilih src/rules.rs.
//! Balasan pembeli dan percakapan selanjutnya ditangani ChatGerCep, bukan aplikasi ini.
use crate::{auth::{Admin, User}, channel, customers::like, error::{ApiResult, AppError, Fields}, phone, rules::{self, WaRule}, sendwia::{self, Sent}, state::AppState, templates::render};
use axum::{Json, Router, body::Bytes, extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, routing::{get, post, put}};
use chrono::{DateTime, Utc};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Postgres, QueryBuilder, types::Json as Jsonb};
use std::time::Duration;
use ts_rs::TS;

/// Jeda antar pesan. Meta membatasi jumlah penerima per hari, bukan kecepatan; jeda ini menjaga kualitas nomor.
const GAP_SECONDS: i32 = 15;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct WaSettings {
    /// Sakelar utama. Mati = pesan hanya mengantre.
    pub enabled: bool,
    pub daily_limit: i64,
    /// Jam kirim WIB: start_hour <= jam < end_hour.
    pub start_hour: u32,
    pub end_hour: u32,
    /// Alasan pengiriman berhenti sendiri (token habis, template ditolak). Kosong bila normal.
    pub paused_reason: String,
}
impl Default for WaSettings {
    fn default() -> Self {
        Self { enabled: false, daily_limit: 200, start_hour: 8, end_hour: 20, paused_reason: String::new() }
    }
}

pub async fn settings(db: &PgPool) -> sqlx::Result<WaSettings> {
    Ok(sqlx::query_scalar::<_, Jsonb<WaSettings>>("select value from settings where key = 'wa'").fetch_optional(db).await?.map(|j| j.0).unwrap_or_default())
}
/// Hanya isian yang dikirim yang berubah. Sakelar dan pengaturan disimpan terpisah, jadi dialog pengaturan yang sudah lama terbuka
/// tidak bisa menyalakan lagi pengiriman yang baru dimatikan.
pub async fn merge(db: &PgPool, patch: Value) -> sqlx::Result<()> {
    sqlx::query("insert into settings (key, value) values ('wa', $1) on conflict (key) do update set value = settings.value || excluded.value, updated_at = now()").bind(Jsonb(patch)).execute(db).await.map(|_| ())
}
async fn stop(db: &PgPool, reason: &str) -> sqlx::Result<()> {
    tracing::warn!("pengiriman WhatsApp dihentikan: {reason}");
    merge(db, json!({"enabled": false, "paused_reason": reason})).await
}

#[derive(sqlx::FromRow)]
struct Buyer {
    name: String,
    phone: String,
    channel: String,
    city: String,
    order_no: Option<String>,
    items: Vec<String>,
    total: Option<i64>,
    courier: Option<String>,
    tracking: Option<String>,
}
pub fn rupiah(n: i64) -> String {
    let d = n.to_string();
    let mut out = String::from("Rp ");
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}
/// ERP mencatat "JNT REG", "JNT COD", dan sejenisnya.
fn courier_name(v: &str) -> String {
    if v.to_uppercase().starts_with("JNT") { "J&T Express".into() } else { v.to_string() }
}
/// Judul toko online diringkas jadi nama barangnya: "[NEW] Seruni – Calming Moisturizer Gel – Membantu … – [ 1 Pcs ]" menjadi "Calming Moisturizer Gel".
/// None bila isinya hanya kode gudang ("MCT.TB"), yang tidak dikenal pembeli.
fn short_name(title: &str) -> Option<String> {
    let mut t = title.split_whitespace().collect::<Vec<_>>().join(" ").replace(['–', '—', '|'], "-");
    while let Some((_, rest)) = t.strip_prefix('[').and_then(|r| r.split_once(']')) {
        t = rest.trim().to_string();
    }
    // Mereknya sudah disebut di kalimat template, dan di judul toko sering berdiri sendiri: "Seruni - Nama barang - Khasiat".
    let parts: Vec<&str> = t.split(" - ").map(|p| p.split(" [").next().unwrap_or(p).trim()).filter(|p| !["", "Seruni", "Bidan Seruni"].contains(p)).collect();
    let name = parts.iter().find(|p| p.starts_with("Seruni ")).or(parts.first())?;
    let name = name.strip_prefix("Seruni x ").unwrap_or(name).replace("Bidan Seruni", "Seruni");
    let name = name.split(' ').filter(|w| *w != "Seruni").collect::<Vec<_>>().join(" ");
    if name.is_empty() || !name.contains(' ') && name.contains('.') && !name.chars().any(char::is_lowercase) {
        return None;
    }
    let mut out = String::new();
    for w in name.split(' ') {
        if !out.is_empty() && out.chars().count() + w.chars().count() >= 60 {
            break;
        }
        // Di ERP tertulis "Sc serum".
        let mut c = if w == "Sc" { "SC" } else { w }.chars();
        out.extend((!out.is_empty()).then_some(' '));
        out.extend(c.next().into_iter().flat_map(char::to_uppercase));
        out.push_str(c.as_str());
    }
    Some(out)
}
/// "Face Wash", "Face Wash dan SC Serum", atau "Face Wash, SC Serum, dan 2 produk lainnya".
fn products(titles: &[String]) -> String {
    let (mut names, mut codes) = (Vec::<String>::new(), 0);
    for t in titles {
        match short_name(t) {
            Some(n) if names.iter().any(|x| x.eq_ignore_ascii_case(&n)) => {}
            Some(n) => names.push(n),
            None => codes += 1,
        }
    }
    if names.is_empty() {
        return "produk Seruni".into();
    }
    if names.len() + codes > 3 || codes > 0 {
        let shown = names.len().min(2);
        let rest = names.len() + codes - shown;
        names.truncate(shown);
        names.extend((rest > 0).then(|| format!("{rest} produk lainnya")));
    }
    match names.as_slice() {
        [one] => one.clone(),
        [a, b] => format!("{a} dan {b}"),
        [most @ .., last] => format!("{}, dan {last}", most.join(", ")),
        [] => String::new(),
    }
}
/// Sapaan untuk customer yang namanya tidak diketahui. Meta menolak isian kosong, jadi "Halo Kak {{1}}" tidak boleh menjadi "Halo Kak Kak".
fn nameless(body: &str, n: usize) -> &'static str {
    let before = body.split(&format!("{{{{{n}}}}}")).next().unwrap_or_default().trim_end().to_lowercase();
    if before.split(|c: char| !c.is_alphabetic()).rfind(|w| !w.is_empty()).is_some_and(|w| ["kak", "kakak"].contains(&w)) { "Sahabat Seruni" } else { "Kak" }
}
fn vars(params: &[String], body: &str, b: &Buyer) -> Vec<String> {
    let anon = b.name.is_empty() || b.name == "Customer";
    params.iter().enumerate().map(|(i, p)| {
        let v = match p.as_str() {
            "nama" => if anon { nameless(body, i + 1).into() } else { b.name.split_whitespace().next().unwrap_or("Kak").to_string() },
            "nama_lengkap" => if anon { nameless(body, i + 1).into() } else { b.name.clone() },
            "toko" => channel::public_name(&b.channel).to_string(),
            "produk" => products(&b.items),
            "no_pesanan" => b.order_no.clone().filter(|n| !n.starts_with("AUTO-")).unwrap_or_else(|| "-".into()),
            "total" => b.total.filter(|t| *t > 0).map(rupiah).unwrap_or_default(),
            "kota" => b.city.clone(),
            "kurir" => courier_name(b.courier.as_deref().unwrap_or_default()),
            "resi" => b.tracking.clone().unwrap_or_default(),
            "lacak" => format!("https://cekresi.com/?noresi={}", b.tracking.as_deref().unwrap_or_default()),
            _ => String::new(),
        };
        // Meta menolak isian kosong, baris baru, dan spasi berderet.
        let v: String = v.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
        if v.is_empty() { "-".into() } else { v }
    }).collect()
}

const OPTED_OUT: &str = "Customer minta tidak dihubungi.";
pub async fn skip_opted_out(conn: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("update wa_messages w set status = 'skipped', error = $1 from customers c where c.id = w.customer_id and c.opted_out and w.status = 'scheduled'").bind(OPTED_OUT).execute(conn).await.map(|_| ())
}

/// Percobaan ulang otomatis (tiap 10 menit) sebelum dianggap gagal.
const MAX_ATTEMPTS: i32 = 12;
/// Sekian kegagalan berturut-turut yang bukan salah nomor tujuan: ada yang salah di akun atau template, jadi berhenti.
const FAILED_IN_ROW: i64 = 5;

/// Satu putaran: kirim paling banyak satu pesan bila sekarang waktunya. true = ada yang diproses.
pub async fn tick(st: &AppState) -> anyhow::Result<bool> {
    let s = settings(&st.db).await?;
    let Some(sw) = st.cfg.wa.as_ref().filter(|w| w.live && s.enabled && w.account.get().is_some()) else { return Ok(false) };
    let ready = rules::ready(&st.db).await?;
    if ready.is_empty() {
        return Ok(false);
    }
    let kinds: Vec<&str> = ready.iter().map(|r| r.0).collect();
    let mut tx = st.db.begin().await?;
    // Satu pengirim saja walau aplikasi berjalan di dua server.
    let mine: bool = sqlx::query_scalar("select pg_try_advisory_xact_lock(77010)").fetch_one(&mut *tx).await?;
    let due: bool = mine && sqlx::query_scalar(
        "select extract(hour from now())::int >= $1 and extract(hour from now())::int < $2
            and (select count(*) from wa_messages where sent_at >= current_date) < $3
            and not exists (select 1 from wa_messages where sent_at > now() - make_interval(secs => $4))")
        .bind(s.start_hour as i32).bind(s.end_hour as i32).bind(s.daily_limit).bind(GAP_SECONDS as f64).fetch_one(&mut *tx).await?;
    if !due {
        return Ok(false);
    }
    skip_opted_out(&mut tx).await?;
    // Diperiksa lagi tepat sebelum dikirim: pesanannya bisa saja baru dibayar.
    rules::drop_stale(&mut tx, &kinds).await?;
    // Ditandai "sending" dan disimpan SEBELUM memanggil SendWia: bila server mati di tengah jalan, pesannya tidak terkirim dua kali.
    let next: Option<(i64, i64, Option<i64>, i32, i32, String)> = sqlx::query_as("update wa_messages set status = 'sending', attempts = attempts + 1, sent_at = now() where id = (
        select id from wa_messages where status = 'scheduled' and send_at <= now() and kind = any($1) order by array_position($1, kind), send_at, id limit 1 for update skip locked) returning id, customer_id, order_id, attempts, round, kind").bind(&kinds).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    let Some((id, customer, order, attempts, round, kind)) = next else { return Ok(false) };
    let template = ready.iter().find(|r| r.0 == kind).map(|r| &r.1).ok_or_else(|| anyhow::anyhow!("jenis pesan {kind} tidak dikenal"))?;

    let buyer: Buyer = sqlx::query_as("select c.name, c.phone, coalesce(o.channel, c.channel) as channel, c.city, o.order_no, array(select i.name from order_items i where i.order_id = o.id order by i.id) as items, o.total, o.courier, o.tracking from customers c left join orders o on o.id = $2 where c.id = $1").bind(customer).bind(order).fetch_one(&st.db).await?;
    let v = vars(&template.params, &template.body, &buyer);
    let result = match phone::whatsapp(&buyer.phone) {
        Some(to) => {
            // Id database ikut di kunci: database yang dibuat ulang tidak memakai kunci lama.
            let created: i64 = sqlx::query_scalar("select extract(epoch from created_at)::bigint from wa_messages where id = $1").bind(id).fetch_one(&st.db).await?;
            sendwia::send(&st.http, sw, template.sendwia_id, &to, &v, &format!("crm-{id}-{created}-{round}")).await
        }
        None => Sent::Failed { text: "Bukan nomor WhatsApp yang wajar.".into(), recipient: true },
    };
    let update = |status: &'static str, external: Option<String>, error: Option<String>| {
        sqlx::query("update wa_messages set status = $2, external_id = $3, error = $4, body = $5, template = $6,
            sent_at = case when $2 = 'scheduled' then null else sent_at end, send_at = case when $2 = 'scheduled' then now() + interval '10 minutes' else send_at end where id = $1")
            .bind(id).bind(status).bind(external).bind(error).bind(render(&template.body, &v)).bind(&template.name).execute(&st.db)
    };
    match result {
        Sent::Ok(ext) => { update("sent", Some(ext), None).await?; }
        Sent::Later(e) if attempts < MAX_ATTEMPTS => { update("scheduled", None, Some(e)).await?; }
        Sent::Later(text) => { update("failed", None, Some(format!("{text} Tidak pasti terkirim, jadi cek di SendWia sebelum mengirim ulang."))).await?; }
        Sent::Failed { text, recipient: true } => { update("failed", None, Some(text)).await?; }
        Sent::Failed { text, .. } => {
            update("failed", None, Some(text.clone())).await?;
            let row: i64 = sqlx::query_scalar("select count(*) from (select status from wa_messages where sent_at is not null order by sent_at desc, id desc limit $1) t where status = 'failed'").bind(FAILED_IN_ROW).fetch_one(&st.db).await?;
            if row == FAILED_IN_ROW {
                stop(&st.db, &format!("{FAILED_IN_ROW} pesan berturut-turut gagal. {text}")).await?;
            }
        }
        Sent::Stop(e) => {
            update("scheduled", None, Some(e.clone())).await?;
            stop(&st.db, &e).await?;
        }
    }
    crate::chat::note(&st.db, &[customer]).await?;
    Ok(true)
}

/// Pekerjaan latar: mengirim antrean, dan membuang unggahan yang tidak jadi diimpor.
pub async fn worker(st: AppState) {
    // Sisa "sending" dari server yang mati di tengah pengiriman: tidak diketahui terkirim atau tidak, jadi tidak dikirim ulang otomatis.
    let stuck = "update wa_messages set status = 'failed', error = 'Server berhenti saat mengirim, jadi tidak pasti terkirim. Cek di WhatsApp sebelum mengirim ulang.' where status = 'sending' and sent_at < now() - interval '2 minutes' returning customer_id";
    let (mut cleaned, mut synced) = (None::<std::time::Instant>, None::<std::time::Instant>);
    loop {
        if cleaned.is_none_or(|t| t.elapsed() > Duration::from_secs(3600)) {
            if let Err(e) = crate::imports::cleanup(&st.db).await {
                tracing::error!("membersihkan unggahan: {e}");
            }
            cleaned = Some(std::time::Instant::now());
        }
        // Daftar template dan persetujuan Meta mengikuti SendWia tanpa perlu ditekan. Selama nomor resminya belum terhubung, dicek tiap menit.
        let every = |sw: &crate::config::SendWia| Duration::from_secs(if sw.account.get().is_some() { 600 } else { 60 });
        if let Some(sw) = &st.cfg.wa && synced.is_none_or(|t| t.elapsed() > every(sw)) {
            let before = sw.account.get();
            let found = sendwia::find(&st.http, sw).await;
            if let Ok(id) = &found && before.as_ref() != Some(id) {
                tracing::info!("nomor WhatsApp resmi dipakai: {id}");
                st.tell("wa");
            }
            if let Err(e) = &found {
                if e.code != "no_number" {
                    tracing::warn!("mencari nomor resmi: {}", e.text);
                }
            } else if let Err(e) = crate::templates::sync(&st, sw).await {
                tracing::warn!("sinkron template: {e}");
            }
            synced = Some(std::time::Instant::now());
        }
        match sqlx::query_scalar::<_, i64>(stuck).fetch_all(&st.db).await {
            Ok(c) if c.is_empty() => {}
            Ok(c) => if let Err(e) = crate::chat::note(&st.db, &c).await { tracing::error!("antrean WhatsApp: {e}") },
            Err(e) => tracing::error!("antrean WhatsApp: {e}"),
        }
        match tick(&st).await {
            Ok(true) => st.tell("wa"),
            Ok(false) => {}
            Err(e) => tracing::error!("antrean WhatsApp: {e:#}"),
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

// ---------------------------------------------------------------------------
// Layar "WhatsApp"

#[derive(Debug, Default, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct WaCounts {
    pub all: i64,
    pub scheduled: i64,
    /// Diterima Meta (termasuk yang sudah sampai dan dibaca).
    pub sent: i64,
    pub read: i64,
    pub failed: i64,
    pub skipped: i64,
    pub today: i64,
}
#[derive(Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct WaRow {
    pub id: i64,
    pub customer_id: i64,
    pub name: String,
    pub phone: String,
    pub channel: String,
    /// Jenis pesan, lihat `WaRule`.
    pub kind: String,
    pub status: String,
    pub body: String,
    pub error: Option<String>,
    pub at: DateTime<Utc>,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct WaPage {
    pub settings: WaSettings,
    /// Urut yang didahulukan bila satu orang memenuhi beberapa syarat.
    pub rules: Vec<WaRule>,
    /// API key dan nomor SendWia sudah diisi di server.
    pub connected: bool,
    /// Server ini boleh mengirim ke pelanggan. Di komputer pengembang tidak.
    pub live: bool,
    pub counts: WaCounts,
    pub rows: Vec<WaRow>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}
#[derive(Default, Deserialize)]
pub struct WaQuery {
    #[serde(default)]
    status: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    page: i64,
}

pub async fn counts(db: &PgPool) -> sqlx::Result<WaCounts> {
    sqlx::query_as("select count(*) as all, count(*) filter (where status in ('scheduled', 'sending')) as scheduled, count(*) filter (where status in ('sent', 'delivered', 'read')) as sent,
        count(*) filter (where status = 'read') as read, count(*) filter (where status = 'failed') as failed, count(*) filter (where status = 'skipped') as skipped, count(*) filter (where sent_at >= current_date and status in ('sent', 'delivered', 'read')) as today from wa_messages").fetch_one(db).await
}

async fn page(_: User, State(st): State<AppState>, Query(q): Query<WaQuery>) -> ApiResult<Json<WaPage>> {
    const PER_PAGE: i64 = 25;
    let filter = |b: &mut QueryBuilder<Postgres>| {
        b.push(" from wa_messages w join customers c on c.id = w.customer_id where true");
        match q.status.as_str() {
            "scheduled" => { b.push(" and w.status in ('scheduled', 'sending')"); }
            "sent" => { b.push(" and w.status in ('sent', 'delivered', 'read')"); }
            s @ ("read" | "failed" | "skipped") => { b.push(" and w.status = ").push_bind(s.to_string()); }
            _ => {}
        }
        let text = q.q.trim();
        if !text.is_empty() {
            b.push(" and (c.name ilike ").push_bind(like(text));
            if let Some(d) = phone::digits(text) {
                b.push(" or c.phone_key like ").push_bind(format!("%{d}%"));
            }
            b.push(")");
        }
    };
    let mut b = QueryBuilder::new("select count(*)");
    filter(&mut b);
    let total: i64 = b.build_query_scalar().fetch_one(&st.db).await?;
    let page = q.page.clamp(1, ((total + PER_PAGE - 1) / PER_PAGE).max(1));
    let mut b = QueryBuilder::new("select w.id, w.customer_id, c.name, c.phone, coalesce((select o.channel from orders o where o.id = w.order_id), c.channel) as channel, w.kind, w.status, w.body, w.error, coalesce(w.sent_at, w.send_at) as at");
    filter(&mut b);
    b.push(" order by w.id desc limit ").push_bind(PER_PAGE).push(" offset ").push_bind((page - 1) * PER_PAGE);
    let rows = b.build_query_as().fetch_all(&st.db).await?;
    let (settings, counts, rules) = tokio::try_join!(settings(&st.db), counts(&st.db), rules::list(&st.db))?;
    Ok(Json(WaPage { settings, rules, connected: st.cfg.wa.is_some(), live: st.cfg.wa.as_ref().is_some_and(|w| w.live), counts, rows, total, page, per_page: PER_PAGE }))
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WaLimitsInput {
    pub daily_limit: i64,
    pub start_hour: u32,
    pub end_hour: u32,
}
async fn save_limits(_: Admin, State(st): State<AppState>, Json(s): Json<WaLimitsInput>) -> ApiResult<Json<WaSettings>> {
    let mut f = Fields::default();
    f.check((1..=100_000).contains(&s.daily_limit), "daily_limit", "Batas harian minimal 1.");
    f.check(s.start_hour < s.end_hour && s.end_hour <= 24, "end_hour", "Jam selesai harus setelah jam mulai.");
    f.done()?;
    merge(&st.db, serde_json::to_value(&s).map_err(anyhow::Error::from)?).await?;
    Ok(Json(settings(&st.db).await?))
}

/// Nomor pengirim dan saldonya, langsung dari SendWia. Diminta terpisah supaya halamannya tidak menunggu.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct WaSender {
    pub name: String,
    pub phone: String,
    pub online: bool,
    /// Rupiah. None bila SendWia tidak menjawab.
    pub balance: Option<i64>,
}
async fn sender(_: User, State(st): State<AppState>) -> ApiResult<Json<Option<WaSender>>> {
    let Some(sw) = &st.cfg.wa else { return Ok(Json(None)) };
    let get = |path: &'static str| sendwia::call(&st.http, sw, reqwest::Method::GET, path, None, None);
    let (accounts, balance) = tokio::join!(get("/accounts"), get("/balance"));
    let accounts = accounts?;
    let id = sendwia::account(&st.http, sw).await?;
    let a = accounts["data"].as_array().and_then(|l| l.iter().find(|a| a["id"] == id.as_str())).ok_or_else(|| AppError::bad("Nomor pengirim di pengaturan server tidak ada di akun SendWia ini."))?;
    let text = |k: &str| a[k].as_str().unwrap_or_default().to_string();
    let balance = balance.ok().and_then(|b| b["data"]["spendable"].as_f64().or(b["data"]["amount"].as_f64())).map(|n| n as i64);
    Ok(Json(Some(WaSender { name: text("name"), phone: text("phone_number"), online: a["status"] == "connected", balance })))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct WaSwitchInput {
    pub enabled: bool,
}
async fn switch(_: Admin, State(st): State<AppState>, Json(input): Json<WaSwitchInput>) -> ApiResult<Json<WaSettings>> {
    if input.enabled {
        match &st.cfg.wa {
            None => return Err(AppError::bad("API key SendWia belum dipasang di server, jadi pengiriman belum bisa dinyalakan.")),
            Some(w) if !w.live => return Err(AppError::bad("Pengiriman dikunci di server ini, supaya data contoh tidak terkirim ke orang sungguhan.")),
            Some(w) => { sendwia::account(&st.http, w).await?; }
        }
        if rules::ready(&st.db).await?.is_empty() {
            return Err(AppError::bad("Belum ada jenis pesan yang siap. Pilih templatenya dulu."));
        }
    }
    merge(&st.db, json!({"enabled": input.enabled, "paused_reason": ""})).await?;
    Ok(Json(settings(&st.db).await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct WaTestInput {
    pub phone: String,
    /// Jenis pesan yang dicoba.
    pub kind: String,
}
/// Kirim template ke nomor sendiri dengan data contoh. Tidak masuk riwayat pelanggan.
async fn test(_: Admin, State(st): State<AppState>, Json(input): Json<WaTestInput>) -> ApiResult<StatusCode> {
    let sw = st.cfg.wa.as_ref().ok_or_else(|| AppError::bad("API key SendWia belum dipasang di server."))?;
    let t = rules::template(&st.db, &input.kind).await?.ok_or_else(|| AppError::field("kind", "Jenis pesan ini belum punya template."))?;
    if let Some(p) = t.problem() {
        return Err(AppError::bad(p));
    }
    let to = phone::whatsapp(&input.phone).ok_or_else(|| AppError::field("phone", "Nomor WhatsApp belum benar."))?;
    let b = Buyer { name: "Sari Lestari".into(), phone: String::new(), channel: "shopee".into(), city: "Bandung".into(), order_no: Some("CONTOH123".into()), items: vec!["Brightening Serum".into()], total: Some(149_000), courier: Some("JNT REG".into()), tracking: Some("JX0123456789".into()) };
    match sendwia::send(&st.http, sw, t.sendwia_id, &to, &vars(&t.params, &t.body, &b), &format!("crm-tes-{}", uuid::Uuid::new_v4())).await {
        Sent::Ok(_) => Ok(StatusCode::NO_CONTENT),
        Sent::Failed { text: e, .. } | Sent::Later(e) | Sent::Stop(e) => Err(AppError::Bad(e)),
    }
}

/// Kirim ulang pesan yang gagal, atau antrekan lagi yang dilewati.
async fn retry(_: User, State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let customer: Option<i64> = sqlx::query_scalar("update wa_messages w set status = 'scheduled', error = null, external_id = null, send_at = now(), sent_at = null, attempts = 0, round = round + 1 from customers c where w.id = $1 and c.id = w.customer_id and not c.opted_out and w.status in ('failed', 'skipped') returning w.customer_id")
        .bind(id).fetch_optional(&st.db).await?;
    let customer = customer.ok_or_else(|| AppError::conflict("Pesan ini tidak bisa dikirim ulang."))?;
    crate::chat::note(&st.db, &[customer]).await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn cancel(_: User, State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let n = sqlx::query("update wa_messages set status = 'skipped', error = 'Dibatalkan dari CRM.' where id = $1 and status = 'scheduled'").bind(id).execute(&st.db).await?.rows_affected();
    if n == 0 { Err(AppError::conflict("Pesan ini sudah dikirim atau sudah dibatalkan.")) } else { Ok(StatusCode::NO_CONTENT) }
}

// ---------------------------------------------------------------------------
// Webhook SendWia: status pesan, permintaan berhenti, dan tanda ada pesan baru.

/// "t=<detik>,v1=<hex>": HMAC-SHA256 dari "<t>.<isi>". Kiriman ulang diterima sampai tiga hari.
fn signed(secret: &str, header: &str, body: &[u8], now: i64) -> bool {
    let part = |k: &'static str| header.split(',').filter_map(move |p| p.trim().split_once('=')).filter(move |p| p.0 == k).map(|p| p.1);
    let Some(t) = part("t").next().filter(|t| t.parse::<i64>().is_ok_and(|t| (now - t).abs() < 3 * 86_400)) else { return false };
    part("v1").filter_map(|h| hex::decode(h).ok()).any(|h| {
        let Ok(mut mac) = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()) else { return false };
        mac.update(t.as_bytes());
        mac.update(b".");
        mac.update(body);
        mac.verify_slice(&h).is_ok()
    })
}

async fn webhook(State(st): State<AppState>, headers: HeaderMap, body: Bytes) -> ApiResult<StatusCode> {
    let secret = st.cfg.wa_webhook_secret.as_deref().ok_or(AppError::Forbidden)?;
    let given = headers.get("x-sendwia-signature").and_then(|h| h.to_str().ok()).ok_or(AppError::Forbidden)?;
    if !signed(secret, given, &body, Utc::now().timestamp()) {
        return Err(AppError::Forbidden);
    }
    let j: Value = serde_json::from_slice(&body).map_err(|_| AppError::bad("Isi webhook bukan JSON."))?;
    let (kind, d) = (j["type"].as_str().unwrap_or_default(), &j["data"]);
    match kind {
        "message.status" | "message.failed" => {
            let (Some(id), Some(status)) = (d["message_id"].as_str(), if kind == "message.failed" { Some("failed") } else { d["status"].as_str() }) else { return Ok(StatusCode::OK) };
            let error = (status == "failed").then(|| d["error"]["message"].as_str().unwrap_or("Pesan gagal terkirim tanpa keterangan dari Meta.").chars().take(400).collect::<String>());
            // Pesan yang belum dikenal: balasan AI atau admin yang baru saja terkirim.
            if !crate::outbox::update(&st, id, status, error.as_deref()).await? {
                st.chat_wake.notify_one();
            }
            // Kabar bisa mendahului jawaban kirim: tunggu sebentar bila masih ada pesan yang sedang dikirim.
            for wait in [0, 1500] {
                tokio::time::sleep(Duration::from_millis(wait)).await;
                // Kabar yang datang terlambat tidak memundurkan status: "sampai" setelah "dibaca" diabaikan.
                let known = sqlx::query_scalar::<_, i64>("with u as (update wa_messages set status = $2, error = $3 where external_id = $1 and case $2 when 'delivered' then status = 'sent' when 'read' then status in ('sent', 'delivered') when 'failed' then status = 'sent' else false end)
                    select count(*) from wa_messages where external_id = $1 or status = 'sending'").bind(id).bind(status).bind(&error).fetch_one(&st.db).await?;
                let saved: bool = sqlx::query_scalar("select exists(select 1 from wa_messages where external_id = $1)").bind(id).fetch_one(&st.db).await?;
                if saved {
                    st.tell("wa");
                }
                if saved || known == 0 {
                    break;
                }
            }
        }
        // Tulisannya tetap diambil dari ChatGerCep, supaya sama persis dengan yang dibaca AI. Dari kabar ini hanya medianya yang disimpan.
        "message.received" | "message.sent_from_phone" | "message.sent_by_agent" => {
            crate::media::note(&st, d, kind != "message.received").await?;
            st.chat_wake.notify_one();
        }
        "contact.opted_out" => {
            if let Some(key) = d["phone"].as_str().and_then(phone::key) {
                sqlx::query("update customers set opted_out = true where phone_key = $1").bind(key).execute(&st.db).await?;
                skip_opted_out(&mut *st.db.acquire().await?).await?;
            }
        }
        _ => {}
    }
    Ok(StatusCode::OK)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/wa", get(page))
        .route("/wa/limits", put(save_limits))
        .route("/wa/sender", get(sender))
        .route("/wa/enabled", put(switch))
        .route("/wa/test", post(test))
        .route("/wa/{id}/retry", post(retry))
        .route("/wa/{id}/cancel", post(cancel))
        .route("/webhooks/sendwia", post(webhook))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isi_template_selalu_layak_kirim() {
        let b = Buyer { name: "Customer".into(), phone: String::new(), channel: "tiktok".into(), city: String::new(), order_no: Some("AUTO-ab12".into()), items: vec!["Serum\n  Pria".into()], total: None, courier: Some("JNT COD".into()), tracking: Some("JX1".into()) };
        assert_eq!(vars(&crate::templates::FIELDS.map(|f| f.0.to_string()), "", &b), ["Kak", "Kak", "TikTok Shop", "Serum Pria", "-", "-", "-", "J&T Express", "JX1", "https://cekresi.com/?noresi=JX1"]);
        assert_eq!([0, 950, 149_000, 1_250_000].map(rupiah), ["Rp 0", "Rp 950", "Rp 149.000", "Rp 1.250.000"]);
    }
    #[test]
    fn customer_tanpa_nama_tidak_disapa_dua_kali() {
        let b = |name: &str| Buyer { name: name.into(), phone: String::new(), channel: "tiktok".into(), city: String::new(), order_no: None, items: vec![], total: None, courier: None, tracking: None };
        let greet = |body: &str, name: &str| render(body, &vars(&["nama".into()], body, &b(name)));
        assert_eq!(greet("Halo Kak {{1}}, apa kabar?", "Customer"), "Halo Kak Sahabat Seruni, apa kabar?");
        assert_eq!(greet("Halo Kak *{{1}}*!", ""), "Halo Kak *Sahabat Seruni*!");
        assert_eq!(greet("Halo {{1}}, apa kabar?", "Customer"), "Halo Kak, apa kabar?");
        assert_eq!(greet("Halo Kak {{1}}, apa kabar?", "Dewi Safitri"), "Halo Kak Dewi, apa kabar?");
    }
    #[test]
    fn judul_toko_diringkas() {
        for (title, want) in [
            ("[PARIS PERNANDES APPROVED] Seruni 3 IN One Cleansing Power Face Wash - Sabun Cuci Muka Pria – 2 Pcs", Some("3 IN One Cleansing Power Face Wash")),
            ("[ NEW PRODUCT ] Seruni Hair Boost Tonic  – Menguatkan Akar Rambut | Anti Rontok – 1 PCS", Some("Hair Boost Tonic")),
            ("[SPESIAL LAUNCHING] Paket Skincare Pria | Seruni Bright Skin Booster | Face Wash + Serum", Some("Bright Skin Booster")),
            ("Seruni x Dochi Sadega Action Power Body Wash - Segar", Some("Dochi Sadega Action Power Body Wash")),
            ("Seruni Clean Skin Series + E-Book", Some("Clean Skin Series + E-Book")),
            ("[BEST SELLER] Seruni - Paket Perfect Glowing - Membantu Mencerahkan Wajah & Flek Hitam [ 4 Pcs ]", Some("Paket Perfect Glowing")),
            ("Seruni – Exclusive Night Cream – Membantu Mencerahkan Wajah & Membantu Menutrisi Kulit Di Malam Hari – [ 1 Pcs ]", Some("Exclusive Night Cream")),
            ("Paket Bundling Seruni Exclusive Day Cream & Exclusive Night Cream [ 2 Pcs ]", Some("Paket Bundling Exclusive Day Cream & Exclusive Night Cream")),
            ("Brightening serum", Some("Brightening Serum")), ("Sc serum", Some("SC Serum")), ("Tas Seruni", Some("Tas")), ("Serum", Some("Serum")),
            ("MCT.TB", None), ("CCS.N", None), ("Seruni", None), ("[PROMO]", None), ("", None),
        ] {
            assert_eq!(short_name(title).as_deref(), want, "{title}");
        }
        assert!(short_name(&"Serum Pria ".repeat(30)).is_some_and(|n| n.len() <= 60 && n.ends_with(char::is_alphabetic)));
        let list = |t: &[&str]| products(&t.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(list(&["Face Wash"]), "Face Wash");
        assert_eq!(list(&["Face Wash", "Seruni SC Serum - Untuk Pria", "face wash"]), "Face Wash dan SC Serum");
        assert_eq!(list(&["Face Wash", "Serum", "Tonic"]), "Face Wash, Serum, dan Tonic");
        assert_eq!(list(&["Face Wash", "Serum", "Tonic", "Soap"]), "Face Wash, Serum, dan 2 produk lainnya");
        assert_eq!(list(&["Face Wash", "MCT.TB"]), "Face Wash dan 1 produk lainnya");
        assert_eq!([list(&[]), list(&["MCT.TB"])], ["produk Seruni", "produk Seruni"]);
    }
}
