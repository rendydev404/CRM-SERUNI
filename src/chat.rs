//! Layar Chat: percakapan nomor WhatsApp resmi yang dijawab AI ChatGerCep, dan balasan admin.
//! Isinya disalin dari ChatGerCep: hanya percakapan yang berubah yang diambil.
use crate::{auth::{Admin, User}, chatgercep::{self as cg, Conversation, Rejected}, config::ChatGercep, customers::like, error::{ApiResult, AppError}, media::{self, WaMedia}, phone, state::AppState};
use axum::{Json, Router, extract::{Path, Query, State}, http::StatusCode, routing::{get, post, put}};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Postgres, QueryBuilder, types::Json as Jsonb};
use std::{collections::HashMap, time::{Duration, Instant}};
use ts_rs::TS;

/// Layar yang terbuka di banyak perangkat tetap hanya memicu satu pengambilan per sekian detik.
const FRESH: Duration = Duration::from_secs(3);
/// Bila kabar pesan baru datang lewat webhook, membuka layar Chat tidak perlu selalu bertanya ke ChatGerCep.
const FRESH_LIVE: Duration = Duration::from_secs(60);
/// Webhook sampai di sini dan di ChatGerCep bersamaan, jadi diberi waktu mencatatnya. Bila belum ada juga, dicoba lagi.
const SETTLE: Duration = Duration::from_millis(600);
const TRIES: u8 = 3;
/// Setelah ini WhatsApp hanya menerima template, bukan balasan biasa.
const WINDOW_HOURS: i64 = 24;
/// Jeda AI saat admin mengambil alih, dan setelah admin membalas. Jeda bawaan ChatGerCep setelah balasan bisa hanya satu menit.
const TAKE_OVER_MINUTES: i32 = 24 * 60;
const AFTER_REPLY_MINUTES: i64 = 60;
const MESSAGES: i64 = 50;
/// Belum dijawab siapa pun: AI biasanya membalas dalam hitungan detik. Yang sudah lewat 24 jam tidak bisa dibalas lagi.
pub const WAITING: &str = "ch.last_by = 'customer' and ch.customer_at > now() - interval '24 hours' and ch.customer_at < now() - interval '2 minutes'";

fn by(role: &str) -> &'static str {
    match role {
        "ai" => "ai",
        "manusia" => "admin",
        _ => "customer",
    }
}
fn time(seconds: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(seconds, 0).filter(|_| seconds > 0)
}
fn ai(c: &Conversation) -> (&'static str, Option<DateTime<Utc>>) {
    match c.bot.as_str() {
        "dijeda" => ("paused", time(c.jeda_sampai)),
        "dibisukan" => ("muted", None),
        _ => ("on", None),
    }
}

/// Yang sudah tersimpan tentang satu percakapan, untuk mengenali yang berubah.
#[derive(sqlx::FromRow)]
struct Known {
    phone_key: String,
    remote_id: Option<i64>,
    total: i32,
    last_at: Option<DateTime<Utc>>,
    ai: String,
    paused_until: Option<DateTime<Utc>>,
    contact_name: Option<String>,
    contact_rule: Option<String>,
    ai_silent: bool,
}
/// Kontak tersimpan: (nama, aturan).
fn contact(c: &Conversation) -> (Option<&str>, Option<&'static str>) {
    (c.kontak.as_ref().map(|k| k.nama.as_deref().unwrap_or_default()), c.kontak.as_ref().map(|k| crate::contacts::rule(&k.aturan)))
}

