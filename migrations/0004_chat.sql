-- Salinan percakapan nomor WhatsApp resmi dari ChatGerCep. ChatGerCep hanya menyimpannya beberapa pekan; di sini tetap ada.
create table chats (
    id bigint generated always as identity primary key,
    phone_key text not null unique,             -- sama dengan customers.phone_key, tanpa foreign key: yang chat belum tentu ada di data
    phone text not null,
    name text not null default '',
    remote_id bigint not null,                  -- id percakapan di ChatGerCep
    total integer not null default 0,           -- jumlah pesan di sana, untuk mengenali yang berubah
    snippet text not null default '',
    last_by text not null check (last_by in ('customer', 'ai', 'admin')),
    last_at timestamptz not null,
    customer_at timestamptz,                    -- pesan terakhir dari customer: batas 24 jam membalas dihitung dari sini
    ai text not null default 'on' check (ai in ('on', 'paused', 'muted')),
    paused_until timestamptz
);
create index chats_last_idx on chats (last_at desc, id desc);
create index chats_waiting_idx on chats (customer_at) where last_by = 'customer';

create table chat_messages (
    id bigint primary key,                      -- id pesan di ChatGerCep, selalu naik
    chat_id bigint not null references chats on delete cascade,
    by text not null check (by in ('customer', 'ai', 'admin')),
    text text not null,
    error text,
    at timestamptz not null
);
create index chat_messages_chat_idx on chat_messages (chat_id, id desc);
