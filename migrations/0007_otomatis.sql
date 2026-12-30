-- Pesan otomatis: beberapa jenis pesan, dipilih sistem dari keadaan pesanan, bukan satu pesan pertama untuk semua orang.
alter table orders
    add column status text check (status in ('unpaid', 'paid', 'packed', 'shipped', 'completed', 'cancelled', 'refund')), -- null = dari berkas, dianggap sudah dibayar
    add column courier text not null default '',
    add column tracking text not null default '',
    add column shipped_at timestamptz,
    add column erp_id bigint unique,                    -- null = dari berkas
    add column auto boolean not null default false;     -- pemiliknya boleh dikirimi pesan otomatis
comment on column orders.cancelled is 'Tidak dihitung sebagai belanja: batal, dikembalikan, atau belum dibayar.';
create index orders_auto_idx on orders (ordered_at desc) where auto;

create table wa_rules (
    kind text primary key check (kind in ('unpaid', 'shipped', 'thanks', 'repeat')),
    enabled boolean not null default true,
    template_id bigint references wa_templates on delete set null
);
insert into wa_rules (kind) values ('unpaid'), ('shipped'), ('thanks'), ('repeat');

-- Antrean lama dibuat sebelum ada pilihan otomatis; yang masih layak dipilih ulang oleh sistem.
delete from wa_messages where status = 'scheduled';
alter table wa_messages drop constraint wa_messages_customer_id_key;
alter table wa_messages
    add column kind text not null default 'thanks' check (kind in ('unpaid', 'shipped', 'thanks', 'repeat')),
    add column order_id bigint references orders on delete set null;
alter table wa_messages alter column kind drop default;
create index wa_messages_customer_idx on wa_messages (customer_id, id desc);
-- Database sendiri yang menolak pesan kedua dengan jenis yang sama untuk pesanan yang sama.
create unique index wa_messages_once on wa_messages (order_id, kind) where order_id is not null;