/// Samakan dengan ChatGerCep. `force`: jangan memakai hasil yang baru saja diambil. true = ada yang berubah.
pub async fn sync(st: &AppState, force: bool) -> Result<bool, Rejected> {
    let Some(c) = &st.cfg.chat else { return Ok(false) };
    let mut last = st.chat_sync.lock().await;
    if let Some((at, result)) = &*last && at.elapsed() < (if st.realtime() && result.is_ok() { FRESH_LIVE } else { FRESH }) && !force {
        return result.clone().map(|()| false);
    }
    let result = pull(st, c).await.map_err(|e| match e.downcast::<PullError>() {
        Ok(PullError(r)) => r,
        Err(e) => {
            tracing::error!("chat: {e:#}");
            Rejected { code: "db".into(), text: "Chat terbaru belum bisa disimpan. Coba lagi sebentar.".into() }
        }
    });
    *last = Some((Instant::now(), result.clone().map(|_| ())));
    if result == Ok(true) {
        st.tell("chat");
    }
    result
}
#[derive(Debug, thiserror::Error)]
#[error("{}", .0.text)]
struct PullError(Rejected);
impl From<Rejected> for PullError {
    fn from(e: Rejected) -> Self {
        Self(e)
    }
}

async fn pull(st: &AppState, c: &ChatGercep) -> anyhow::Result<bool> {
    let mut changed: Vec<(Conversation, String, bool)> = vec![];
    let mut after: Option<String> = None;
    // Terbaru dulu. Berhenti di halaman pertama yang semuanya sudah tersimpan.
    loop {
        let page = cg::conversations(&st.http, c, after.as_deref()).await.map_err(PullError)?;
        let rows: Vec<(Conversation, String)> = page.data.into_iter().filter_map(|r| r.telepon.as_deref().and_then(phone::key).map(|k| (r, k))).collect();
        let keys: Vec<String> = rows.iter().map(|r| r.1.clone()).collect();
        let known: HashMap<String, Known> = sqlx::query_as::<_, Known>("select phone_key, remote_id, total, last_at, ai, paused_until, contact_name, contact_rule, ai_silent from chats where phone_key = any($1)")
            .bind(keys).fetch_all(&st.db).await?.into_iter().map(|r| (r.phone_key.clone(), r)).collect();
        let before = changed.len();
        for (r, key) in rows {
            let total = r.jumlah.masuk + r.jumlah.ai + r.jumlah.manusia;
            let old = known.get(&key);
            let news = old.is_none_or(|k| k.remote_id.is_none_or(|id| id.to_string() != r.id) || k.total != total || k.last_at != time(r.terakhir_pada));
            let (state, until) = ai(&r);
            if news || old.is_some_and(|k| k.ai != state || k.paused_until != until || k.ai_silent != r.kontak_diam || (k.contact_name.as_deref(), k.contact_rule.as_deref()) != contact(&r)) {
                changed.push((r, key, news));
            }
        }
        after = page.berikutnya;
        if after.is_none() || changed.len() == before {
            break;
        }
    }
    if changed.iter().any(|c| c.2) {
        crate::outbox::spawn(st);
    }
    // Yang terlama dulu: bila terputus di tengah, sisanya tetap di urutan teratas dan ditemukan lagi di putaran berikutnya.
    let any = !changed.is_empty();
    for (r, key, news) in changed.into_iter().rev() {
        store(st, c, &r, &key, news).await?;
    }
    if any {
        media::link(&st.db).await?;
    }
    Ok(any)
}

