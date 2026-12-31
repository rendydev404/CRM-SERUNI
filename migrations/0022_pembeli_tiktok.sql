-- TikTok menyensor nama dan nomor HP, tetapi memberi nomor akun pembeli (`user_id`) yang tetap: sama di pesanan, di chat, dan di semua toko.
-- Menulis ulang tabel customers beserta semua indeksnya: belasan detik di server, dekat dengan batas 20 detik per perintah (src/state.rs).
set local statement_timeout = 0;
alter table customers
    add column tiktok_id text unique check (tiktok_id <> ''),
    add column tiktok_name text,                -- username TikTok, baru diketahui bila orangnya pernah chat
    drop constraint customers_known,
    add constraint customers_known check (phone_key is not null or username is not null or tiktok_id is not null);
alter table customers alter column buyer_key set expression as (coalesce(phone_key, 'shopee:' || username, 'tiktok:' || tiktok_id));
create index customers_tiktok_name_trgm on customers using gin (tiktok_name gin_trgm_ops) where tiktok_name is not null;

-- null = belum ditanyakan ke TikTok. Kosong = TikTok tidak lagi memberikannya.
alter table shop_chats add column user_id text;
create index shop_chats_user_idx on shop_chats (user_id, last_at desc);
