//! Template pesan otomatis: disinkron dari SendWia, dan bisa ditambah, diubah, serta dihapus admin dari CRM.
use crate::{auth::{Admin, User}, config::SendWia, error::{ApiResult, AppError, Fields}, rules, sendwia::{self, Rejected}, state::AppState};
use axum::{Json, Router, extract::{Path, State}, http::StatusCode, routing::{get, post, put}};
use chrono::{DateTime, Utc};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Json as Jsonb};
use ts_rs::TS;

/// Data yang bisa mengisi {{1}}, {{2}}, … beserta contohnya. Contoh ikut dikirim ke Meta saat template diajukan.
pub const FIELDS: [(&str, &str); 10] = [
    ("nama", "Sari"), ("nama_lengkap", "Sari Lestari"), ("toko", "Shopee"), ("produk", "Brightening Serum"), ("no_pesanan", "2612270ABC"), ("total", "Rp 149.000"), ("kota", "Bandung"),
    ("kurir", "J&T Express"), ("resi", "JX0123456789"), ("lacak", "https://cekresi.com/?noresi=JX0123456789"),
];

#[derive(Debug, Clone, Serialize, sqlx::FromRow, TS)]
#[ts(export)]
pub struct WaTemplate {
    pub id: i64,
    pub sendwia_id: i64,
    pub name: String,
    pub language: String,
    pub category: String,
    pub body: String,
    pub footer: String,
    pub status: String,
    pub reason: Option<String>,
    pub sendable: bool,
    #[sqlx(json)]
    pub params: Vec<String>,
    pub updated_at: DateTime<Utc>,
}
impl WaTemplate {
    /// Alasan template ini belum bisa dipakai. None = siap.
    pub fn problem(&self) -> Option<&'static str> {
        if self.status != "APPROVED" {
            Some("Template ini belum disetujui Meta.")
        } else if !self.sendable {
            Some("Template ini memakai gambar atau tombol khusus, yang tidak didukung untuk pesan otomatis.")
        } else if placeholders(&self.body) != Some(self.params.len()) || self.params.iter().any(|p| !known(p)) {
            Some("Pilih isi untuk setiap penanda di template ini dulu.")
        } else {
            None
        }
    }
}
const COLS: &str = "id, sendwia_id, name, language, category, body, footer, status, reason, sendable, params, updated_at";
fn known(p: &str) -> bool {
    FIELDS.iter().any(|f| f.0 == p)
}
pub async fn find(db: &PgPool, id: i64) -> sqlx::Result<Option<WaTemplate>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("select {COLS} from wa_templates where id = $1"))).bind(id).fetch_optional(db).await
}

/// Nomor urut {{n}} terbesar di teks. None bila penomorannya bolong atau ada penanda yang bukan angka.
pub fn placeholders(body: &str) -> Option<usize> {
    let mut found = vec![];
    let mut rest = body;
    while let Some(i) = rest.find("{{") {
        let end = rest[i..].find("}}")? + i;
        found.push(rest[i + 2..end].trim().parse::<usize>().ok()?);
        rest = &rest[end + 2..];
    }
    found.sort_unstable();
    found.dedup();
    found.iter().enumerate().all(|(i, n)| *n == i + 1).then_some(found.len())
}
pub fn render(body: &str, vars: &[String]) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(i) = rest.find("{{") {
        let Some(end) = rest[i..].find("}}").map(|e| e + i) else { break };
        out.push_str(&rest[..i]);
        match rest[i + 2..end].trim().parse::<usize>().ok().and_then(|n| vars.get(n.wrapping_sub(1))) {
            Some(v) => out.push_str(v),
            None => out.push_str(&rest[i..end + 2]),
        }
        rest = &rest[end + 2..];
    }
    out + rest
}

/// Tebakan isi penanda dari contoh yang didaftarkan ke Meta. Kosong = admin yang memilih.
fn guess(position: usize, example: &str) -> &'static str {
    let e = example.trim();
    let digits = e.chars().filter(char::is_ascii_digit).count();
    let first = e.split(' ').next().unwrap_or_default();
    if e.contains('@') {
        ""
    } else if e.contains("://") && e.contains("lacak") {
        "lacak"
    } else if e.contains("://") {
        ""
    } else if ["JNE", "JNT", "J&T", "SICEPAT"].contains(&first.to_uppercase().as_str()) {
        "kurir"
    } else if digits >= 8 && e.len() >= 10 && e.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        "resi"
    } else if e.starts_with("Rp") {
        "total"
    } else if e.starts_with("INV") && digits >= 4 {
        "no_pesanan"
    } else if position == 0 && !e.is_empty() && e.chars().all(char::is_alphabetic) {
        "nama"
    } else {
        ""
    }
}

