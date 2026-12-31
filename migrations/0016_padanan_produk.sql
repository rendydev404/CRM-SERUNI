-- Produk Shopee yang deskripsinya dipakai produk TikTok. Disimpan supaya kemiripan nama tidak dihitung ulang tiap kali produk disamakan.
-- null = belum dicari, '' = sudah dicari dan tidak ada yang mirip.
alter table shop_products add column twin text;
