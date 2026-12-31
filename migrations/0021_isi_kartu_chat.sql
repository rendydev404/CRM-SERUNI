-- card: isi pesan khusus (produk, pesanan, voucher, stiker, video, obrolan dengan robot Shopee) yang ditampilkan ke tim.
alter table shop_messages add column card jsonb;
alter table shop_products add column image text not null default '';
-- Ajakan menilai pesanan dan penutupan chat dikirim aplikasinya, bukan ditulis admin.
update shop_messages set by = 'system' where by = 'admin' and kind in ('crm_order_rate', 'notification');
-- Percakapan yang sudah tersimpan diambil ulang sekali supaya kartunya ikut terisi.
update shop_chats set last_remote = '' where id in (select chat_id from shop_messages where kind <> 'text' and kind <> 'other');