async fn upsert(db: &PgPool, t: &sendwia::Template, params: Option<&[String]>) -> sqlx::Result<WaTemplate> {
    // SendWia menulis penanda sebagai {{1}} atau {{var1}}.
    let body = t.body.as_deref().unwrap_or_default().replace("{{var", "{{");
    let examples = t.variables.clone().unwrap_or_default();
    let n = placeholders(&body).unwrap_or(0);
    let guessed: Vec<String> = (0..n).map(|i| guess(i, examples.get(i).and_then(|v| v.example.as_deref()).unwrap_or_default()).to_string()).collect();
    let needs_data = |v: &Value| v.to_string().contains("{{");
    let sendable = t.kind.as_deref().unwrap_or("text") == "text" && !needs_data(&t.header) && !needs_data(&t.buttons) && placeholders(&body).is_some();
    // Pilihan admin tidak ditimpa sinkronisasi, kecuali jumlah penandanya memang berubah.
    sqlx::query_as(sqlx::AssertSqlSafe(format!("insert into wa_templates as w (sendwia_id, name, language, category, body, footer, status, reason, sendable, params) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, coalesce($10, $11))
        on conflict (sendwia_id) do update set name = excluded.name, language = excluded.language, category = excluded.category, body = excluded.body, footer = excluded.footer, status = excluded.status, reason = excluded.reason, sendable = excluded.sendable,
            params = case when $10::jsonb is null and jsonb_array_length(w.params) = jsonb_array_length(excluded.params)
                then (select coalesce(jsonb_agg(coalesce(nullif(w.params ->> i, ''), excluded.params ->> i) order by i), '[]') from generate_series(0, jsonb_array_length(w.params) - 1) i) else excluded.params end, updated_at = now()
        returning {COLS}")))
        .bind(t.id).bind(t.meta_name.as_deref().unwrap_or(&t.name)).bind(t.language.as_deref().unwrap_or("id")).bind(t.category.as_deref().unwrap_or("MARKETING").to_uppercase())
        .bind(&body).bind(t.footer.as_deref().unwrap_or_default()).bind(t.status.as_deref().unwrap_or("PENDING").to_uppercase()).bind(&t.rejection_reason).bind(sendable)
        .bind(params.map(Jsonb)).bind(Jsonb(&guessed)).fetch_one(db).await
}

/// Samakan daftar di CRM dengan SendWia.
pub async fn sync(st: &AppState, sw: &SendWia) -> ApiResult<()> {
    let mut list = sendwia::templates(&st.http, sw).await?;
    // Yang masih ditinjau ditanyakan langsung ke Meta, supaya persetujuannya cepat terlihat.
    for t in list.iter_mut().filter(|t| t.status.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("PENDING"))).take(10) {
        if let Ok(new) = sendwia::template(&st.http, sw, t.id).await {
            *t = new;
        }
    }
    for t in &list {
        upsert(&st.db, t, None).await?;
    }
    // Daftar kosong lebih mungkin gangguan daripada semua template dihapus sekaligus.
    if !list.is_empty() {
        let ids: Vec<i64> = list.iter().map(|t| t.id).collect();
        sqlx::query("delete from wa_templates where sendwia_id <> all($1) and updated_at < now() - interval '1 minute'").bind(ids).execute(&st.db).await?;
    }
    rules::assign(&st.db).await?;
    Ok(())
}

fn account(st: &AppState) -> ApiResult<&SendWia> {
    st.cfg.wa.as_ref().ok_or_else(|| AppError::bad("API key SendWia belum dipasang di server."))
}
pub async fn all(db: &PgPool) -> sqlx::Result<Vec<WaTemplate>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("select {COLS} from wa_templates order by status <> 'APPROVED', name, id"))).fetch_all(db).await
}
async fn list(_: User, State(st): State<AppState>) -> ApiResult<Json<Vec<WaTemplate>>> {
    Ok(Json(all(&st.db).await?))
}
async fn refresh(_: Admin, State(st): State<AppState>) -> ApiResult<Json<Vec<WaTemplate>>> {
    sync(&st, account(&st)?).await?;
    Ok(Json(all(&st.db).await?))
}

