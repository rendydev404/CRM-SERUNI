//! Hitungan berat (Beranda, jumlah customer) disimpan di memori selama datanya belum berubah. Penandanya sequence `data_version`
//! yang dinaikkan trigger database (migrations/0014), jadi perubahan dari mana pun membatalkannya.
use crate::state::AppState;
use axum::body::Bytes;
use std::{collections::HashMap, sync::Mutex, time::{Duration, Instant}};

/// Batas akhir: sequence naik sesaat sebelum transaksinya selesai, jadi hitungan yang dibuat tepat di celah itu tidak boleh bertahan lama.
const TTL: Duration = Duration::from_secs(60);
const MAX: usize = 200;

#[derive(Default)]
pub struct Cache(Mutex<HashMap<String, (i64, Instant, Bytes)>>);

/// Ambil dari memori, atau hitung dengan `make` lalu simpan. Isinya JSON siap kirim.
pub async fn json<T: serde::Serialize, E: From<sqlx::Error>>(st: &AppState, key: String, make: impl Future<Output = Result<T, E>>) -> Result<Bytes, E> {
    let version: i64 = sqlx::query_scalar("select last_value from data_version").fetch_one(&st.db).await?;
    if let Some((v, at, body)) = st.cache.0.lock().unwrap().get(&key)
        && *v == version && at.elapsed() < TTL
    {
        return Ok(body.clone());
    }
    let body = Bytes::from(serde_json::to_vec(&make.await?).expect("JSON"));
    let mut map = st.cache.0.lock().unwrap();
    map.retain(|_, (v, at, _)| *v == version && at.elapsed() < TTL);
    if map.len() < MAX {
        map.insert(key, (version, Instant::now(), body.clone()));
    }
    Ok(body)
}
