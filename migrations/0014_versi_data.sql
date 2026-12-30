-- Nomor yang naik tiap kali pesanan atau daftar customer berubah. Hitungan berat (src/cache.rs) dipakai ulang selama nomornya sama.
create sequence data_version;
-- last_value sudah 1 sebelum dipakai pertama kali; tanpa ini perubahan pertama tidak kelihatan.
select nextval('data_version');

create or replace function refresh_customers(ids bigint[]) returns void language plpgsql as $$
begin
    -- Pernyataan yang tidak mengubah baris apa pun tetap memicu trigger.
    if cardinality(ids) = 0 then
        return;
    end if;
    -- Kunci dulu (urut id), baru hitung: dua impor bersamaan tidak saling menimpa hitungan.
    perform 1 from customers where id = any(ids) order by id for update;
    update customers c set orders_count = s.n, total_spent = s.total, first_order_at = s.first_at, last_order_at = s.last_at
    from (
        select i.id, count(o.id)::int as n, coalesce(sum(o.total), 0)::bigint as total, min(o.ordered_at) as first_at, max(o.ordered_at) as last_at
        from (select distinct unnest(ids) as id) i left join orders o on o.customer_id = i.id and not o.cancelled group by i.id
    ) s where c.id = s.id;
    perform nextval('data_version');
end $$;

create function customers_changed() returns trigger language plpgsql as $$
begin
    if exists (select 1 from berubah) then
        perform nextval('data_version');
    end if;
    return null;
end $$;
create trigger customers_ins after insert on customers referencing new table as berubah for each statement execute function customers_changed();
create trigger customers_del after delete on customers referencing old table as berubah for each statement execute function customers_changed();

create function customer_renamed() returns trigger language plpgsql as $$
begin
    perform nextval('data_version');
    return null;
end $$;
create trigger customers_name after update of name on customers for each row when (old.name is distinct from new.name) execute function customer_renamed();