#[derive(Debug, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WaTemplateInput {
    pub name: String,
    pub category: String,
    pub body: String,
    pub footer: String,
    pub params: Vec<String>,
}
impl WaTemplateInput {
    fn check(&mut self) -> ApiResult<()> {
        self.name = self.name.trim().to_string();
        self.body = self.body.trim().replace("\r\n", "\n");
        // {{ 1 }} ditulis {{1}}.
        self.body = render(&self.body, &(1..=30).map(|n| format!("{{{{{n}}}}}")).collect::<Vec<_>>());
        self.footer = self.footer.trim().to_string();
        let mut f = Fields::default();
        f.check((3..=60).contains(&self.name.len()) && self.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "name", "Nama 3 sampai 60 huruf kecil, angka, atau garis bawah, misalnya halo_customer.");
        f.check(["MARKETING", "UTILITY"].contains(&self.category.as_str()), "category", "Pilih kategorinya.");
        f.check((1..=1024).contains(&self.body.chars().count()), "body", "Isi teksnya, paling panjang 1.024 karakter.");
        f.check(!self.body.starts_with("{{") && !self.body.ends_with("}}"), "body", "Meta menolak teks yang diawali atau diakhiri penanda. Tambahkan kata sebelum atau sesudahnya.");
        f.check(self.footer.chars().count() <= 60 && !self.footer.contains("{{") && !self.footer.contains('\n'), "footer", "Teks bawah paling panjang 60 karakter, satu baris, tanpa penanda.");
        match placeholders(&self.body) {
            None => f.check(false, "body", "Penanda harus {{1}}, {{2}}, dan seterusnya tanpa ada yang terlewat."),
            Some(n) => f.check(n == self.params.len() && self.params.iter().all(|p| known(p)), "params", "Pilih isi untuk setiap penanda di teks."),
        }
        f.done()
    }
}

/// Ajukan template baru ke Meta lewat SendWia.
async fn submit(st: &AppState, t: &WaTemplateInput) -> ApiResult<WaTemplate> {
    let sw = account(st)?;
    let from = sendwia::account(&st.http, sw).await?;
    let examples: Vec<&str> = t.params.iter().filter_map(|p| FIELDS.iter().find(|f| f.0 == p).map(|f| f.1)).collect();
    let mut body = json!({
        "gateway": "official", "account": from, "name": t.name, "meta_name": t.name, "category": t.category, "language": "id",
        "body": t.body.replace("{{", "{{var"), "examples": examples,
    });
    if !t.footer.is_empty() {
        body["footer"] = json!(t.footer);
    }
    let j = sendwia::call(&st.http, sw, Method::POST, "/templates", Some(&body), None).await?;
    let id = j["data"]["id"].as_i64().ok_or_else(|| AppError::bad("SendWia tidak memberi nomor templatenya. Tekan \"Ambil dari SendWia\" untuk memeriksa."))?;
    let get = |k: &str| j["data"][k].as_str().map(String::from);
    let saved = sendwia::Template {
        id, name: t.name.clone(), meta_name: get("meta_name").or_else(|| Some(t.name.clone())), language: Some("id".into()), category: get("category").or_else(|| Some(t.category.clone())),
        status: get("status"), rejection_reason: get("rejection_reason"), kind: None, body: Some(t.body.clone()), footer: Some(t.footer.clone()), header: Value::Null, buttons: Value::Null, variables: None,
    };
    Ok(upsert(&st.db, &saved, Some(&t.params)).await?)
}

async fn create(_: Admin, State(st): State<AppState>, Json(mut t): Json<WaTemplateInput>) -> ApiResult<Json<WaTemplate>> {
    t.check()?;
    if sqlx::query_scalar("select exists(select 1 from wa_templates where name = $1)").bind(&t.name).fetch_one(&st.db).await? {
        return Err(AppError::field("name", "Nama ini sudah dipakai template lain."));
    }
    Ok(Json(submit(&st, &t).await?))
}

