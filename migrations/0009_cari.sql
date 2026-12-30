-- Pencarian saat mengetik: potongan teks di tengah nama, nomor HP, nomor pesanan, dan resi tetap memakai indeks.
create extension if not exists pg_trgm;
create index customers_name_trgm on customers using gin (name gin_trgm_ops);
create index customers_phone_trgm on customers using gin (phone_key gin_trgm_ops);
create index orders_no_trgm on orders using gin (order_no gin_trgm_ops);
create index orders_tracking_trgm on orders using gin (tracking gin_trgm_ops) where tracking <> '';
