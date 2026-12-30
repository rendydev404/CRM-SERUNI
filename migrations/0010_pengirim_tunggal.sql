-- CRM sekarang juga mengirim ke pembeli website. Template tiap pesan dicatat, supaya pesan yang sudah dikirim ERP tidak diulang.
-- Tabel ini hanya salinan dari SendWia; dikosongkan supaya terisi lagi lengkap dengan templatenya.
truncate wa_outbox;
alter table wa_outbox drop column template, add column template_id bigint;
create index wa_outbox_template_idx on wa_outbox (phone_key, at) where template_id is not null;
update settings set value = value - 'website' where key = 'wa';
