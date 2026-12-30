-- Pesan otomatis dari CRM ikut tampil di daftar Chat, juga untuk customer yang belum pernah membalas (belum ada di ChatGerCep).
-- remote_id, last_by, dan last_at null = percakapannya belum ada di ChatGerCep.
alter table chats
    alter column remote_id drop not null,
    alter column last_by drop not null,
    alter column last_at drop not null,
    add column crm_id bigint references wa_messages on delete set null,     -- pesan otomatis terakhir
    add column crm_at timestamptz,
    -- Urutan daftar. null = tidak ada yang bisa ditampilkan (pesan satu-satunya sedang dikirim ulang).
    add column sort_at timestamptz generated always as (greatest(last_at, crm_at)) stored;
drop index chats_last_idx;
create index chats_sort_idx on chats (sort_at desc, id desc);
create index chats_crm_idx on chats (crm_id) where crm_id is not null;

-- Yang sudah telanjur dikirim. Berikutnya dicatat src/chat.rs (note).
insert into chats (phone_key, phone, crm_id, crm_at)
select distinct on (c.id) c.phone_key, '62' || c.phone_key, w.id, w.sent_at from wa_messages w join customers c on c.id = w.customer_id
where w.sent_at is not null and w.body <> '' and w.status <> 'sending' order by c.id, w.sent_at desc, w.id desc
on conflict (phone_key) do update set crm_id = excluded.crm_id, crm_at = excluded.crm_at;
