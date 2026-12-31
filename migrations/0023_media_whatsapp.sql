-- Foto, video, suara, berkas, reaksi, dan suntingan di chat WhatsApp. ChatGerCep hanya mencatat labelnya ("[Foto]"); isinya ada di SendWia.
-- ChatGerCep tidak memberi id WhatsApp, jadi dicocokkan lewat nomor, waktu, dan isinya (src/media.rs).
create table wa_media (
    message_id text primary key,
    seq bigint generated always as identity,    -- urutan datang, untuk yang waktunya sama
    phone_key text not null,
    by text not null check (by in ('customer', 'admin')),
    kind text not null check (kind in ('photo', 'video', 'audio', 'file', 'sticker', 'location', 'contact', 'reaction', 'edit', 'order')),
    url text not null default '',
    name text not null default '',              -- nama berkas, tempat, atau orang; emoji reaksi; tulisan setelah disunting; ringkasan pesanan
    caption text not null default '',
    at timestamptz not null,
    chat_message_id bigint unique references chat_messages on delete set null
);
create index wa_media_loose_idx on wa_media (phone_key, at) where chat_message_id is null;

-- Reaksi bukan pertanyaan: yang menentukan "perlu dibalas" pesan sebelum reaksinya.
update chats c set last_by = m.by from chats h cross join lateral (select by from chat_messages where chat_id = h.id and text <> '[Reaction]' order by id desc limit 1) m
where h.id = c.id and c.snippet = '[Reaction]' and c.last_by <> m.by;
