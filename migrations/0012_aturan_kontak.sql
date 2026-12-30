-- Aturan AI per orang. Sumbernya kontak di ChatGerCep; di sini hanya salinan untuk ditampilkan di Chat.
alter table chats
    add column contact_name text,               -- nama yang disimpan admin. null = tidak tersimpan
    add column contact_rule text check (contact_rule in ('default', 'always', 'never')),  -- null = tidak tersimpan
    add column ai_silent boolean not null default false;    -- AI tidak membalas karena kontaknya
