//! Chat toko dari ujung ke ujung, dengan Shopee dan AI tiruan di komputer ini.
use axum::{Json, Router, extract::{Query, State}, http::HeaderMap, routing::{get, post}};
use crm::{config::{Ai, Config, Market, ShopeeApp, TiktokApp}, market::sync::{ACK, Memory, round}, state::AppState};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{collections::{HashMap, VecDeque}, sync::{Arc, Mutex}};

#[derive(Default)]
struct World {
    /// (percakapan, id pesan, dari pembeli, sumber, teks, detik)
    messages: Vec<(u64, u64, bool, &'static str, String, i64)>,
    price: i64,
    sent: Vec<String>,
    /// Jawaban AI berurutan. Pemeriksa kedua selalu setuju kecuali `strict`.
    answers: VecDeque<Value>,
    asked: Vec<String>,
    strict: bool,
    down: bool,
    calls: usize,
    /// Hasil baca foto, berurutan. Kosong: AI gagal membaca.
    photos: VecDeque<Value>,
    /// Dijalankan saat AI ditanya: mengubah harga atau menyelipkan balasan admin.
    during: Option<fn(&mut World)>,
}
type W = Arc<Mutex<World>>;
const NOW: fn() -> i64 = || chrono::Utc::now().timestamp();

async fn conversations(State(w): State<W>) -> Json<Value> {
    let w = w.lock().unwrap();
    let mut last: HashMap<u64, &(u64, u64, bool, &str, String, i64)> = HashMap::new();
    // Percakapan 50 ke atas sudah terlalu lama untuk masuk daftar.
    for m in w.messages.iter().filter(|m| m.0 < 50) { last.insert(m.0, m); }
    let list: Vec<Value> = last.values().map(|m| json!({"conversation_id": m.0.to_string(), "to_id": m.0 + 9000, "to_name": format!("pembeli{}", m.0), "latest_message_id": m.1.to_string(), "last_message_timestamp": m.5 * 1_000_000_000})).collect();
    Json(json!({"error": "", "response": {"conversations": list, "page_result": {"more": false}}}))
}
async fn messages(State(w): State<W>, Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    // Isi obrolan robot, diminta lewat nomor pesannya. Urutannya terbaru dulu seperti Shopee.
    if q.contains_key("message_id_list") {
        assert_eq!(q["message_id_list"], "[901,902,903]");
        let m = |i: &str, from: u64, kind: &str, source: &str, content: Value, at: i64| json!({"message_id": i, "from_id": from, "message_type": kind, "source": source, "content": content, "created_timestamp": at});
        let buyer = q["conversation_id"].parse::<u64>().unwrap() + 9000;
        return Json(json!({"error": "", "response": {"messages": [m("903", 1, "faq_liveagent_prompt", "chatbot", json!({}), 30), m("902", 1, "extended_markdown", "chatbot", json!({"text": "Aman, bila iritasi hentikan"}), 20), m("901", buyer, "text", "android", json!({"text": "ini aman buat kulit kering kak?"}), 10)]}}));
    }
    let id: u64 = q["conversation_id"].parse().unwrap();
    let list: Vec<Value> = w.lock().unwrap().messages.iter().filter(|m| m.0 == id).map(|m| {
        if m.4 == "ROBOT" {
            return json!({"message_id": m.1.to_string(), "from_id": id + 9000, "message_type": "bundle_message", "source": "server", "content": {"messages": ["901", "902", "903"]}, "created_timestamp": m.5});
        }
        // Teks berupa alamat berarti pesan foto.
        let photo = m.4.starts_with("http");
        json!({"message_id": m.1.to_string(), "from_id": if m.2 { id + 9000 } else { 1 }, "message_type": if photo { "image" } else { "text" }, "source": m.3, "content": if photo { json!({"url": m.4}) } else { json!({"text": m.4}) }, "created_timestamp": m.5})
    }).collect();
    Json(json!({"error": "", "response": {"messages": list}}))
}
async fn send(State(w): State<W>, Json(b): Json<Value>) -> Json<Value> {
    let mut w = w.lock().unwrap();
    let (text, id) = (b["content"]["text"].as_str().unwrap().to_string(), 500 + w.sent.len() as u64);
    w.sent.push(text.clone());
    w.messages.push((b["to_id"].as_u64().unwrap() - 9000, id, false, "openapi", text, NOW()));
    Json(json!({"error": "", "response": {"message_id": id.to_string()}}))
}
async fn item_list() -> Json<Value> {
    Json(json!({"error": "", "response": {"item": [{"item_id": 11, "update_time": 1}, {"item_id": 12, "update_time": 1}], "has_next_page": false}}))
}
async fn items(State(w): State<W>, Query(q): Query<HashMap<String, String>>) -> Json<Value> {
    let price = w.lock().unwrap().price;
    let all = [(11, "Seruni - Exclusive Day Cream - Membantu Mencerahkan", price, 8), (12, "Seruni - Whitening Cream With Retinol - Untuk Membantu", 64_000, 3)];
    let list: Vec<Value> = all.iter().filter(|i| q["item_id_list"].split(',').any(|x| x == i.0.to_string())).map(|i| json!({"item_id": i.0, "item_name": i.1, "description": "Pakai pagi hari.", "item_status": "NORMAL", "update_time": 1, "price_info": [{"current_price": i.2}], "stock_info_v2": {"summary_info": {"total_available_stock": i.3}}})).collect();
    Json(json!({"error": "", "response": {"item_list": list}}))
}
async fn ai(State(w): State<W>, headers: HeaderMap, Json(b): Json<Value>) -> Json<Value> {
    assert_eq!(headers["authorization"], "Bearer kunci");
    let mut w = w.lock().unwrap();
    w.calls += 1;
    if w.down { return Json(json!({"error": {"message": "locked"}})); }
    let system = b["messages"][0]["content"].as_str().unwrap();
    if let Some(parts) = b["messages"][1]["content"].as_array() {
        assert_eq!(parts[1]["image_url"]["url"], "data:image/png;base64,Zm90bw==");
        let content = w.photos.pop_front().map(|p| p.to_string()).unwrap_or_default();
        return Json(json!({"choices": [{"message": {"content": content}}]}));
    }
    let answer = if system.contains("pemeriksa balasan") {
        json!({"benar": !w.strict, "masalah": "Tidak ada di data."})
    } else {
        w.asked.push(b["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().to_string());
        if let Some(f) = w.during.take() { f(&mut w); }
        w.answers.pop_front().expect("AI ditanya lebih sering dari yang disangka")
    };
    Json(json!({"choices": [{"message": {"content": format!("```json\n{answer}\n```")}}], "usage": {"total_tokens": 10}}))
}
async fn setup(pool: &PgPool, mode: &str) -> (AppState, W) {
    let w: W = Arc::new(Mutex::new(World { price: 57_203, ..Default::default() }));
    let app = Router::new().route("/api/v2/sellerchat/get_conversation_list", get(conversations)).route("/api/v2/sellerchat/get_message", get(messages)).route("/api/v2/sellerchat/send_message", post(send))
        .route("/api/v2/product/get_item_list", get(item_list)).route("/api/v2/product/get_item_base_info", get(items)).route("/v1/chat/completions", post(ai))
        .route("/foto", get(|| async { ([("content-type", "image/png")], "foto") }))
        .route("/customer_service/202309/conversations", get(|| async { Json(json!({"code": 105005, "message": "Access denied"})) })).with_state(w.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let mut cfg = Config::for_test();
    cfg.market = Some(Market { erp_key: "erp".into(), shopee: Some(ShopeeApp { base: base.clone(), id: "7".into(), key: "k".into() }), tiktok: vec![(1, TiktokApp { base: base.clone(), key: "a".into(), secret: "b".into() })] });
    cfg.ai = Some(Ai { base: format!("{base}/v1"), key: "kunci".into(), models: vec!["ringan".into()] });
    sqlx::raw_sql("create schema erp; create table erp.crm_toko as select 1 as id, 'shopee' as platform, 'Toko' as name, '77' as external_id, '' as cipher, 1 as app_slot, 'token' as access_token, 9999999999 as token_expires_at union all select 2, 'tiktok', 'Tik', '78', 'c', 1, 'token', 9999999999;
        create table erp.marketplace_products (shop_id int, item_id text, name text, variant text, price numeric, stock int, status text); insert into erp.marketplace_products values (2, 'T1', 'Seruni - Exclusive Day Cream - Membantu Mencerahkan', '', 60000, 5, 'ACTIVATE')").execute(pool).await.unwrap();
    let mut st = AppState::for_test(pool.clone(), cfg).await;
    st.erp = Some(PgPool::connect_with(pool.connect_options().as_ref().clone().options([("search_path", "erp")])).await.unwrap());
    sqlx::query("update settings set value = jsonb_build_object('shopee', $1::text, 'shopee_since', now() - interval '1 hour') where key = 'shop_ai'").bind(mode).execute(pool).await.unwrap();
    (st, w)
}
fn buyer(w: &W, chat: u64, id: u64, text: &str) {
    w.lock().unwrap().messages.push((chat, id, true, "android", text.into(), NOW() - 60));
}
fn says(text: &str, products: &[&str]) -> Value {
    json!({"aksi": "balas", "balasan": text, "produk": products, "alasan": ""})
}
async fn actions(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("select action from ai_replies order by id").fetch_all(pool).await.unwrap()
}

#[sqlx::test]
async fn dijawab_sekali_dan_harga_mengikuti_toko(pool: PgPool) {
    let (st, w) = setup(&pool, "auto").await;
    let mut m = Memory::default();
    buyer(&w, 1, 100, "Day cream berapa?");
    // Harga berubah tepat saat AI sedang menulis: jawaban lama dibuang, dan AI menulis ulang dengan harga baru.
    w.lock().unwrap().during = Some(|w| w.price = 49_900);
    w.lock().unwrap().answers = [says("Rp57.203 ya bunda🥰", &["P1"]), says("Rp49.900 ya bunda🥰", &["P1"])].into();
    round(&st, &mut m).await.unwrap();
    assert_eq!(w.lock().unwrap().sent, ["Rp49.900 ya bunda🥰"]);
    assert_eq!(sqlx::query_scalar::<_, i64>("select price from shop_products where item_id = '11'").fetch_one(&pool).await.unwrap(), 49_900);
    assert!(w.lock().unwrap().asked[0].contains("Day cream berapa?") && w.lock().unwrap().asked[1].contains("Rp49.900"));
    // Putaran berikutnya tidak membalas dua kali, dan balasannya tercatat sebagai AI.
    round(&st, &mut m).await.unwrap();
    assert_eq!(w.lock().unwrap().sent.len(), 1);
    assert_eq!(sqlx::query_as::<_, (String, i64)>("select last_by, (select count(*) from shop_messages) from shop_chats").fetch_one(&pool).await.unwrap(), ("ai".into(), 2));
    // TikTok: izin belum ada, tetapi produknya sudah dikenal lengkap dengan deskripsi dari Shopee.
    assert!(st.market.lock().unwrap().as_ref().unwrap().1["tiktok"].contains("Izin"));
    assert_eq!(sqlx::query_as::<_, (i64, String)>("select price, description from shop_products where channel = 'tiktok'").fetch_one(&pool).await.unwrap(), (60_000, "Pakai pagi hari.".into()));
}

#[sqlx::test]
async fn harga_ngawur_ditulis_ulang_lalu_dioper(pool: PgPool) {
    let (st, w) = setup(&pool, "auto").await;
    let mut m = Memory::default();
    buyer(&w, 1, 100, "retinol aman buat bumil?");
    w.lock().unwrap().answers = vec![says("Aman bunda🥰", &["P2"]); 3].into();
    round(&st, &mut m).await.unwrap();
    // Tidak pernah bilang aman. Pembeli hanya diberi tahu bahwa tim akan membalas, satu kali.
    assert_eq!(w.lock().unwrap().sent, [ACK]);
    assert!(w.lock().unwrap().asked[1].contains("TIDAK boleh untuk ibu hamil"));
    assert_eq!(actions(&pool).await, ["handoff", "sent"]);
    buyer(&w, 1, 101, "halo?");
    round(&st, &mut m).await.unwrap();
    assert_eq!(w.lock().unwrap().sent.len(), 1);
    let (why, waiting): (String, i64) = sqlx::query_as("select handoff, (select count(*) from shop_chats where handoff is not null) from shop_chats").fetch_one(&pool).await.unwrap();
    assert!(why.contains("ibu hamil") && waiting == 1);
    // Komplain tidak pernah sampai ke AI.
    buyer(&w, 2, 200, "barangnya bocor, mau refund");
    round(&st, &mut m).await.unwrap();
    assert_eq!(w.lock().unwrap().asked.len(), 3);
    assert_eq!(w.lock().unwrap().sent.len(), 2);
}

#[sqlx::test]
async fn admin_menyela_dan_antrean_lama(pool: PgPool) {
    let (st, w) = setup(&pool, "auto").await;
    let mut m = Memory::default();
    // Balasan otomatis Shopee tidak dihitung sebagai jawaban. Admin membalas selagi AI menulis: AI batal.
    buyer(&w, 1, 100, "ready kak?");
    w.lock().unwrap().messages.push((1, 101, false, "server", "Di luar jam operasional".into(), NOW() - 59));
    w.lock().unwrap().during = Some(|w| w.messages.push((1, 102, false, "new_webchat", "ready bunda🥰".into(), NOW())));
    w.lock().unwrap().answers = [says("ready ya bunda🥰", &["P1"])].into();
    // Pertanyaan sebelum AI dinyalakan tidak ikut dibalas.
    w.lock().unwrap().messages.push((3, 300, true, "android", "lama".into(), NOW() - 7200));
    round(&st, &mut m).await.unwrap();
    assert!(w.lock().unwrap().sent.is_empty());
    assert_eq!(actions(&pool).await, ["stale"]);
    // Setelah admin membalas, AI diam di chat itu.
    buyer(&w, 1, 103, "makasih, kalau malam pakai apa?");
    round(&st, &mut m).await.unwrap();
    assert!(w.lock().unwrap().sent.is_empty());
}

#[sqlx::test]
async fn draf_tidak_pernah_terkirim(pool: PgPool) {
    let (st, w) = setup(&pool, "draft").await;
    let mut m = Memory::default();
    buyer(&w, 1, 100, "ready kak?");
    w.lock().unwrap().answers = [says("ready ya bunda🥰", &["P1"])].into();
    round(&st, &mut m).await.unwrap();
    buyer(&w, 2, 200, "mau refund");
    round(&st, &mut m).await.unwrap();
    assert!(w.lock().unwrap().sent.is_empty());
    assert_eq!(actions(&pool).await, ["draft", "handoff"]);
    sqlx::query("update settings set value = value || '{\"shopee\": \"off\"}' where key = 'shop_ai'").execute(&pool).await.unwrap();
    buyer(&w, 4, 400, "halo");
    round(&st, &mut m).await.unwrap();
    assert_eq!(actions(&pool).await.len(), 2);
    // Pemeriksa kedua menolak terus: dioper, bukan dikirim.
    sqlx::query("update settings set value = value || '{\"shopee\": \"auto\"}' where key = 'shop_ai'").execute(&pool).await.unwrap();
    { let mut w = w.lock().unwrap(); w.strict = true; w.answers = vec![says("Mengandung emas bunda🥰", &[]); 3].into(); }
    round(&st, &mut m).await.unwrap();
    assert_eq!(w.lock().unwrap().sent, [ACK]);
}

#[sqlx::test]
async fn ai_gangguan_tidak_dicecar(pool: PgPool) {
    let (st, w) = setup(&pool, "auto").await;
    let mut m = Memory::default();
    w.lock().unwrap().down = true;
    buyer(&w, 1, 100, "ready kak?");
    for _ in 0..3 { round(&st, &mut m).await.unwrap(); }
    assert_eq!(w.lock().unwrap().calls, 1);
    assert!(st.market.lock().unwrap().as_ref().unwrap().1["shopee"].contains("AI belum bisa menjawab"));
    // Yang sudah menunggu lebih dari 5 menit dioper ke tim, dan pembelinya dikabari. Tanpa bertanya ke AI lagi.
    w.lock().unwrap().messages.push((2, 200, true, "android", "halo?".into(), NOW() - 400));
    for _ in 0..2 { round(&st, &mut m).await.unwrap(); }
    { let w = w.lock().unwrap(); assert_eq!((w.calls, w.sent.clone()), (1, vec![ACK.to_string()])); }
    assert_eq!(sqlx::query_scalar::<_, String>("select handoff from shop_chats where handoff is not null").fetch_all(&pool).await.unwrap(), ["AI sedang tidak bisa dipakai"]);
    w.lock().unwrap().sent.clear();
    // Pulih: chat yang tadi tetap dijawab, sekali.
    { let mut w = w.lock().unwrap(); w.down = false; w.answers = [says("ready ya bunda🥰", &["P1"])].into(); }
    round(&st, &mut Memory::default()).await.unwrap();
    assert_eq!(w.lock().unwrap().sent, ["ready ya bunda🥰"]);
}

#[sqlx::test]
async fn deskripsi_tiktok_mengikuti_shopee(pool: PgPool) {
    use crm::market::{shopee::Item, sync::{describe, save_items}};
    let item = |id: &str, name: &str, description: &str| Item { id: id.into(), name: name.into(), description: description.into(), original: 0, price: 1, stock: 1, models: vec![], url: String::new(), image: String::new(), active: true, updated: 1 };
    async fn tiktok(pool: &PgPool) -> (Option<String>, String) {
        describe(&mut *pool.acquire().await.unwrap()).await.unwrap();
        sqlx::query_as("select twin, description from shop_products where channel = 'tiktok'").fetch_one(pool).await.unwrap()
    }
    sqlx::query("insert into shop_products (channel, item_id, shop_id, name) values ('tiktok', 'T', 2, 'Seruni Day Cream Brightening')").execute(&pool).await.unwrap();
    assert_eq!(tiktok(&pool).await, (Some(String::new()), String::new()));
    // Produk Shopee yang mirip baru muncul, lalu deskripsinya diganti.
    save_items(&pool, 1, &[item("A", "Seruni Day Cream", "Lama")]).await.unwrap();
    assert_eq!(tiktok(&pool).await, (Some("A".into()), "Lama".into()));
    save_items(&pool, 1, &[item("A", "Seruni Day Cream", "Baru")]).await.unwrap();
    assert_eq!(sqlx::query_scalar::<_, Option<String>>("select twin from shop_products where channel = 'tiktok'").fetch_one(&pool).await.unwrap().as_deref(), Some("A"));
    assert_eq!(tiktok(&pool).await.1, "Baru");
    // Ada yang lebih mirip, lalu namanya berganti sama sekali.
    save_items(&pool, 1, &[item("B", "Seruni Day Cream Brightening", "Tepat")]).await.unwrap();
    assert_eq!(tiktok(&pool).await, (Some("B".into()), "Tepat".into()));
    save_items(&pool, 1, &[item("B", "Sabun Mandi", "Lain"), item("A", "Paket Hemat", "Lain")]).await.unwrap();
    assert_eq!(tiktok(&pool).await, (Some(String::new()), String::new()));
}

#[sqlx::test]
async fn konteks_bersih_dan_belajar_dari_admin(pool: PgPool) {
    use crm::market::sync::{Target, context};
    sqlx::raw_sql("insert into shop_chats (channel, shop_id, remote_id, buyer_id, name, last_at) values ('shopee', 1, 'a', '1', 'satu', now()), ('shopee', 1, 'b', '2', 'dua', now());
        insert into shop_messages (chat_id, remote_id, by, kind, text, at) select (select id from shop_chats where remote_id = c), r, b, k, t, now() - ago::interval from (values
            ('a', '1', 'customer', 'text', 'serum dark spot dipakai kapan kak', '3 days'), ('a', '2', 'admin', 'text', 'malam hari saja ya bunda🥰', '2 days 23 hours'),
            ('b', '1', 'customer', 'text', 'pertanyaan lama belum dibalas', '40 days'), ('b', '2', 'customer', 'bundle_message', '[Pesan khusus Shopee]', '2 minutes'),
            ('b', '3', 'customer', 'text', 'serum dark spot kapan dipakai?', '1 minute'), ('b', '4', 'customer', 'faq_liveagent', '[Pesan khusus Shopee]', '30 seconds')) v (c, r, b, k, t, ago)").execute(&pool).await.unwrap();
    let t: Target = sqlx::query_as("select id, channel, shop_id, remote_id, buyer_id, name from shop_chats where remote_id = 'b'").fetch_one(&pool).await.unwrap();
    let (c, _) = context(&pool, None, &t, None).await.unwrap();
    assert_eq!(c.question, "serum dark spot kapan dipakai?");
    assert_eq!(c.history.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["pertanyaan lama belum dibalas"]);
    assert_eq!(c.examples, [("serum dark spot dipakai kapan kak".to_string(), "malam hari saja ya bunda🥰".to_string())]);
}

#[sqlx::test]
async fn foto_dibaca_sekali_lalu_dipakai(pool: PgPool) {
    let (st, w) = setup(&pool, "auto").await;
    let url = format!("{}/foto", st.cfg.market.as_ref().unwrap().shopee.as_ref().unwrap().base);
    let mut m = Memory::default();
    // Foto wajah: isinya masuk ke pertanyaan. "kemerahan" di keterangannya bukan keluhan yang diketik pembeli.
    buyer(&w, 1, 100, &url);
    buyer(&w, 1, 101, "cocoknya apa kak?");
    { let mut w = w.lock().unwrap(); w.photos = [json!({"jenis": "wajah", "terlihat": "Bekas jerawat di pipi.", "kondisi": ["kusam", "kemerahan ringan"], "jerawat_aktif": "tidak ada", "jelas": true, "perlu_tim": ""})].into(); w.answers = [says("bisa pakai yang ini ya bunda🥰", &["P1"])].into(); }
    round(&st, &mut m).await.unwrap();
    assert_eq!(w.lock().unwrap().sent, ["bisa pakai yang ini ya bunda🥰"]);
    assert!(w.lock().unwrap().asked[0].contains("[Foto wajah: Bekas jerawat di pipi. Kondisi: kusam, kemerahan ringan. Jerawat aktif: tidak ada.]\ncocoknya apa kak?"));
    // Pesan berikutnya tidak membaca foto yang sama lagi, tetapi isinya tetap diingat.
    sqlx::query("update shop_messages set at = at - interval '2 minutes'").execute(&pool).await.unwrap();
    buyer(&w, 1, 102, "yang tadi berapa?");
    w.lock().unwrap().answers = [says("Rp57.203 ya bunda🥰", &["P1"])].into();
    round(&st, &mut m).await.unwrap();
    assert!(w.lock().unwrap().asked[1].contains("Bekas jerawat di pipi") && w.lock().unwrap().sent.len() == 2);
    // Barang rusak dan foto yang gagal dibaca: tim, pembeli dikabari.
    buyer(&w, 2, 200, &url);
    { let mut w = w.lock().unwrap(); w.photos = [json!({"jenis": "produk", "terlihat": "Botol pecah.", "perlu_tim": "barang pecah"})].into(); w.answers = [says("baik bunda🥰", &[])].into(); }
    round(&st, &mut m).await.unwrap();
    buyer(&w, 3, 300, &url);
    round(&st, &mut m).await.unwrap();
    let why: Vec<String> = sqlx::query_scalar("select handoff from shop_chats where handoff is not null order by id").fetch_all(&pool).await.unwrap();
    assert_eq!(why, ["Foto pembeli: barang pecah", "Pembeli mengirim video, atau foto yang tidak bisa dibaca"]);
    assert_eq!(w.lock().unwrap().sent[2..], [ACK, ACK]);
}

#[sqlx::test]
async fn tiktok_per_toko_dan_nomor_pesanan(pool: PgPool) {
    use crm::market::sync::{Target, catalog, context};
    sqlx::raw_sql("insert into shop_products (channel, item_id, shop_id, name, price) values ('tiktok', 'A', 2, 'Seruni - Day Cream', 50000), ('tiktok', 'B', 4, '[TOKO 2] Seruni - Day Cream', 60000), ('tiktok', 'C', 4, 'Seruni - Serum', 70000);
        insert into customers (name, phone, channel, username) values ('contoh', '', 'tiktok', 'contoh');
        insert into orders (channel, order_no, customer_id, total, summary, ordered_at) select 'tiktok', n, (select max(id) from customers), 99000, 'Day Cream', now() from (values ('588'), ('599')) v (n);
        insert into shop_chats (channel, shop_id, remote_id, buyer_id, name, last_at) values ('tiktok', 2, 'a', '1', 'satu', now());
        insert into shop_messages (chat_id, remote_id, by, kind, text, at) select (select max(id) from shop_chats), r, 'customer', k, t, now() from (values ('1', 'order_card', '[Pesanan 588]'), ('2', 'text', 'kapan dikirim kak')) v (r, k, t)").execute(&pool).await.unwrap();
    let t: Target = sqlx::query_as("select id, channel, shop_id, remote_id, buyer_id, name from shop_chats").fetch_one(&pool).await.unwrap();
    let (c, _) = context(&pool, None, &t, None).await.unwrap();
    assert_eq!(c.products.iter().map(|p| p.price).collect::<Vec<_>>(), [50_000]);
    assert_eq!(c.orders.len(), 0);
    assert_eq!(catalog(&pool, "tiktok", None).await.unwrap().len(), 2);
    // Pesanan TikTok dibaca dari ERP.
    sqlx::raw_sql("create schema erp; create table erp.orders (id int, platform text, order_ref text, mp_status text, subtotal numeric, ordered_at timestamptz default '2026-12-30 03:00+00'); create table erp.order_items (id int, order_id int, name text, qty int);
        insert into erp.orders values (1, 'tiktok', '588', 'AWAITING_COLLECTION', 109000.00), (2, 'shopee', '588', 'COMPLETED', 1); insert into erp.order_items values (1, 1, 'Day Cream', 2), (2, 1, 'Toner', 1)").execute(&pool).await.unwrap();
    let erp = PgPool::connect_with(pool.connect_options().as_ref().clone().options([("search_path", "erp")])).await.unwrap();
    let (c, _) = context(&pool, Some(&erp), &t, None).await.unwrap();
    assert_eq!(c.orders.last().unwrap(), &("2026-12-30, nomor 588, status sudah dikemas, menunggu diambil kurir: Day Cream x2; Toner".to_string(), 109_000));
}

#[sqlx::test]
async fn obrolan_robot_dibuka_dan_dijawab(pool: PgPool) {
    let (st, w) = setup(&pool, "auto").await;
    buyer(&w, 1, 100, "ROBOT");
    w.lock().unwrap().answers = [says("aman ya bunda🥰", &["P1"])].into();
    round(&st, &mut Memory::default()).await.unwrap();
    // Pertanyaannya ke robot langsung dijawab, tanpa menyuruh pembeli mengulang. "iritasi" dari robot bukan keluhan pembeli.
    assert_eq!(w.lock().unwrap().sent, ["aman ya bunda🥰"]);
    assert!(w.lock().unwrap().asked[0].contains("Pembeli: ini aman buat kulit kering kak?\nRobot: Aman, bila iritasi hentikan"));
    let card: Value = sqlx::query_scalar("select card from shop_messages where kind = 'bundle_message'").fetch_one(&pool).await.unwrap();
    assert_eq!((card["kind"].as_str(), card["talk"].as_array().unwrap().len(), card.get("ids")), (Some("robot"), 2, None));
}

#[sqlx::test]
async fn chat_lama_dicicil(pool: PgPool) {
    let (st, w) = setup(&pool, "off").await;
    sqlx::query("insert into shop_chats (channel, shop_id, remote_id, buyer_id, name, last_at) values ('shopee', 1, '60', '9060', 'lama', now() - interval '30 days'), ('shopee', 1, '61', '9061', 'kosong', now() - interval '40 days')").execute(&pool).await.unwrap();
    w.lock().unwrap().messages.push((60, 600, true, "android", "https://cf.shopee.co.id/file/a".into(), NOW() - 86_400 * 30));
    let mut m = Memory::default();
    for _ in 0..2 { round(&st, &mut m).await.unwrap(); }
    let rows: Vec<(String, String)> = sqlx::query_as("select name, last_remote from shop_chats where remote_id in ('60', '61') order by remote_id").fetch_all(&pool).await.unwrap();
    assert_eq!(rows, [("lama".to_string(), "600".to_string()), ("kosong".into(), "-".into())]);
    assert_eq!(sqlx::query_scalar::<_, String>("select card->>'kind' from shop_messages where remote_id = '600'").fetch_one(&pool).await.unwrap(), "photo");
}

/// Pembeli yang sama belanja di dua toko: dikenali dari `user_id`, dan tersambung ke chatnya.
#[sqlx::test]
async fn pembeli_tiktok_dikenali_dari_pesanan_dan_chat(pool: PgPool) {
    use crm::market::{buyers, sync::{Target, context}};
    let calls = Arc::new(Mutex::new(Vec::<usize>::new()));
    let seen = calls.clone();
    let orders = move |Query(q): Query<HashMap<String, String>>| async move {
        let ids: Vec<&str> = q["ids"].split(',').collect();
        seen.lock().unwrap().push(ids.len());
        // 588-0 dan 588-1: satu orang di dua toko. HILANG tidak lagi diberikan TikTok.
        let rows: Vec<Value> = ids.iter().filter(|i| !i.contains("HILANG")).map(|i| json!({"id": i, "user_id": if *i == "588-0" || *i == "599-1" { "7494000000000111111".to_string() } else { format!("74940000001{:08}", i[4..].parse::<u32>().unwrap()) }})).collect();
        Json(json!({"code": 0, "data": {"orders": rows}}))
    };
    let chats = |Query(q): Query<HashMap<String, String>>| async move {
        let one = |id: &str, user: &str, name: &str| json!({"id": id, "participants": [{"role": "BUYER", "im_user_id": "9", "user_id": user, "nickname": name}], "latest_message": {"id": "1", "create_time": NOW()}});
        Json(json!({"code": 0, "data": if q.contains_key("page_token") { json!({"conversations": [one("b", "7494000000100000005", "anggrek")]}) } else { json!({"conversations": [one("a", "7494000000000111111", "mawar.melati")], "next_page_token": "2"}) }}))
    };
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, Router::new().route("/order/202309/orders", get(orders)).route("/customer_service/202309/conversations", get(chats))).await.unwrap() });
    let mut cfg = Config::for_test();
    let app = |n: i32| (n, TiktokApp { base: base.clone(), key: "a".into(), secret: "b".into() });
    cfg.market = Some(Market { erp_key: "erp".into(), shopee: None, tiktok: vec![app(1), app(2)] });
    sqlx::raw_sql("create schema erp; create table erp.crm_toko as select id, 'tiktok' as platform, 'Tik' as name, '78' as external_id, 'c' as cipher, slot as app_slot, 'token' as access_token, 9999999999 as token_expires_at from (values (2, 2), (4, 1)) v (id, slot);
        create table erp.shops (id int, app_slot int); insert into erp.shops values (2, 2), (4, 1);
        create table erp.orders (id serial primary key, platform text, shop_id int, order_ref text, mp_status text, buyer_name text default '', buyer_phone text default '', address text default '', courier text default '', tracking_number text default '', subtotal numeric default 0,
            ordered_at timestamptz, shipped_at timestamptz, refund_completed_at timestamptz, is_demo boolean default false, crm_type text default 'retail', crm_meta jsonb, updated_at timestamptz default '2026-12-01');
        create table erp.order_items (id serial primary key, order_id int, sku text default '', name text, qty int default 1);
        insert into erp.orders (platform, shop_id, order_ref, mp_status, buyer_name, buyer_phone, address, subtotal, ordered_at) select 'tiktok', 4, '588-' || i, 'COMPLETED', '*****', '****', '*****', 39000, now() - interval '40 days' from generate_series(0, 1099) i;
        insert into erp.orders (platform, shop_id, order_ref, mp_status, buyer_name, buyer_phone, address, subtotal, ordered_at) values ('tiktok', 2, '599-1', 'DELIVERED', 'M***r A***', '(+62)812******11', 'Indonesia, Jawa Barat, Kab. Bogor, Ci***', 55000, now() - interval '1 day'),
            ('tiktok', 2, '599-2', 'CANCELLED', '', '', '', 20000, now()), ('tiktok', 2, '599-HILANG', 'COMPLETED', '', '', '', 1, now()), ('shopee', 1, 'SP', 'COMPLETED', 's***i', '', '', 1, now());
        insert into erp.order_items (order_id, name) select id, 'Day Cream' from erp.orders where order_ref in ('588-0', '599-1');
        insert into shop_chats (channel, shop_id, remote_id, buyer_id, name, last_at) values ('tiktok', 4, 'a', '9', 'mawar.melati', now()), ('tiktok', 4, 'b', '9', 'anggrek', now()), ('tiktok', 4, 'hilang', '9', 'lama', now())").execute(&pool).await.unwrap();
    let mut st = AppState::for_test(pool.clone(), cfg).await;
    st.erp = Some(PgPool::connect_with(pool.connect_options().as_ref().clone().options([("search_path", "erp")])).await.unwrap());
    assert_eq!(buyers::round(&st).await.unwrap(), 1103);
    let asked = calls.lock().unwrap().clone();
    assert_eq!((asked.len(), asked.iter().max()), (1 + 22, Some(&50)));

    type Row = (String, Option<String>, String, String, i32, i64);
    let one = async |id: &'static str| sqlx::query_as::<_, Row>("select name, tiktok_name, city, phone, orders_count, total_spent from customers where tiktok_id = $1").bind(id).fetch_one(&pool).await.unwrap();
    assert_eq!(one("7494000000000111111").await, ("mawar.melati".into(), Some("mawar.melati".into()), "Kab. Bogor".into(), String::new(), 2, 94_000));
    assert_eq!(one("7494000000100000007").await, ("Pembeli TikTok 000007".into(), None, String::new(), String::new(), 1, 39_000));
    assert_eq!(one("7494000000100000005").await.0, "anggrek");
    // 1.100 + 2 pesanan yang masih dikenal TikTok. Pesan otomatis tidak pernah menyasar mereka, karena nomornya tidak ada.
    let counts: (i64, i64, i64) = sqlx::query_as("select count(*), count(*) filter (where auto), count(distinct channel) from orders").fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (1102, 0, 2));
    assert_eq!(sqlx::query_scalar::<_, String>("select user_id from shop_chats where remote_id = 'hilang'").fetch_one(&pool).await.unwrap(), "");

    // AI tahu pesanan orang ini di toko mana pun, terbaru dulu, tanpa nomornya disebut.
    let t: Target = sqlx::query_as("select id, channel, shop_id, remote_id, buyer_id, name from shop_chats where remote_id = 'a'").fetch_one(&pool).await.unwrap();
    let (c, _) = context(&pool, st.erp.as_ref(), &t, None).await.unwrap();
    assert_eq!(c.orders.iter().map(|o| o.0.split_once(", ").unwrap().1).collect::<Vec<_>>(), ["nomor 599-1, status sudah sampai: Day Cream", "nomor 588-0, status selesai: Day Cream"]);

    // Yang hanya berganti status tidak ditanyakan lagi ke TikTok, dan nama yang tidak lagi terbaca tidak menimpa yang sudah ada.
    calls.lock().unwrap().clear();
    sqlx::raw_sql("update erp.orders set mp_status = 'CANCELLED', updated_at = now() where order_ref = '588-0'").execute(&pool).await.unwrap();
    buyers::round(&st).await.unwrap();
    assert_eq!(calls.lock().unwrap().len(), 0);
    let r = one("7494000000000111111").await;
    assert_eq!((r.0.as_str(), r.4, r.5), ("mawar.melati", 1, 55_000));
}
