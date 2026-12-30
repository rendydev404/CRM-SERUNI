//! Kontak tersimpan dan aturan AI per orang: ikut aturan umum, selalu dibalas, atau jangan dibalas. Disimpan di ChatGerCep,
//! karena mesin itulah yang memutuskan membalas atau tidak.
use crate::{auth::{Admin, User}, chat::client, chatgercep::{self as cg, Contact}, error::{ApiResult, AppError}, phone, state::AppState};
use axum::{Json, Router, extract::{Query, State}, http::StatusCode, routing::{get, post, put}};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

const PER_PAGE: i64 = 50;
/// Batas sekali simpan. Berkas kontak yang lebih besar dikirim browser bertahap.
const MAX: usize = 2000;
const RULES: [(&str, &str); 3] = [("default", "umum"), ("always", "balas"), ("never", "diam")];
/// Aturan ChatGerCep dalam istilah di sini.
pub fn rule(remote: &str) -> &'static str {
    RULES.iter().find(|r| r.1 == remote).map_or("default", |r| r.0)
}
fn remote(rule: &str) -> Option<&'static str> {
    RULES.iter().find(|r| r.0 == rule).map(|r| r.1)
}

#[derive(Debug, Default, Deserialize)]
pub struct ContactQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub rule: String,
    #[serde(default)]
    pub offset: i64,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ContactRow {
    pub phone: String,
    /// Nama yang disimpan, atau nama di data customer, atau kosong.
    pub name: String,
    /// "default" (ikut aturan umum) | "always" (selalu dibalas AI) | "never" (jangan dibalas AI)
    pub rule: String,
    pub chat_id: Option<i64>,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ContactPage {
    pub connected: bool,
    /// Sakelar umum: AI tidak membalas kontak tersimpan.
    pub silent: bool,
    pub all: i64,
    pub default: i64,
    pub always: i64,
    pub never: i64,
    pub rows: Vec<ContactRow>,
    /// Urutan baris berikutnya. null = sudah habis.
    pub next: Option<i64>,
    /// Lawan chat yang menurut AI bukan pembeli dan belum punya aturan.
    pub suggestions: Vec<ContactRow>,
    /// Nomor lain yang kontak HP-nya bisa diambil.
    pub source: Option<String>,
}

async fn list(_: User, State(st): State<AppState>, Query(q): Query<ContactQuery>) -> ApiResult<Json<ContactPage>> {
    let Some(c) = &st.cfg.chat else {
        return Ok(Json(ContactPage { connected: false, silent: false, all: 0, default: 0, always: 0, never: 0, rows: vec![], next: None, suggestions: vec![], source: None }));
    };
    let d = cg::contacts(&st.http, c, q.q.trim(), remote(&q.rule).unwrap_or_default(), q.offset.max(0), PER_PAGE).await?;
    // Nama dan chat untuk semua baris diambil sekali jalan.
    let keys: Vec<String> = d.data.iter().chain(&d.saran).filter_map(|r| phone::key(&r.telepon)).collect();
    let known: HashMap<String, (Option<String>, Option<i64>)> = sqlx::query_as::<_, (String, Option<String>, Option<i64>)>("select k.key, coalesce(nullif(c.name, 'Customer'), nullif(h.name, '')), h.id
        from unnest($1::text[]) k (key) left join customers c on c.phone_key = k.key left join chats h on h.phone_key = k.key and h.sort_at is not null").bind(keys).fetch_all(&st.db).await?.into_iter().map(|r| (r.0, (r.1, r.2))).collect();
    let row = |r: Contact| {
        let found = phone::key(&r.telepon).and_then(|k| known.get(&k));
        ContactRow { name: r.nama.filter(|n| !n.is_empty()).or_else(|| found.and_then(|f| f.0.clone())).unwrap_or_default(), rule: rule(&r.aturan).into(), chat_id: found.and_then(|f| f.1), phone: r.telepon }
    };
    let n = d.jumlah;
    Ok(Json(ContactPage {
        connected: true, silent: d.abaikan_kontak, all: n.umum + n.balas + n.diam, default: n.umum, always: n.balas, never: n.diam,
        rows: d.data.into_iter().map(row).collect(), next: d.berikutnya, suggestions: d.saran.into_iter().map(row).collect(), source: d.hp.map(|h| h.label),
    }))
}

/// Salinan di daftar chat disamakan saat itu juga, tanpa menunggu pengambilan berikutnya.
async fn reflect(st: &AppState, phones: Option<&[String]>, silent: bool) -> ApiResult<()> {
    sqlx::query("update chats set ai_silent = coalesce(contact_rule = 'never' or contact_rule = 'default' and $1, false)
        where ($2::text[] is null or phone_key = any($2)) and ai_silent is distinct from coalesce(contact_rule = 'never' or contact_rule = 'default' and $1, false)").bind(silent).bind(phones).execute(&st.db).await?;
    st.tell("chat");
    Ok(())
}

#[derive(Debug, Deserialize, TS)]
#[ts(export, optional_fields)]
pub struct ContactInput {
    pub phone: String,
    pub name: Option<String>,
    /// Tidak dikirim = aturan yang sudah ada dipertahankan.
    pub rule: Option<String>,
}
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct ContactsInput {
    pub contacts: Vec<ContactInput>,
}
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ContactsSaved {
    pub saved: i64,
    /// Bukan nomor WhatsApp yang wajar.
    pub skipped: i64,
}
async fn save(User(me): User, State(st): State<AppState>, Json(input): Json<ContactsInput>) -> ApiResult<Json<ContactsSaved>> {
    let c = client(&st)?;
    if input.contacts.is_empty() || input.contacts.len() > MAX {
        return Err(AppError::bad("Tidak ada kontak yang bisa disimpan."));
    }
    let total = input.contacts.len();
    let mut rows: Vec<(String, String, String, Option<String>)> = vec![];
    for i in input.contacts {
        if i.rule.as_deref().is_some_and(|r| remote(r).is_none()) {
            return Err(AppError::field("rule", "Pilih aturannya."));
        }
        let (Some(to), Some(key)) = (phone::whatsapp(&i.phone), phone::key(&i.phone)) else { continue };
        rows.push((key, to, i.name.unwrap_or_default().trim().chars().take(120).collect(), i.rule));
    }
    if rows.is_empty() {
        return Err(AppError::field("phone", "Nomor WhatsApp-nya belum benar. Contoh: 0812 3456 7890."));
    }
    let saved = cg::save_contacts(&st.http, c, rows.iter().map(|r| (r.1.as_str(), r.2.as_str(), r.3.as_deref().and_then(remote)))).await?;
    let silent = cg::contacts(&st.http, c, "", "", 0, 1).await?.abaikan_kontak;
    let keys: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    sqlx::query("update chats h set contact_name = coalesce(nullif(t.name, ''), h.contact_name, ''), contact_rule = coalesce(t.rule, h.contact_rule, 'default') from unnest($1::text[], $2::text[], $3::text[]) t (key, name, rule) where h.phone_key = t.key")
        .bind(&keys).bind(rows.iter().map(|r| r.2.clone()).collect::<Vec<_>>()).bind(rows.iter().map(|r| r.3.clone()).collect::<Vec<_>>()).execute(&st.db).await?;
    reflect(&st, Some(&keys), silent).await?;
    tracing::info!("{saved} kontak disimpan oleh pengguna {}", me.id);
    Ok(Json(ContactsSaved { saved, skipped: (total - rows.len()) as i64 }))
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct ContactPhones {
    pub phones: Vec<String>,
}
async fn remove(User(me): User, State(st): State<AppState>, Json(input): Json<ContactPhones>) -> ApiResult<StatusCode> {
    let c = client(&st)?;
    let to: Vec<String> = input.phones.iter().filter_map(|p| phone::whatsapp(p)).collect();
    if to.is_empty() || to.len() > MAX {
        return Err(AppError::bad("Pilih kontak yang dihapus."));
    }
    cg::delete_contacts(&st.http, c, &to).await?;
    let keys: Vec<String> = to.iter().filter_map(|p| phone::key(p)).collect();
    sqlx::query("update chats set contact_name = null, contact_rule = null, ai_silent = false where phone_key = any($1)").bind(&keys).execute(&st.db).await?;
    st.tell("chat");
    tracing::info!("{} kontak dihapus oleh pengguna {}", to.len(), me.id);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct ContactSwitch {
    pub silent: bool,
}
async fn switch(Admin(me): Admin, State(st): State<AppState>, Json(input): Json<ContactSwitch>) -> ApiResult<StatusCode> {
    cg::set_contacts_silent(&st.http, client(&st)?, input.silent).await?;
    reflect(&st, None, input.silent).await?;
    tracing::info!("AI tidak membalas kontak tersimpan: {} oleh pengguna {}", input.silent, me.id);
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ContactsPulled {
    pub count: i64,
}
async fn pull(_: Admin, State(st): State<AppState>) -> ApiResult<Json<ContactsPulled>> {
    let count = cg::pull_contacts(&st.http, client(&st)?).await?;
    // Banyak orang sekaligus: nama dan aturannya disalin ke daftar chat per 200 kontak.
    let (mut offset, mut silent) = (0, false);
    loop {
        let page = cg::contacts(&st.http, client(&st)?, "", "", offset, 200).await?;
        silent |= page.abaikan_kontak;
        let (mut keys, mut names, mut rules) = (vec![], vec![], vec![]);
        for r in page.data {
            if let Some(k) = phone::key(&r.telepon) {
                (keys.push(k), names.push(r.nama.unwrap_or_default()), rules.push(rule(&r.aturan)));
            }
        }
        sqlx::query("update chats h set contact_name = t.name, contact_rule = t.rule from unnest($1::text[], $2::text[], $3::text[]) t (key, name, rule) where h.phone_key = t.key and (h.contact_name, h.contact_rule) is distinct from (t.name, t.rule)")
            .bind(keys).bind(names).bind(rules).execute(&st.db).await?;
        match page.berikutnya {
            Some(next) if next > offset => offset = next,
            _ => break,
        }
    }
    reflect(&st, None, silent).await?;
    Ok(Json(ContactsPulled { count }))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/contacts", get(list).put(save))
        .route("/contacts/delete", post(remove))
        .route("/contacts/switch", put(switch))
        .route("/contacts/pull", post(pull))
}
