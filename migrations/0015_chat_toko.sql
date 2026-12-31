-- Chat pembeli di Shopee dan TikTok Shop. Terpisah dari `chats` (WhatsApp), yang kuncinya nomor HP dan isinya dari ChatGerCep.
create table shop_chats (
    id bigint generated always as identity primary key,
    channel text not null check (channel in ('shopee', 'tiktok')),
    shop_id integer not null,                   -- id toko di ERP
    remote_id text not null,                    -- id percakapan di aplikasinya
    buyer_id text not null,                     -- tujuan pesan
    name text not null default '',              -- username pembeli
    snippet text not null default '',
    last_by text not null default 'customer' check (last_by in ('customer', 'ai', 'admin', 'system')),
    last_at timestamptz not null,
    last_remote text not null default '',       -- id pesan terakhir, untuk mengenali percakapan yang berubah
    customer_at timestamptz,                    -- pesan terakhir pembeli yang belum dijawab orang atau AI dihitung dari sini
    paused_until timestamptz,                   -- AI diam: admin sedang menangani
    handoff text,                               -- sebab dioper ke tim. null = tidak ada
    unique (channel, remote_id)
);
create index shop_chats_last_idx on shop_chats (channel, last_at desc, id desc);
create index shop_chats_waiting_idx on shop_chats (customer_at, channel) where handoff is not null or last_by = 'customer';
create index shop_chats_name_idx on shop_chats using gin (name gin_trgm_ops);

create table shop_messages (
    id bigint generated always as identity primary key,
    chat_id bigint not null references shop_chats on delete cascade,
    remote_id text not null,
    by text not null check (by in ('customer', 'ai', 'admin', 'system')),
    kind text not null default 'text',
    text text not null,
    item_id text,                               -- kartu produk yang dikirim pembeli
    at timestamptz not null,
    unique (chat_id, remote_id)
);
create index shop_messages_chat_idx on shop_messages (chat_id, at desc, id desc);

-- Pengetahuan produk, mengikuti toko. Harga dan stoknya ditanyakan lagi ke toko tepat sebelum AI menjawab.
create table shop_products (
    channel text not null check (channel in ('shopee', 'tiktok')),
    item_id text not null,
    shop_id integer not null,
    name text not null,
    description text not null default '',
    price bigint not null default 0,
    stock integer not null default 0,
    models jsonb not null default '[]',         -- [{"name", "price", "stock"}]
    url text not null default '',
    active boolean not null default true,
    remote_updated bigint not null default 0,
    synced_at timestamptz not null default now(),
    primary key (channel, item_id)
);
create index shop_products_name_idx on shop_products using gin (name gin_trgm_ops);

-- Aturan dan jawaban baku toko: yang tidak ada di deskripsi produk. Diatur admin.
create table ai_notes (
    id bigint generated always as identity primary key,
    topic text not null unique,
    body text not null,
    updated_at timestamptz not null default now()
);

-- Setiap keputusan AI, supaya bisa diperiksa: apa yang ditanya, dijawab, dan kenapa ditahan.
create table ai_replies (
    id bigint generated always as identity primary key,
    chat_id bigint not null references shop_chats on delete cascade,
    question_id bigint references shop_messages on delete set null,
    action text not null check (action in ('sent', 'draft', 'handoff', 'stale', 'failed')),
    text text not null default '',
    reason text not null default '',
    remote_id text,                             -- id pesan di aplikasinya setelah terkirim
    model text not null default '',
    ms integer not null default 0,
    tokens integer not null default 0,
    created_at timestamptz not null default now()
);
create index ai_replies_chat_idx on ai_replies (chat_id, id desc);
create index ai_replies_remote_idx on ai_replies (remote_id) where remote_id is not null;

insert into settings (key, value) values ('shop_ai', '{"shopee": "off", "tiktok": "off"}') on conflict (key) do nothing;