/// halo → halo_v2, halo_v2 → halo_v3, dan seterusnya: nama pertama yang belum dipakai.
fn next_name(name: &str, taken: &[String]) -> String {
    let base = name.rsplit_once("_v").filter(|(b, n)| !b.is_empty() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(name, |(b, _)| b);
    (2..).map(|n| format!("{base}_v{n}")).find(|n| !taken.contains(n)).unwrap_or_default()
}

/// Isi penanda disimpan langsung. Teks yang sudah diajukan dikunci Meta, jadi teks yang berubah diajukan sebagai versi baru dan yang lama tetap ada.
async fn update(_: Admin, State(st): State<AppState>, Path(id): Path<i64>, Json(mut t): Json<WaTemplateInput>) -> ApiResult<Json<WaTemplate>> {
    let old = find(&st.db, id).await?.ok_or(AppError::NotFound)?;
    t.name = old.name.clone();
    if t.body.trim().replace("\r\n", "\n") == old.body && t.footer.trim() == old.footer && t.category == old.category {
        if placeholders(&old.body) != Some(t.params.len()) || t.params.iter().any(|p| !p.is_empty() && !known(p)) || t.params.iter().any(|p| p.is_empty()) && !rules::users(&st.db, id).await?.is_empty() {
            return Err(AppError::field("params", "Pilih isi untuk setiap penanda di teks."));
        }
        sqlx::query("update wa_templates set params = $2 where id = $1").bind(id).bind(Jsonb(&t.params)).execute(&st.db).await?;
        return Ok(Json(find(&st.db, id).await?.ok_or(AppError::NotFound)?));
    }
    let taken: Vec<String> = sqlx::query_scalar("select name from wa_templates").fetch_all(&st.db).await?;
    t.name = next_name(&old.name, &taken);
    t.check()?;
    Ok(Json(submit(&st, &t).await?))
}

/// Dihapus juga di SendWia dan Meta.
async fn remove(_: Admin, State(st): State<AppState>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let t = find(&st.db, id).await?.ok_or(AppError::NotFound)?;
    if !rules::users(&st.db, id).await?.is_empty() {
        return Err(AppError::conflict("Template ini sedang dipakai pesan otomatis. Pilih template lain dulu di menu Otomasi WhatsApp, baru hapus yang ini."));
    }
    match sendwia::call(&st.http, account(&st)?, Method::DELETE, &format!("/templates/{}", t.sendwia_id), None, None).await {
        Ok(_) => {}
        Err(Rejected { status: 404, .. }) => {}
        Err(e) => return Err(e.into()),
    }
    sqlx::query("delete from wa_templates where id = $1").bind(id).execute(&st.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/wa/templates", get(list).post(create))
        .route("/wa/templates/sync", post(refresh))
        .route("/wa/templates/{id}", put(update).delete(remove))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn penanda_template() {
        assert_eq!(placeholders("Halo {{1}}, pesanan {{2}} ya {{1}}"), Some(2));
        assert_eq!(placeholders("Halo"), Some(0));
        for bad in ["{{2}}", "{{nama}}", "{{1", "{{1}} {{3}}"] {
            assert_eq!(placeholders(bad), None, "{bad}");
        }
        assert_eq!(render("Halo {{1}}, {{ 2 }}!", &["Sari".into(), "{{1}}".into()]), "Halo Sari, {{1}}!");
    }
    #[test]
    fn tebakan_isi_dan_nama_versi() {
        let ex = ["Rina", "INV-20261221-0012", "Rp 149.000", "JNE REG", "rina@gmail.com", "https://seruniofficial.com/lacak"];
        assert_eq!(ex.iter().enumerate().map(|(i, e)| guess(i, e)).collect::<Vec<_>>(), ["nama", "no_pesanan", "total", "kurir", "", "lacak"]);
        assert_eq!([guess(3, "JP1234567890"), guess(2, "Serum Brightening 30ml"), guess(4, "https://seruniofficial.com/member")], ["resi", "", ""]);
        assert_eq!(next_name("halo", &["halo".into()]), "halo_v2");
        assert_eq!(next_name("halo_v2", &["halo".into(), "halo_v2".into(), "halo_v3".into()]), "halo_v4");
        assert_eq!(next_name("_v2", &[]), "_v2_v2");
    }
}
