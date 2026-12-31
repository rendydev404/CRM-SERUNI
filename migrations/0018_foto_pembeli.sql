-- media: alamat foto di server toko. seen: isi foto yang sudah dibaca AI, supaya tiap foto cukup dibaca sekali.
alter table shop_messages add column media text, add column seen text;
update ai_notes set body = replace(body, 'Bila pembeli mau dicek dari foto wajahnya, tim yang memeriksa fotonya.', 'Bila pembeli mengirim foto wajahnya, pakai kondisi yang terlihat di foto itu dan jangan menanyakan yang sudah terlihat.') where topic = 'Rekomendasi sesuai kulit';
