# CRM Seruni

Pesanan dari ERP Seruni masuk sendiri tiap menit (berkas CSV/XLSX dari toko lain bisa diimpor) → sistem memilih pesan untuk tiap customer dari keadaan pesanannya → dikirim dari nomor resmi Meta di SendWia → balasannya dijawab ChatGerCep, dan bisa dibaca serta dibalas di layar Chat.

Alurnya sama dengan CRM Clorismen. Bedanya sumber data: ERP Seruni memakai PostgreSQL, dan customer dikenali dari nomor HP **atau username Shopee**, karena Shopee menyensor nomor HP pembelinya.

Satu binary Rust (axum, sqlx) yang sudah memuat tampilan React, dan satu PostgreSQL 18.

## Menjalankan di komputer sendiri

Perlu Rust 1.100 (`stable-x86_64-pc-windows-gnu`), GCC MinGW-w64 di `PATH`, Node.js 24, dan pnpm 11. PostgreSQL tidak perlu dipasang.

```powershell
node tools/dev.mjs --contoh
```

Buka http://localhost:8791, masuk dengan `admin@contoh.test` / `contoh-crm-123`. Tanpa `--contoh`, databasenya kosong; buat admin pertama dengan `target/debug/crm buat-admin <email> <nama>`.

Mengubah tampilan: biarkan server menyala, lalu `pnpm dev` di folder `web` dan buka http://localhost:5184.

## Menyalakan WhatsApp

1. Isi `SENDWIA_API_KEY` di `.env` (lihat `.env.example`), lalu nyalakan ulang server. Nomor resminya boleh dihubungkan belakangan di SendWia: CRM mengenalinya sendiri dalam semenit. Template diambil otomatis dari SendWia tiap 10 menit, dan admin mengelolanya di menu Template.
2. Di server produksi isi `SENDWIA_KIRIM=true`. Selain itu antrean tidak pernah mengirim, supaya data contoh tidak sampai ke orang sungguhan. "Kirim tes" tetap bisa.
3. Di SendWia, tambahkan webhook `<PUBLIC_URL>/api/webhooks/sendwia` untuk nomor itu dengan event `message.received`, `message.sent_from_phone`, `message.sent_by_agent`, `message.status`, `message.failed`, dan `contact.opted_out`, lalu isi rahasianya di `SENDWIA_WEBHOOK_SECRET`. Tanpa webhook pesan tetap terkirim, tetapi status sampai, dibaca, dan balasan STOP tidak masuk, dan chat baru hanya diperiksa tiap menit. Webhook ChatGerCep yang sudah ada jangan dihapus.
4. Di menu Otomasi WhatsApp: kirim tes ke nomor sendiri, baru nyalakan pengirimannya.

## Pesan otomatis dan ERP

`src/rules.rs` memuat empat jenis pesan (belum dibayar, barang dikirim, terima kasih, ajakan beli lagi) beserta syaratnya; keterangannya di layar ada di `web/src/lib/rules.ts`. `src/erp.rs` membaca pesanan yang berubah dari database ERP dengan akun baca-saja (`ERP_DATABASE_URL`, dibuat dengan `deploy/erp-akses.sql`).

| Sumber di ERP | Dikenali dari | Bisa dikirimi WhatsApp |
| --- | --- | --- |
| Shopee | username | Tidak, nomornya disensor. Ada tombol ke profil Shopee |
| WhatsApp Retail dan Seller | nomor HP | Ya |
| TikTok Shop | `user_id` dari API TikTok (`src/market/buyers.rs`), ditambah username bila pernah chat | Tidak, nomornya disensor. Ada tombol ke chat TikTok-nya |

## Layar Chat

Percakapan nomor resmi disalin dari mesin ChatGerCep Seruni, dan balasan admin dikirim lewat mesin itu supaya AI-nya berhenti dulu di chat tersebut. Pesan otomatis dari CRM ikut tampil, juga untuk customer yang belum pernah membalas. Halaman Chat > Kontak mengatur siapa yang dibalas AI; aturannya disimpan di ChatGerCep. Sakelar **Balasan AI WhatsApp** di halaman Chat mematikan semua balasan AI nomor itu; pesan otomatis berbayar tidak terpengaruh. Pengetahuannya disalurkan dari sini (`src/knowledge.rs`): produk Shopee beserta harga, diskon, dan stoknya, dan aturan toko di halaman Pengetahuan AI; gaya bahasanya dipelajari ChatGerCep dari balasan admin. Foto, video, dan berkas di chat diambil dari SendWia (`src/media.rs`). Isi `CHATGERCEP_*` di `.env`. Untuk mencobanya dengan percakapan fiktif: `node tools/chat-tiruan.mjs`.

## Server produksi

https://crm.seruniofficial.com. `deploy/compose.yml` terpasang di `/opt/crm-seruni` di server yang sama dengan ERP, di belakang Traefik milik Coolify. Database ERP dijangkau lewat jaringan docker `coolify`, jadi tidak perlu dibuka ke internet. Tiap push ke `main` membangun image `ghcr.io/rendydev404/crm-seruni`; memasangnya di server:

```sh
cd /opt/crm-seruni && docker compose pull crm-seruni && docker compose up -d
```

Admin pertama: `docker compose exec crm-seruni crm buat-admin <email> "<nama>"` (kata sandi acak ditampilkan sekali).

## Pemeriksaan

```powershell
$env:DATABASE_URL = "postgres://postgres@127.0.0.1:55444/crm_seruni"; cargo test
```

`cargo test` juga menulis ulang tipe TypeScript di `web/src/api/types`. Untuk tampilan: `pnpm check`, `pnpm lint`, dan `pnpm test` di folder `web`.

| Folder | Isi |
| --- | --- |
| `src/imports` | Membaca berkas, mengenali kolom, menyimpan, membatalkan |
| `src/wa.rs` | Antrean dan pengiriman pesan, webhook status |
| `src/templates.rs`, `src/sendwia.rs` | Template dan sambungan ke SendWia |
| `src/rules.rs`, `src/erp.rs` | Pemilihan pesan otomatis, pesanan dari ERP |
| `src/chat.rs`, `src/chatgercep.rs` | Layar Chat dan sambungan ke ChatGerCep |
| `src/live.rs` | Kabar langsung ke browser (SSE), supaya layar tidak perlu bertanya terus |
| `src/outbox.rs` | Tanda terkirim, sampai, dan dibaca dari SendWia |
| `src/search.rs` | Pencarian langsung di kotak atas: customer, pesanan, dan chat |
| `src/customers.rs`, `src/home.rs` | Pelanggan dan Beranda |
| `migrations` | Skema database, dipasang server saat menyala |
| `web/src` | Tampilan React |
| `tests/alur.rs` | Uji alur lewat HTTP dengan SendWia tiruan |
