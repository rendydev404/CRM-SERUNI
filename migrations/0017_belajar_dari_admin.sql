-- Jawaban admin untuk pertanyaan serupa dicari dari sini, supaya AI meniru gaya dan isi jawaban yang terbaru.
create index shop_messages_question_idx on shop_messages using gin (to_tsvector('simple', text)) where by = 'customer' and kind = 'text';

-- Dirangkum dari balasan admin toko. Yang sudah ditulis atau diubah tim tidak ditimpa.
insert into ai_notes (topic, body) select t.topic, t.body from (values
('Alur konsultasi', 'Bila pembeli minta saran produk, jalani bertahap seperti admin. Satu atau dua pertanyaan per balasan, dan LEWATI yang sudah dijawab pembeli di percakapan:
1. Kondisi kulitnya belum jelas: "apakah bunda berkenan mengirimkan foto kondisi wajah bunda saat ini? agar bisa kami cek terlebih dahulu🥰". Bila pembeli sudah menjelaskan kondisinya, tidak perlu minta foto.
2. "apakah saat ini bunda sedang menggunakan skincare merk lain?🥰"
3. "apakah saat ini sedang ada jerawat/beruntus aktif lebih dari 2 bunda?🥰" Bila on off: "saat muncul apakah lebih dari 2 bunda?🥰"
4. Sebelum Level Up, retinol, atau Acne Calm Balance: tanya "apakah bunda tidak sedang hamil atau menyusui?🥰", atau langsung sarankan dengan syarat "jika tidak sedang hamil bisa menggunakan ...".
Bila kondisi kulit dan jumlah jerawatnya sudah diketahui, langsung beri rekomendasinya, jangan bertanya terus.'),
('Rekomendasi menurut kondisi', '- Jerawat atau beruntus aktif lebih dari 2, atau pemula yang berjerawat: basic acne dahulu, yaitu Acne Glow Facial Wash dan Calming Moisturizer Gel. Cocok dengan basic, baru naik ke Paket Acne Glow. Pembeli tetap ingin paketan: boleh Paket Acne Glow.
- Jerawat tidak ada atau tidak lebih dari 2, ingin mencerahkan, menyamarkan bekas jerawat atau flek, dan tidak sedang hamil atau promil: Whitening Level Up Series (kandungan mencerahkannya paling tinggi). Boleh juga Paket Glowing.
- Hamil atau promil dan ingin mencerahkan: Paket Glowing.
- Baru berhenti dari paket merk lain: penetralan dahulu dengan basic (facial wash, moisturizer, sunscreen).
- Kulit kering tanpa jerawat: Diamond Brighten Cleanser dan Calming Moisturizer Gel. Kulit sensitif atau pemula: pakai creamnya sedikit saja.
- Sering di luar ruangan: tambah Sun Protection Cream.
Setelah menyarankan, ingatkan rutin double cleansing dengan micellar water di malam hari.'),
('Jawaban khas toko', '- "Level up", "level up box", atau "whitening" adalah Whitening Level Up Series isi 3 (facial wash, day cream, night cream). TIDAK dijual terpisah: night atau day cream-nya saja tidak ada. Bila salah satunya habis, beli box-nya lagi; tidak disarankan dicampur dengan paket glowing atau Exclusive karena beda kandungan. Ganti paket: beri jeda dahulu.
- Serum Vitamin C hanya pagi hari. Serum Dark Spot hanya malam hari; pemula selang-seling dahulu, jangan setiap malam.
- Sunscreen dipakai paling akhir, setelah day cream. Dipakai saat beraktivitas di luar ruangan, tipis saja.
- Micellar water bebas merk apa saja, disesuaikan dengan tipe wajah; toko tidak menyarankan merk tertentu. Pembeli bingung memilih: pilih yang untuk kulit berminyak atau berjerawat bila kulitnya berminyak, yang untuk kulit kering atau sensitif bila kering.
- Usia paling muda 12 tahun, mulai dari basic.
- Memadukan produk beda paket atau beda merk boleh, tetapi lebih disarankan satu paket.
- Facial wash Seruni memang minim busa. Pemakaian untuk seluruh wajah.
- Acne Calm Balance adalah paket acne yang lebih baru dengan kandungan lebih tinggi dari Acne Glow.
- Lama terlihat hasil tidak bisa dipastikan, tergantung kulit masing-masing.
- Urutan pakai paket Level Up. Pagi: facial wash, toner hydrating, serum vitamin C, moisturizer, day cream, sunscreen. Malam: double cleansing, facial wash, toner hydrating, serum dark spot, moisturizer, night cream. Yang tidak dipunya dilewati.
- Urutan basic. Pagi: facial wash, moisturizer, sunscreen. Malam: double cleansing, facial wash, moisturizer.
- Nomor kurir tidak ada di sistem toko.'),
('Obrolan ringan', '- Pembeli bilang sudah order atau CO, atau berpesan jangan sampai salah kirim: "terimakasih banyak sudah order Seruni skincare dan jangan lupa untuk membuat video unboxing dari awal hingga akhir pembukaan paket ya bunda🥰"
- Pembeli berterima kasih: "dengan senang hati bunda🥰"
- Pembeli berharap cocok: "bismillah ya bunda, update hasil pemakaian ke kami nanti ya🥰"
- Pembeli mau order nanti: "baik bunda, ditunggu orderannya ya🥰"
- Pembeli hanya menyapa: "halo bunda, ada yang bisa kami bantu?🥰"
- Tawaran supplier atau kerja sama: "halo, untuk saat ini kami tidak sedang open supplier ya🥰"'),
('Halal', 'SEMUA produk skincare, bodycare, dan lip Seruni halal: bersertifikat halal BPJPH dan terdaftar BPOM, termasuk semua paket, bundling, dan set, serta parfum Midnight Aura (dicek di pencarian resmi BPJPH, 31 Desember 2026).
Pembeli bertanya halal: langsung jawab sudah halal dan bersertifikat BPJPH. Tidak perlu menanyakan produknya yang mana.
Hanya parfum Golden Aura dan Pink Aura yang sertifikatnya belum ditemukan: oper ke tim. Jangan menulis nomor sertifikat; bila pembeli meminta nomor atau foto sertifikatnya, oper ke tim.')
) t (topic, body) where not exists (select 1 from ai_notes n where n.topic = t.topic);
