-- Akun baca-saja untuk CRM di database ERP Seruni. Dijalankan sekali oleh admin database ERP:
--   psql -d seruni_erp -v sandi="'<kata sandi>'" -f erp-akses.sql
-- Hanya kolom yang dipakai CRM yang dibuka. Token toko di tabel shops tidak ikut terbaca.
create role crm_baca login password :sandi connection limit 4;
alter role crm_baca set default_transaction_read_only = on;
grant connect on database seruni_erp to crm_baca;
grant usage on schema public to crm_baca;
grant select (id, platform, shop_id, order_ref, mp_status, buyer_name, buyer_phone, address, courier, tracking_number, subtotal, ordered_at, shipped_at, refund_completed_at, is_demo, crm_type, crm_meta, updated_at) on orders to crm_baca;
grant select (id, order_id, sku, name, qty) on order_items to crm_baca;
grant select (id, app_slot) on shops to crm_baca;

-- Disarankan: CRM menanyakan pesanan yang berubah tiap menit. Tanpa index ini ERP membaca seluruh tabel orders setiap kali.
-- "concurrently" tidak mengunci tabel, jadi ERP tetap bisa dipakai.
create index concurrently if not exists orders_updated_idx on orders (updated_at, id);
