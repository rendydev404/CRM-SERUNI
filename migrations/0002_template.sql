-- Template WhatsApp dari SendWia (nomor resmi). SendWia dan Meta adalah sumber aslinya; tabel ini salinan untuk memilih dan mengisi penandanya.
create table wa_templates (
    id bigint generated always as identity primary key,
    sendwia_id bigint not null unique,
    name text not null,
    language text not null,
    category text not null,
    body text not null,                         -- penanda selalu ditulis {{1}}, {{2}}, …
    footer text not null default '',
    status text not null,                       -- APPROVED, PENDING, REJECTED, …
    reason text,
    sendable boolean not null default true,     -- false: butuh gambar atau tombol berisi data, yang tidak dikirim CRM
    params jsonb not null default '[]',         -- isi tiap penanda, dipilih admin di CRM
    updated_at timestamptz not null default now()
);
-- Bagian dari Idempotency-Key: percobaan ulang otomatis memakai kunci yang sama, "Kirim lagi" oleh orang memakai kunci baru.
alter table wa_messages add column round integer not null default 0;
