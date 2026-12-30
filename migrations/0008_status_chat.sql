-- Pesan keluar dari nomor resmi menurut SendWia, untuk tanda terkirim/sampai/dibaca di layar Chat.
-- ChatGerCep tidak memberi id WhatsApp, jadi dicocokkan lewat nomor tujuan dan waktunya.
create table wa_outbox (
    message_id text primary key,
    ref text not null,                          -- id di SendWia, untuk menanyakan isinya
    checked boolean not null default false,     -- isinya sudah dibandingkan dan tidak ada yang cocok
    phone_key text not null,
    status text not null,
    error text,
    template boolean not null default false,
    at timestamptz not null,
    chat_message_id bigint unique references chat_messages on delete set null
);
create index wa_outbox_phone_idx on wa_outbox (phone_key, at) where chat_message_id is null;
