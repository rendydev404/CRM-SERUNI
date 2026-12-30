//! Membaca pesanan dari tabel yang bentuknya sama dengan ERP Seruni, di skema terpisah pada database uji.
use crm::erp;
use sqlx::PgPool;

async fn fake(pool: &PgPool) -> PgPool {
    let opts = pool.connect_options().as_ref().clone().options([("search_path", "erp")]);
    let erp = PgPool::connect_with(opts).await.unwrap();
    sqlx::raw_sql("create schema erp;
        create table shops (id serial primary key, app_slot smallint not null default 1);
        create table orders (id serial primary key, platform text not null, shop_id integer references shops, order_ref text not null, mp_status text not null, buyer_name text not null default '', buyer_phone text not null default '', address text not null default '',
            courier text not null default '', tracking_number text not null default '', subtotal numeric(16,2) not null default 0, ordered_at timestamptz not null, shipped_at timestamptz, refund_completed_at timestamptz, is_demo boolean not null default false,
            crm_type text not null default 'retail', crm_meta jsonb, updated_at timestamptz not null default now(), unique (platform, order_ref));
        create table order_items (id serial primary key, order_id integer not null references orders on delete cascade, sku text not null default '', name text not null default '', qty integer not null default 1);
        insert into shops (app_slot) values (1), (2);").execute(&erp).await.unwrap();
    erp
}

#[sqlx::test]
async fn pesanan_erp_disalin_bertahap(pool: PgPool) {
    let erp_db = fake(&pool).await;
    let run = async |q: &'static str| { sqlx::raw_sql(q).execute(&erp_db).await.unwrap(); };
    let count = async |q: &'static str| sqlx::query_scalar::<_, i64>(q).fetch_one(&pool).await.unwrap();
    // 2.500 pesanan di saat yang sama (dua putaran), dan pembeli tersensor yang harus dilewati.
    run("insert into orders (platform, shop_id, order_ref, mp_status, buyer_name, buyer_phone, address, subtotal, ordered_at, updated_at)
            select 'shopee', 1, 'SP-' || i, 'COMPLETED', 'pembeli_' || i % 2000, '******21', 'Jl. ***, KAB. BOGOR, CIBINONG, JAWA BARAT, ID, 16810', 1000, now() - interval '9 days', '2026-12-01' from generate_series(1, 2500) i;
        insert into orders (platform, shop_id, order_ref, mp_status, buyer_name, buyer_phone, subtotal, ordered_at, updated_at, crm_type, crm_meta, is_demo) values
            ('shopee', 1, 'SENSOR', 'COMPLETED', 's***i', '******21', 1, now(), '2026-12-05', 'retail', null, false), ('tiktok', 1, 'TT1', 'COMPLETED', 'S*** A***', '(+62)812*****90', 1, now(), '2026-12-05', 'retail', null, false),
            ('shopee', 1, 'DEMO', 'COMPLETED', 'orang_demo', '', 1, now(), '2026-12-05', 'retail', null, true), ('tiktok', 2, 'TT2', 'IN_TRANSIT', 'Sinta', '(+62)81299990001', 5, now(), '2026-12-05', 'retail', null, false),
            ('whatsapp', null, 'WA-1', 'UNPAID', 'Wati', '081299990002', 7, now(), '2026-12-04', 'retail', '{\"kota\": \"Depok\"}', false), ('whatsapp', null, 'WA-2', 'PROCESSED', 'Toko A', '081299990003', 9, now(), '2026-12-04', 'seller', null, false);
        insert into order_items (order_id, name, sku, qty) select id, 'Serum', 'SR', 2 from orders where order_ref = 'WA-2'").await;
    assert_eq!(erp::pull(&pool, &erp_db).await.unwrap(), 2503);
    assert_eq!((count("select count(*) from orders").await, count("select count(*) from customers").await), (2503, 2003));
    let row: (String, String, i32, i64, String) = sqlx::query_as("select username, phone, orders_count, total_spent, city from customers where username = 'pembeli_7'").fetch_one(&pool).await.unwrap();
    assert_eq!(row, ("pembeli_7".into(), String::new(), 2, 2000, "Kab. Bogor".into()));
    let row: (String, String, bool) = sqlx::query_as("select channel, summary, auto from orders where order_no = 'WA-2'").fetch_one(&pool).await.unwrap();
    assert_eq!(row, ("seller".into(), "Serum x2".into(), true));
    assert_eq!((count("select count(*) from orders where channel = 'tiktok2'").await, count("select count(*) from orders where channel = 'retail' and status = 'unpaid' and cancelled").await), (1, 1));
    assert_eq!(count("select count(*) from customers where name = 'Wati' and city = 'Depok' and phone_key = '81299990002'").await, 1);

    // Tidak ada yang berubah: tidak membaca apa-apa. Setelah itu hanya yang berubah, juga yang transaksinya selesai sedikit terlambat.
    assert_eq!(erp::pull(&pool, &erp_db).await.unwrap(), 0);
    run("update orders set mp_status = 'READY_TO_SHIP', updated_at = now() - interval '1 minute' where order_ref = 'WA-1'").await;
    assert_eq!(erp::pull(&pool, &erp_db).await.unwrap(), 1);
    assert_eq!(count("select total_spent from customers where name = 'Wati'").await, 7);
    run("update orders set mp_status = 'SHIPPED', tracking_number = 'JX1', updated_at = now() where order_ref = 'SP-1'").await;
    erp::pull(&pool, &erp_db).await.unwrap();
    assert_eq!(count("select count(*) from orders where tracking = 'JX1' and status = 'shipped'").await, 1);
    // Nama yang diperbaiki CS tidak ditimpa, dan username-nya tetap mengenali orang yang sama.
    sqlx::query("update customers set name = 'Bu Tuti', name_edited = true where username = 'pembeli_1'").execute(&pool).await.unwrap();
    run("insert into orders (platform, shop_id, order_ref, mp_status, buyer_name, subtotal, ordered_at) values ('shopee', 1, 'SP-BARU', 'READY_TO_SHIP', 'pembeli_1', 500, now())").await;
    erp::pull(&pool, &erp_db).await.unwrap();
    assert_eq!(count("select orders_count::bigint from customers where name = 'Bu Tuti' and username = 'pembeli_1'").await, 3);

    erp::coverage(&pool, &erp_db).await.unwrap();
    let v: serde_json::Value = sqlx::query_scalar("select value from settings where key = 'erp_coverage'").fetch_one(&pool).await.unwrap();
    assert_eq!(v[0], serde_json::json!({"channel": "shopee", "orders": 2502, "known": 2501}));
    assert_eq!(v[1], serde_json::json!({"channel": "tiktok", "orders": 1, "known": 0}));

    // Pesanan WhatsApp yang dihapus di ERP ikut hilang, kecuali daftarnya kosong (gangguan).
    run("delete from orders where order_ref = 'WA-1'").await;
    assert_eq!(erp::prune(&pool, &erp_db).await.unwrap(), 1);
    run("delete from orders").await;
    assert_eq!(erp::prune(&pool, &erp_db).await.unwrap(), 0);
}

#[sqlx::test]
async fn sambungan_erp_hanya_bisa_membaca(pool: PgPool) {
    let o = pool.connect_options();
    let erp = erp::connect(&format!("postgres://{}@{}:{}/{}", o.get_username(), o.get_host(), o.get_port(), o.get_database().unwrap())).unwrap();
    let e = sqlx::query("create table coba (id int)").execute(&erp).await.unwrap_err();
    assert!(e.to_string().contains("read-only"), "{e}");
}

/// Hitungan yang disimpan di memori harus batal begitu datanya berubah, dari mana pun perubahannya.
#[sqlx::test]
async fn hitungan_tersimpan_batal_saat_data_berubah(pool: PgPool) {
    let st = crm::state::AppState::for_test(pool.clone(), crm::config::Config::for_test()).await;
    let count = async || {
        let b = crm::cache::json::<i64, sqlx::Error>(&st, "uji".into(), sqlx::query_scalar("select coalesce(sum(total_spent), 0)::bigint * 10 + count(*) from customers").fetch_one(&st.db)).await.unwrap();
        serde_json::from_slice::<i64>(&b).unwrap()
    };
    let run = async |q: &'static str| { sqlx::raw_sql(q).execute(&pool).await.unwrap(); };
    assert_eq!(count().await, 0);
    run("insert into customers (username, name, phone, channel) values ('sari', 'sari', '', 'shopee')").await;
    assert_eq!(count().await, 1);
    run("insert into orders (channel, order_no, customer_id, total, ordered_at) select 'shopee', 'A', id, 5, now() from customers").await;
    assert_eq!(count().await, 51);
    // Yang tidak mengubah apa pun tidak membatalkannya.
    let version = async || sqlx::query_scalar::<_, i64>("select last_value from data_version").fetch_one(&pool).await.unwrap();
    let before = version().await;
    run("update orders set total = 9 where false; insert into customers (username, name, phone, channel) values ('sari', 'x', '', 'shopee') on conflict do nothing").await;
    assert_eq!(version().await, before);
    run("update customers set name = 'Bu Sari'").await;
    assert!(version().await > before);
    run("delete from customers").await;
    assert_eq!(count().await, 0);
}