-- Dari jawaban admin Seruni di Shopee sampai 29 Desember 2026. Untuk ibu hamil dan menyusui dipakai daftar terbaru dan paling lengkap.
insert into ai_notes (topic, body) values
('Ibu hamil dan menyusui', 'Bumil = ibu hamil, busui = ibu menyusui, promil = sedang program hamil (disamakan dengan ibu hamil).
TIDAK BOLEH untuk bumil DAN busui: Acne Off Glow On Serum Set (See You Acne Serum dan Hi Glow Serum); Night Cream Next Level (kemasan ungu) dan paket yang berisi night cream itu; Crystal Whitening Powder Alpha Arbutin 4% dan paket yang berisi bubuk itu.
TIDAK BOLEH untuk bumil, BOLEH untuk busui: Whitening Cream With Retinol dan semua paket berisi retinol; Whitening Level Up Series; Acne Calm Balance Set.
Produk Seruni lainnya boleh untuk bumil dan busui.'),
('Rekomendasi sesuai kulit', 'Sebelum merekomendasikan, tanyakan yang belum diketahui: keluhan kulitnya apa, sedang memakai skincare merek lain atau tidak, ada jerawat atau beruntus aktif lebih dari 2 atau tidak, sedang hamil atau menyusui atau tidak, dan mau paketan atau basic saja. Tanyakan satu atau dua hal saja per balasan. Bila pembeli mau dicek dari foto wajahnya, tim yang memeriksa fotonya.'),
('Ganti dari skincare lain', 'Lakukan penetralan dulu. Skincare sebelumnya sudah BPOM: jeda 3 sampai 7 hari. Belum BPOM, atau skincare dokter atau klinik: jeda 7 sampai 14 hari. Selama jeda tetap boleh memakai skincare basic: facial wash, moisturizer, dan sunscreen.'),
('Urutan pakai paket glowing', 'Pagi: facial wash, toner hydrating, serum vitamin C, moisturizer, day cream, sunscreen. Siang atau sore: day cream dan sunscreen bisa diulang tiap 3 sampai 4 jam. Malam: double cleansing dengan micellar water, facial wash, toner hydrating, serum dark spot, moisturizer, night cream. Produk yang tidak dipunya dilewati saja.'),
('Urutan pakai paket acne', 'Pagi: acne facial wash, toner acne, moisturizer, acne day cream, sunscreen. Siang atau sore: acne day cream dan sunscreen bisa diulang tiap 3 sampai 4 jam. Malam: double cleansing dengan micellar water, acne facial wash, toner acne, serum acne, moisturizer, acne night cream. Produk yang tidak dipunya dilewati saja.'),
('Pemakaian retinol', 'Hanya malam hari, 2 sampai 3 kali seminggu. Minggu pertama 1 kali; bila aman, naikkan menjadi 2 lalu 3 kali seminggu. Kulit normal atau berminyak: micellar water, facial wash, retinol, moisturizer. Kulit kering: micellar water, facial wash, moisturizer, retinol, moisturizer. Tidak boleh dipakai bila jerawat sedang meradang, kulit tipis atau sensitif, hamil, atau promil.'),
('Beda paket', 'Paket glowing (pink): untuk mencerahkan. Paket Next Level Glowing (ungu): mencerahkan dan anti-aging. Paket Whitening Level Up: mencerahkan, meratakan warna kulit, menyamarkan flek, bekas jerawat, dan noda hitam.'),
('Pengiriman', 'Pesanan dikemas 2 sampai 7 hari kerja, bisa lebih cepat. Setelah dikirim, perkiraan sampai: Jabodetabek 3 sampai 5 hari, Pulau Jawa 5 sampai 7 hari, luar Jawa 7 sampai 14 hari, tergantung ekspedisi. Jangan menjanjikan tanggal pasti.'),
('Stok', 'Selama produk bisa di-checkout, artinya ready.'),
('Batal, tukar, dan garansi', 'Pesanan yang sudah punya nomor resi, diproses, atau dikirim tidak bisa ditukar, dibatalkan, atau dikembalikan. Pembeli diminta membuat video unboxing dari awal sampai akhir, dan menghubungi toko sebelum masa garansi Shopee habis bila ada kendala. Keputusan untuk satu kasus tertentu selalu dari tim, bukan AI.'),
('Keaslian', 'Produk Seruni asli dan terdaftar BPOM. Nomor BPOM tiap produk ada di deskripsinya.');
