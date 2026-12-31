-- Sambungan chat Shopee dan TikTok untuk CRM. Dijalankan sekali oleh admin database ERP, setelah erp-akses.sql:
--   psql -d seruni_erp -f erp-toko.sql
-- View ini hanya memuat yang dipakai memanggil API toko. Refresh token sengaja tidak ikut: hanya ERP yang boleh memperpanjang token.
create or replace view crm_toko as
    select id, platform, coalesce(name, '') as name, external_id, coalesce(cipher, '') as cipher, coalesce(app_slot, 1)::int as app_slot, access_token, token_expires_at::bigint as token_expires_at
    from shops where platform in ('shopee', 'tiktok') and active and access_token <> '';
grant select on crm_toko to crm_baca;
-- Harga dan stok produk TikTok yang sudah ditarik ERP.
grant select (shop_id, item_id, name, variant, price, stock, status) on marketplace_products to crm_baca;