async fn store(st: &AppState, c: &ChatGercep, r: &Conversation, key: &str, news: bool) -> anyhow::Result<()> {
    let Ok(remote) = r.id.parse::<i64>() else { return Ok(()) };
    let (mut found, mut seen) = (vec![], 0_i64);
    if news {
        seen = sqlx::query_scalar("select coalesce(max(m.id), 0) from chats c join chat_messages m on m.chat_id = c.id where c.phone_key = $1").bind(key).fetch_one(&st.db).await?;
        let mut before = None;
        loop {
            let page = cg::messages(&st.http, c, remote, before).await.map_err(PullError)?;
            let ids: Vec<i64> = page.data.iter().filter_map(|m| m.id.parse().ok()).collect();
            let oldest = ids.iter().min().copied();
            found.extend(page.data);
            if !page.ada_sebelumnya || oldest.is_none_or(|o| o <= seen) {
                break;
            }
            before = oldest;
        }
        found.retain(|m| m.id.parse::<i64>().is_ok_and(|id| id > seen));
    }
    let customer_at = found.iter().filter(|m| m.peran == "pelanggan").map(|m| m.waktu).max().and_then(time);
    let (state, until) = ai(r);
    let mut tx = st.db.begin().await?;
    let id: i64 = sqlx::query_scalar("insert into chats as c (phone_key, phone, name, remote_id, total, snippet, last_by, last_at, customer_at, ai, paused_until, contact_name, contact_rule, ai_silent) values ($1, $2, $3, $4, $5, $6, $7, coalesce($8, now()), $9, $10, $11, $12, $13, $14)
        on conflict (phone_key) do update set phone = excluded.phone, name = case when excluded.name = '' then c.name else excluded.name end, remote_id = excluded.remote_id, total = excluded.total, snippet = excluded.snippet,
            last_by = excluded.last_by, last_at = excluded.last_at, customer_at = greatest(c.customer_at, excluded.customer_at), ai = excluded.ai, paused_until = excluded.paused_until,
            contact_name = excluded.contact_name, contact_rule = excluded.contact_rule, ai_silent = excluded.ai_silent returning id")
        .bind(key).bind(r.telepon.as_deref().unwrap_or_default()).bind(r.nama.as_deref().unwrap_or_default()).bind(remote).bind(r.jumlah.masuk + r.jumlah.ai + r.jumlah.manusia)
        .bind(r.cuplikan.as_deref().unwrap_or_default()).bind(by(&r.pengirim_akhir)).bind(time(r.terakhir_pada)).bind(customer_at).bind(state).bind(until).bind(contact(r).0).bind(contact(r).1).bind(r.kontak_diam).fetch_one(&mut *tx).await?;
    if !found.is_empty() {
        let ids: Vec<i64> = found.iter().filter_map(|m| m.id.parse().ok()).collect();
        sqlx::query("insert into chat_messages (id, chat_id, by, text, at) select t.id, $1, t.by, t.text, to_timestamp(t.at) from unnest($2::bigint[], $3::text[], $4::text[], $5::bigint[]) t (id, by, text, at) on conflict (id) do nothing")
            .bind(id).bind(ids).bind(found.iter().map(|m| by(&m.peran)).collect::<Vec<_>>()).bind(found.iter().map(|m| m.teks.clone()).collect::<Vec<_>>()).bind(found.iter().map(|m| m.waktu).collect::<Vec<_>>()).execute(&mut *tx).await?;
        merge_echoes(&mut tx, id, seen).await?;
    }
    // Reaksi tidak mengubah siapa yang bicara terakhir. Menurut ChatGerCep balasan admin yang terkirim terakhir adalah "AI" (lihat merge_echoes), jadi yang dipakai catatan di sini.
    sqlx::query("update chats c set last_by = m.by from (select by from chat_messages where chat_id = $1 order by text = '[Reaction]', id desc limit 1) m where c.id = $1 and c.last_by <> m.by").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// Balasan admin dicatat ChatGerCep dua kali: sebagai admin saat ditulis, lalu sebagai AI saat terkirim. Digabung menjadi satu pesan admin.
/// Yang disimpan id yang kedua, supaya "sudah tersalin sampai mana" tetap benar.
async fn merge_echoes(conn: &mut PgConnection, chat: i64, seen: i64) -> sqlx::Result<()> {
    const PAIR: &str = "m.chat_id = $1 and m.by = 'admin' and m.id < a.id and m.text = a.text and a.at - m.at between interval '0' and interval '10 minutes'";
    let echoes: Vec<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("select a.id from chat_messages a where a.chat_id = $1 and a.id > $2 and a.by = 'ai' and exists (select 1 from chat_messages m where {PAIR}) order by a.id")))
        .bind(chat).bind(seen).fetch_all(&mut *conn).await?;
    for echo in &echoes {
        // Satu gema menghapus tepat satu catatan admin, jadi teks yang memang dikirim dua kali tetap tampil dua kali.
        sqlx::query(sqlx::AssertSqlSafe(format!("with gone as (delete from chat_messages where id = (select m.id from chat_messages m, chat_messages a where a.id = $2 and {PAIR} order by m.id limit 1) returning at)
            update chat_messages c set by = 'admin', at = gone.at from gone where c.id = $2"))).bind(chat).bind(echo).execute(&mut *conn).await?;
    }
    Ok(())
}

/// Pesan otomatis (`wa_messages`) yang sudah dicoba dikirim, jadi tampil di chat.
const SHOWN: &str = "sent_at is not null and body <> '' and status <> 'sending'";
/// Catat pesan otomatis terakhir tiap customer di daftar chat. ChatGerCep tidak mengenal pesan ini, dan percakapannya baru ada di sana setelah customer membalas.
pub async fn note(db: &sqlx::PgPool, customers: &[i64]) -> sqlx::Result<()> {
    sqlx::query(sqlx::AssertSqlSafe(format!("insert into chats (phone_key, phone, crm_id, crm_at) select c.phone_key, '62' || c.phone_key, w.id, w.sent_at from customers c
            left join lateral (select id, sent_at from wa_messages where customer_id = c.id and {SHOWN} order by sent_at desc, id desc limit 1) w on true
            where c.id = any($1) and (w.id is not null or exists (select 1 from chats h where h.phone_key = c.phone_key))
        on conflict (phone_key) do update set crm_id = excluded.crm_id, crm_at = excluded.crm_at"))).bind(customers).execute(db).await.map(|_| ())
}

/// Sakelar "AI membalas chat WhatsApp". Tidak menyentuh pesan otomatis berbayar (wa.rs), yang dikirim lewat SendWia.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Bot {
    on: bool,
    /// Dipilih saat ChatGerCep belum tersambung: diterapkan begitu tersambung.
    pending: bool,
}
/// Dipegang selama sakelarnya dibaca lalu diubah, supaya nilai sesaat di ChatGerCep tidak dianggap pilihan tim (lihat knowledge.rs).
pub static BOT_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
pub async fn bot_on(db: &sqlx::PgPool) -> sqlx::Result<bool> {
    Ok(bot(db).await?.on)
}
/// `pending`: pilihan ini diterapkan lagi oleh `align` sampai berhasil.
pub async fn hold_bot(db: &sqlx::PgPool, on: bool, pending: bool) -> sqlx::Result<()> {
    save_bot(db, Bot { on, pending }, None).await
}
async fn bot(db: &sqlx::PgPool) -> sqlx::Result<Bot> {
    Ok(sqlx::query_scalar::<_, Jsonb<Bot>>("select value from settings where key = 'wa_ai'").fetch_optional(db).await?.map_or(Bot { on: true, pending: false }, |b| b.0))
}
/// `old`: hanya bila belum diubah orang lain sejak dibaca.
async fn save_bot(db: &sqlx::PgPool, new: Bot, old: Option<Bot>) -> sqlx::Result<()> {
    sqlx::query("insert into settings (key, value) values ('wa_ai', $1) on conflict (key) do update set value = excluded.value, updated_at = now() where $2::jsonb is null or settings.value = $2").bind(Jsonb(new)).bind(old.map(Jsonb)).execute(db).await.map(|_| ())
}
/// Samakan sakelarnya: pilihan yang tertunda diterapkan, selain itu mengikuti ChatGerCep.
pub async fn align(st: &AppState, c: &ChatGercep) -> anyhow::Result<()> {
    let _hold = BOT_LOCK.lock().await;
    let old = bot(&st.db).await?;
    let new = if old.pending {
        cg::set_bot(&st.http, c, old.on).await.map_err(PullError)?;
        Bot { pending: false, ..old }
    } else {
        Bot { on: cg::bot(&st.http, c).await.map_err(PullError)?, pending: false }
    };
    if new != old {
        save_bot(&st.db, new, Some(old)).await?;
        st.tell("chat");
    }
    Ok(())
}
async fn set_bot(Admin(me): Admin, State(st): State<AppState>, Json(input): Json<ChatAiInput>) -> ApiResult<StatusCode> {
    let _hold = BOT_LOCK.lock().await;
    if let Some(c) = &st.cfg.chat {
        cg::set_bot(&st.http, c, input.on).await?;
    }
    save_bot(&st.db, Bot { on: input.on, pending: st.cfg.chat.is_none() }, None).await?;
    tracing::info!("balasan AI WhatsApp: {} oleh pengguna {}", input.on, me.id);
    st.tell("chat");
    Ok(StatusCode::NO_CONTENT)
}

/// Menyalin begitu ada kabar dari webhook, walau layarnya tidak dibuka. Tanpa kabar, tetap diperiksa sesekali untuk yang terlewat.
pub async fn worker(st: AppState) {
    let Some(c) = &st.cfg.chat else { return };
    // tries: sisa percobaan mencari pesan yang dikabarkan webhook. 0 = pemeriksaan berkala.
    let (mut last, mut left, mut tries) = (String::new(), false, 0);
    loop {
        if tries == 0 && let Err(e) = align(&st, c).await {
            tracing::warn!("sakelar AI WhatsApp: {e}");
        }
        let now = sync(&st, tries > 0).await;
        let problem = now.as_ref().err().map(|e| e.text.clone()).unwrap_or_default();
        if problem != last && !problem.is_empty() {
            tracing::warn!("chat: {problem}");
        }
        // Yang baru tersalin sudah dicarikan statusnya oleh `pull`.
        if tries == 0 && let Err(e) = media::catch_up(&st).await {
            tracing::warn!("media WhatsApp: {e:#}");
        }
        if tries == 0 || tries == TRIES && now != Ok(true) {
            left = crate::outbox::sync(&st).await.unwrap_or_else(|e| {
                tracing::warn!("status pesan: {e:#}");
                true
            });
        }
        tries = if now == Ok(false) { tries.saturating_sub(1) } else { 0 };
        let rest = match tries {
            2 => 2,
            1 => 4,
            _ if st.realtime() && !left && problem.is_empty() => 300,
            _ => 60,
        };
        last = problem;
        // Kabar berikutnya selalu didahulukan, juga selagi menunggu percobaan ulang.
        if tokio::time::timeout(Duration::from_secs(rest), st.chat_wake.notified()).await.is_ok() {
            tokio::time::sleep(SETTLE).await;
            tries = TRIES;
        }
    }
}

pub async fn waiting(db: &sqlx::PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("select count(*) from chats ch where {WAITING}"))).fetch_one(db).await
}

#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ChatRow {
    pub id: i64,
    /// Nama di data CRM, atau nama WhatsApp-nya, atau nomornya.
    pub name: String,
    pub phone: String,
    pub customer_id: Option<i64>,
    pub snippet: String,
    /// "customer" | "ai" | "admin" | "crm" (pesan otomatis dari CRM)
    pub last_by: String,
    pub last_at: DateTime<Utc>,
    /// Status pesan terakhir bila dari kita: sent, delivered, read, atau failed. null = tidak diketahui.
    pub last_status: Option<String>,
    pub waiting: bool,
    /// Percakapannya sudah ada di ChatGerCep. false = baru dikirimi pesan otomatis, belum pernah membalas.
    pub started: bool,
    /// "on" | "paused" | "muted" (dibisukan penyaring ChatGerCep)
    pub ai: String,
    pub paused_until: Option<DateTime<Utc>>,
    /// Aturan kontaknya: "default" | "always" | "never". null = nomornya tidak tersimpan.
    pub contact_rule: Option<String>,
    /// AI tidak membalas chat ini karena aturan kontaknya.
    pub ai_silent: bool,
}
fn columns() -> String {
    format!("ch.id, coalesce(nullif(c.name, 'Customer'), nullif(ch.contact_name, ''), nullif(ch.name, ''), ch.phone) as name, ch.phone, c.id as customer_id, coalesce(left(regexp_replace(w.body, '\\s+', ' ', 'g'), 120), ch.snippet) as snippet,
        case when w.id is null then coalesce(ch.last_by, 'crm') else 'crm' end as last_by, coalesce(ch.sort_at, now()) as last_at, ch.remote_id is not null as started,
        coalesce(w.status, (select o.status from (select m.id from chat_messages m where m.chat_id = ch.id order by m.id desc limit 1) m join wa_outbox o on o.chat_message_id = m.id where ch.last_by <> 'customer')) as last_status, ({WAITING}) is true as waiting,
        case when ch.ai = 'paused' and ch.paused_until <= now() then 'on' else ch.ai end as ai, ch.paused_until, ch.contact_rule, ch.ai_silent")
}
/// `w`: pesan otomatis dari CRM, hanya bila itu yang terakhir di chat ini.
const FROM: &str = " from chats ch left join customers c on c.phone_key = ch.phone_key left join wa_messages w on w.id = ch.crm_id and (ch.last_at is null or ch.crm_at > ch.last_at)";

#[derive(Debug, Default, Deserialize)]
pub struct ChatQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub limit: i64,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ChatPage {
    pub rows: Vec<ChatRow>,
    pub more: bool,
    pub waiting: i64,
    /// Kunci ChatGerCep sudah dipasang di server.
    pub connected: bool,
    /// Sakelar utama balasan AI WhatsApp.
    pub ai_on: bool,
    /// Sebab chat terbaru tidak bisa diambil. Yang sudah tersimpan tetap tampil.
    pub problem: Option<String>,
}

async fn list(_: User, State(st): State<AppState>, Query(q): Query<ChatQuery>) -> ApiResult<Json<ChatPage>> {
    let problem = sync(&st, false).await.err().map(|e| e.text);
    let limit = q.limit.clamp(30, 600);
    let mut b = QueryBuilder::<Postgres>::new(format!("select {}{FROM} where ch.sort_at is not null", columns()));
    if q.waiting {
        b.push(" and ").push(WAITING);
    }
    let text = q.q.trim();
    if !text.is_empty() {
        b.push(" and (c.name ilike ").push_bind(like(text)).push(" or ch.name ilike ").push_bind(like(text)).push(" or ch.contact_name ilike ").push_bind(like(text));
        if let Some(d) = phone::digits(text) {
            b.push(" or ch.phone_key like ").push_bind(format!("%{d}%"));
        }
        b.push(")");
    }
    b.push(" order by ch.sort_at desc, ch.id desc limit ").push_bind(limit + 1);
    let rows = b.build_query_as().fetch_all(&st.db);
    let (mut rows, waiting, bot): (Vec<ChatRow>, i64, Bot) = tokio::try_join!(rows, waiting(&st.db), bot(&st.db))?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    Ok(Json(ChatPage { rows, more, waiting, connected: st.cfg.chat.is_some(), ai_on: bot.on, problem }))
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ChatMessage {
    pub id: i64,
    /// "customer" | "ai" | "admin" | "crm" (pesan otomatis dari CRM)
    pub by: String,
    pub text: String,
    pub error: Option<String>,
    /// sent, delivered, read, atau failed. null = pesan customer, atau SendWia tidak mencatatnya (dikirim dari HP).
    pub status: Option<String>,
    /// Template, bukan tulisan AI: pesan otomatis dari ERP atau ChatGerCep.
    pub template: bool,
    pub at: DateTime<Utc>,
    /// Foto, video, suara, atau berkas di pesan ini. `text` tinggal tulisannya.
    #[sqlx(json(nullable))]
    pub media: Option<WaMedia>,
}
#[derive(Debug, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct ChatCustomer {
    pub id: i64,
    pub orders_count: i32,
    pub total_spent: i64,
    pub last_order_at: Option<DateTime<Utc>>,
    pub last_summary: Option<String>,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ChatThread {
    pub chat: ChatRow,
    pub customer: Option<ChatCustomer>,
    /// Lama ke baru.
    pub messages: Vec<ChatMessage>,
    /// Masih ada yang lebih lama.
    pub more: bool,
    /// Sampai kapan boleh dibalas. null = sudah lewat 24 jam sejak pesan terakhir customer.
    pub reply_until: Option<DateTime<Utc>>,
    /// Customer pernah mengirim pesan.
    pub replied: bool,
    /// Sakelar utama balasan AI WhatsApp.
    pub ai_on: bool,
}
#[derive(Debug, Default, Deserialize)]
pub struct ThreadQuery {
    #[serde(default)]
    pub limit: i64,
}

async fn show(_: User, State(st): State<AppState>, Path(id): Path<i64>, Query(q): Query<ThreadQuery>) -> ApiResult<Json<ChatThread>> {
    // Gangguannya sudah disebut di daftar chat; yang tersimpan tetap bisa dibaca.
    let _ = sync(&st, false).await;
    Ok(Json(thread(&st, id, q.limit.clamp(MESSAGES, 1000)).await?))
}

async fn thread(st: &AppState, id: i64, limit: i64) -> ApiResult<ChatThread> {
    let chat: ChatRow = sqlx::query_as(sqlx::AssertSqlSafe(format!("select {}{FROM} where ch.id = $1", columns()))).bind(id).fetch_one(&st.db).await?;
    let messages = sqlx::query_as::<_, ChatMessage>("select m.id, m.by, m.text, coalesce(m.error, case when o.status = 'failed' then coalesce(o.error, 'Ditolak WhatsApp tanpa keterangan.') end) as error, o.status, coalesce(o.template_id is not null, false) as template, m.at,
            case when f.message_id is not null then jsonb_build_object('kind', f.kind, 'url', f.url, 'name', f.name) end as media
        from chat_messages m left join wa_outbox o on o.chat_message_id = m.id left join wa_media f on f.chat_message_id = m.id where m.chat_id = $1 order by m.id desc limit $2").bind(id).bind(limit + 1).fetch_all(&st.db);
    let at = sqlx::query_scalar::<_, Option<DateTime<Utc>>>("select customer_at from chats where id = $1").bind(id).fetch_one(&st.db);
    let customer = sqlx::query_as::<_, ChatCustomer>("select c.id, c.orders_count, c.total_spent, c.last_order_at, (select summary from orders o where o.customer_id = c.id and not o.cancelled order by o.ordered_at desc, o.id desc limit 1) as last_summary from customers c where c.id = $1").bind(chat.customer_id).fetch_optional(&st.db);
    let sent = sqlx::query_as::<_, ChatMessage>(sqlx::AssertSqlSafe(format!("select -id as id, 'crm' as by, body as text, case when status = 'failed' then error end as error, status, true as template, sent_at as at, null::jsonb as media from wa_messages where customer_id = $1 and {SHOWN}"))).bind(chat.customer_id).fetch_all(&st.db);
    let (mut messages, at, customer, sent, bot) = tokio::try_join!(messages, at, customer, sent, bot(&st.db))?;
    let more = messages.len() as i64 > limit;
    messages.truncate(limit as usize);
    messages.reverse();
    for m in messages.iter_mut().filter(|m| m.media.is_some()) {
        m.text = media::caption(&m.text).into();
    }
    let oldest = messages.first().map(|m| m.at);
    messages.extend(sent.into_iter().filter(|s| !more || oldest.is_some_and(|o| o <= s.at)));
    messages.sort_by_key(|m| m.at);
    let reply_until = at.map(|a| a + TimeDelta::hours(WINDOW_HOURS)).filter(|t| *t > Utc::now());
    Ok(ChatThread { chat, customer, messages, more, reply_until, replied: at.is_some(), ai_on: bot.on })
}

pub fn client(st: &AppState) -> ApiResult<&ChatGercep> {
    st.cfg.chat.as_ref().ok_or_else(|| AppError::bad("Kunci ChatGerCep belum dipasang di server."))
}
async fn remote(st: &AppState, id: i64) -> ApiResult<(i64, Option<DateTime<Utc>>, Option<DateTime<Utc>>)> {
    let (remote, at, paused): (Option<i64>, _, _) = sqlx::query_as("select remote_id, customer_at, paused_until from chats where id = $1").bind(id).fetch_one(&st.db).await?;
    Ok((remote.ok_or_else(|| AppError::conflict("Customer ini belum pernah membalas, jadi WhatsApp belum menerima balasan biasa."))?, at, paused))
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct ReplyInput {
    pub text: String,
}
async fn reply(User(me): User, State(st): State<AppState>, Path(id): Path<i64>, Json(input): Json<ReplyInput>) -> ApiResult<StatusCode> {
    let c = client(&st)?;
    let text = input.text.trim();
    if !(1..=4000).contains(&text.chars().count()) {
        return Err(AppError::field("text", "Tulis balasan, paling panjang 4.000 huruf."));
    }
    let (conversation, at, paused) = remote(&st, id).await?;
    if at.is_none_or(|a| a + TimeDelta::hours(WINDOW_HOURS) <= Utc::now()) {
        return Err(AppError::conflict("Sudah lebih dari 24 jam sejak customer terakhir chat, jadi WhatsApp tidak menerima balasan biasa."));
    }
    let queued = cg::reply(&st.http, c, conversation, text).await.map_err(|e| match e.code.as_str() {
        "network" | "shape" => AppError::bad("ChatGerCep tidak menjawab, jadi balasannya belum pasti terkirim. Lihat isi chat ini sebentar lagi sebelum mengirim ulang."),
        _ => e.into(),
    })?;
    tracing::info!("chat {id} dibalas oleh pengguna {}", me.id);
    // Balasan menimpa jeda yang sedang berjalan. Yang lebih lama (hasil "Ambil alih") dikembalikan.
    let until = paused.unwrap_or_default().max(Utc::now() + TimeDelta::minutes(AFTER_REPLY_MINUTES));
    let minutes = ((until - Utc::now()).num_seconds() + 59) / 60;
    if let Err(e) = cg::set_ai(&st.http, c, conversation, false, minutes.clamp(1, 10_080) as i32).await {
        tracing::warn!("menjeda AI di chat {id}: {}", e.text);
    }
    // Jawabannya "masuk antrean". Ditunggu sebentar supaya penolakan dari WhatsApp terlihat di sini, bukan hilang diam-diam.
    let mut failed = None;
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        match cg::delivery(&st.http, c, &queued).await {
            Ok((s, why)) if s == "gagal" => {
                failed = Some(why.unwrap_or_else(|| "Ditolak tanpa keterangan.".into()));
                break;
            }
            Ok((s, _)) if s == "antre" => {}
            Ok(_) => break,
            Err(_) => {}
        }
    }
    let _ = sync(&st, true).await;
    if let Some(why) = failed {
        sqlx::query("update chat_messages set error = $3 where id = (select id from chat_messages where chat_id = $1 and by = 'admin' and text = $2 order by id desc limit 1)").bind(id).bind(text).bind(&why).execute(&st.db).await?;
        return Err(AppError::bad(format!("Balasan tidak terkirim. {why}")));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct ChatAiInput {
    pub on: bool,
}
async fn switch(_: User, State(st): State<AppState>, Path(id): Path<i64>, Json(input): Json<ChatAiInput>) -> ApiResult<StatusCode> {
    let c = client(&st)?;
    let (conversation, ..) = remote(&st, id).await?;
    let now = cg::set_ai(&st.http, c, conversation, input.on, TAKE_OVER_MINUTES).await?;
    let (state, until) = ai(&now);
    sqlx::query("update chats set ai = $2, paused_until = $3 where id = $1").bind(id).bind(state).bind(until).execute(&st.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/chats", get(list))
        .route("/chat-ai", put(set_bot))
        .route("/chats/{id}", get(show))
        .route("/chats/{id}/reply", post(reply))
        .route("/chats/{id}/ai", put(switch))
}
