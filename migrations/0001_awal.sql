-- CRM Seruni. Alur: pesanan di toko online -> berkas CSV/XLSX diimpor -> pelanggan baru menerima SATU pesan WhatsApp pertama lewat
-- API resmi Meta -> percakapan selanjutnya ditangani ChatGerCep (di luar aplikasi ini).
-- Tanggal disimpan timestamptz; sesi database memakai zona Asia/Jakarta (src/state.rs), jadi `kolom::date` selalu tanggal WIB.

create table users (
    id bigint generated always as identity primary key,
    name text not null,
    email text not null,
    password_hash text not null,
    role text not null check (role in ('admin', 'cs')),
    active boolean not null default true,
    created_at timestamptz not null default now()
);
create unique index users_email_key on users (lower(email));

create table sessions (
    token_hash bytea primary key,
    user_id bigint not null references users on delete cascade,
    expires_at timestamptz not null,
    created_at timestamptz not null default now()
);
create index sessions_user_idx on sessions (user_id);
create index sessions_expires_idx on sessions (expires_at);

create table imports (
    id bigint generated always as identity primary key,
    channel text not null,
    file_name text not null,
    status text not null default 'applied' check (status in ('applied', 'reverted')),
    orders_new integer not null default 0,
    orders_updated integer not null default 0,
    customers_new integer not null default 0,
    messages integer not null default 0,
    skipped integer not null default 0,
    user_id bigint references users on delete set null,
    created_at timestamptz not null default now(),
    reverted_at timestamptz
);

-- Isi berkas yang sudah dibaca, menunggu dikonfirmasi. Dihapus setelah diterapkan atau lewat 24 jam.
create table import_uploads (
    token uuid primary key,
    user_id bigint not null references users on delete cascade,
    file_name text not null,
    header jsonb not null,
    rows jsonb not null,
    created_at timestamptz not null default now()
);
create index import_uploads_created_idx on import_uploads (created_at);

-- Satu pelanggan = satu nomor HP. phone_key = angka saja tanpa awalan 0 / 62 (src/phone.rs).
-- Ringkasan belanja dijaga trigger di bawah, jadi daftar pelanggan tidak pernah menghitung ulang semua pesanan.
create table customers (
    id bigint generated always as identity primary key,
    phone_key text not null unique check (phone_key ~ '^[0-9]{5,20}$'),
    name text not null,
    phone text not null,
    channel text not null,                      -- toko tempat pertama kali beli
    city text not null default '',
    address text not null default '',
    note text not null default '',
    opted_out boolean not null default false,   -- minta tidak dihubungi: tidak pernah dikirimi pesan
    name_edited boolean not null default false, -- nama diperbaiki CS: impor tidak menimpanya
    orders_count integer not null default 0,
    total_spent bigint not null default 0,
    first_order_at timestamptz,
    last_order_at timestamptz,
    created_at timestamptz not null default now()
);
create index customers_last_idx on customers (last_order_at desc nulls last, id desc);
create index customers_spent_idx on customers (total_spent desc, id desc);
create index customers_count_idx on customers (orders_count desc, id desc);

create table orders (
    id bigint generated always as identity primary key,
    channel text not null,
    order_no text not null,
    customer_id bigint not null references customers on delete cascade,
    cancelled boolean not null default false,
    total bigint not null default 0 check (total >= 0),
    summary text not null default '',
    ordered_at timestamptz not null,
    dated boolean not null default true,        -- false = berkasnya tanpa tanggal, ordered_at diisi waktu impor
    created_at timestamptz not null default now(),
    unique (channel, order_no)
);
create index orders_ordered_idx on orders (ordered_at) include (channel, total, customer_id) where not cancelled;
create index orders_customer_idx on orders (customer_id, ordered_at desc, id desc);

create table order_items (
    id bigint generated always as identity primary key,
    order_id bigint not null references orders on delete cascade,
    sku text not null default '',
    name text not null,
    qty integer not null check (qty > 0)
);
create index order_items_order_idx on order_items (order_id) include (name, qty);

-- Pesan WhatsApp pertama: antrean sekaligus riwayat. Unik per pelanggan, jadi database sendiri yang menolak pesan pertama kedua.
create table wa_messages (
    id bigint generated always as identity primary key,
    customer_id bigint not null unique references customers on delete cascade,
    status text not null default 'scheduled' check (status in ('scheduled', 'sending', 'sent', 'delivered', 'read', 'failed', 'skipped')),
    template text not null default '',
    body text not null default '',
    external_id text,
    error text,
    attempts integer not null default 0,
    send_at timestamptz not null default now(),
    sent_at timestamptz,
    created_at timestamptz not null default now()
);
create index wa_messages_due_idx on wa_messages (send_at, id) where status = 'scheduled';
create index wa_messages_status_idx on wa_messages (status, id desc);
create index wa_messages_sent_idx on wa_messages (sent_at) where sent_at is not null;
create unique index wa_messages_external_key on wa_messages (external_id) where external_id is not null;

-- Pesanan dan pelanggan mana saja yang dibawa tiap impor. Membatalkan satu impor hanya menghapus yang tidak dibawa impor lain.
create table import_orders (
    import_id bigint not null references imports on delete cascade,
    order_id bigint not null references orders on delete cascade,
    primary key (import_id, order_id)
);
create index import_orders_order_idx on import_orders (order_id);
create table import_customers (
    import_id bigint not null references imports on delete cascade,
    customer_id bigint not null references customers on delete cascade,
    send boolean not null,                      -- impor ini meminta pesan pertama
    primary key (import_id, customer_id)
);
create index import_customers_customer_idx on import_customers (customer_id);

create table settings (key text primary key, value jsonb not null, updated_at timestamptz not null default now());

-- ---------------------------------------------------------------------------
-- Trigger per pernyataan: impor ribuan baris cukup menghitung tiap pelanggan sekali.
create function refresh_customers(ids bigint[]) returns void language plpgsql as $$
begin
    -- Kunci dulu (urut id), baru hitung: dua impor bersamaan tidak saling menimpa hitungan.
    perform 1 from customers where id = any(ids) order by id for update;
    update customers c set orders_count = s.n, total_spent = s.total, first_order_at = s.first_at, last_order_at = s.last_at
    from (
        select i.id, count(o.id)::int as n, coalesce(sum(o.total), 0)::bigint as total, min(o.ordered_at) as first_at, max(o.ordered_at) as last_at
        from (select distinct unnest(ids) as id) i left join orders o on o.customer_id = i.id and not o.cancelled group by i.id
    ) s where c.id = s.id;
end $$;
create function orders_changed() returns trigger language plpgsql as $$
begin
    if tg_op = 'INSERT' then perform refresh_customers(array(select distinct customer_id from baru));
    elsif tg_op = 'DELETE' then perform refresh_customers(array(select distinct customer_id from lama));
    else perform refresh_customers(array(select customer_id from lama union select customer_id from baru));
    end if;
    return null;
end $$;
create trigger orders_ins after insert on orders referencing new table as baru for each statement execute function orders_changed();
create trigger orders_upd after update on orders referencing old table as lama new table as baru for each statement execute function orders_changed();
create trigger orders_del after delete on orders referencing old table as lama for each statement execute function orders_changed();
