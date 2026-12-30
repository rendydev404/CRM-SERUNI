-- Sebutan di seluruh CRM disamakan menjadi "Customer". Nama ini dipakai saat berkas tidak memuat nama, dan pesan ke mereka menyapa "Kak".
update customers set name = 'Customer' where name = 'Pelanggan' and not name_edited;
update wa_messages set error = replace(error, 'Pelanggan ', 'Customer ') where error like 'Pelanggan %';
