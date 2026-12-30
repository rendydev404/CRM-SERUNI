-- Shopee menyensor nomor HP tetapi tidak username pembelinya, jadi orangnya tetap bisa dikenali. Customer punya nomor HP, username Shopee, atau keduanya.
alter table customers alter column phone_key drop not null;
alter table customers
    add column username text unique check (username <> ''),
    add constraint customers_known check (phone_key is not null or username is not null);
-- Satu kunci untuk pesanan dari ERP (src/erp.rs), apa pun pengenalnya.
alter table customers add column buyer_key text generated always as (coalesce(phone_key, 'shopee:' || username)) stored;
create unique index customers_buyer_key on customers (buyer_key);
create index customers_username_trgm on customers using gin (username gin_trgm_ops);
