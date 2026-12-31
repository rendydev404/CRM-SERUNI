-- Pengetahuan AI WhatsApp: produk dan aturan toko di sini disalurkan ke ChatGerCep (src/knowledge.rs).
create table wa_knowledge (
    key text primary key,                       -- "produk:<id>", "aturan:<id>", "daftar", atau "instruksi"
    doc_id text not null default '',            -- id dokumennya di ChatGerCep
    hash text not null,
    synced_at timestamptz not null default now()
);

-- Harga sebelum diskon. 0 = sedang tidak diskon.
alter table shop_products add column original bigint not null default 0;

-- Aturan bisa khusus toko online (Shopee dan TikTok) atau khusus WhatsApp.
alter table ai_notes add column scope text not null default 'all' check (scope in ('all', 'shop', 'wa'));
update ai_notes set scope = 'shop' where topic = 'Stok';
