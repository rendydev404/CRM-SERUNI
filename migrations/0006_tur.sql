-- Tur panduan sudah dilihat atau dilewati. Disimpan per akun, jadi tidak muncul lagi di perangkat lain.
alter table users add column toured boolean not null default false;
