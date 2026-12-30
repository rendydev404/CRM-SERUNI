//! Membuat berkas contoh di halaman Impor: `cargo run --example berkas_contoh`.
//! Judul kolomnya harus dikenali `imports::parse::guess` (diuji di tests/alur.rs).
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, XlsxError};

fn main() -> Result<(), XlsxError> {
    let mut book = Workbook::new();
    let head = Format::new().set_bold().set_font_color(Color::White).set_background_color(Color::RGB(0xA5426A)).set_align(FormatAlign::VerticalCenter).set_border(FormatBorder::Thin).set_border_color(Color::RGB(0x8E3459));
    // Teks: Excel tidak membuang angka 0 di depan nomor, dan tidak membalik tanggal dan bulan.
    let text = Format::new().set_num_format("@");
    let columns = [("Nama Customer", 26.0), ("Nomor WhatsApp", 20.0), ("Pesanan", 42.0), ("Waktu Pesan", 20.0)];

    let data = book.add_worksheet().set_name("Data customer")?;
    data.set_row_height(0, 24)?.set_freeze_panes(1, 0)?;
    for (i, (title, width)) in columns.iter().enumerate() {
        data.set_column_width(i as u16, *width)?.set_column_format(i as u16, &text)?.write_with_format(0, i as u16, *title, &head)?;
    }

    // Lembar bernama Petunjuk dilewati saat diimpor (imports::table), jadi contohnya tidak pernah masuk ke CRM.
    let (bold, title, wrap) = (Format::new().set_bold(), Format::new().set_bold().set_font_size(14).set_font_color(Color::RGB(0x8E3459)), Format::new().set_text_wrap().set_align(FormatAlign::Top));
    let guide = book.add_worksheet().set_name("Petunjuk")?;
    for (i, w) in [26.0, 34.0, 60.0, 22.0].iter().enumerate() {
        guide.set_column_width(i as u16, *w)?;
    }
    guide.write_with_format(0, 0, "Data customer untuk dihubungi lewat WhatsApp", &title)?;
    guide.write(1, 0, "Isi di lembar \"Data customer\", satu baris untuk satu pesanan. Lembar petunjuk ini tidak ikut diimpor.")?;
    for (i, t) in ["Kolom", "Cara mengisi", "Dipakai untuk"].iter().enumerate() {
        guide.write_with_format(3, i as u16, *t, &head)?;
    }
    for (i, [a, b, c]) in [
        ["Nama Customer", "Nama orangnya, misalnya Sari Lestari", "Menyapa di awal pesan: Halo Kak Sari"],
        ["Nomor WhatsApp (wajib)", "0812…, 62812…, atau +62 812…", "Tujuan pesannya. Nomor yang disensor (08**…) tidak bisa dipakai"],
        ["Pesanan", "Nama produk yang dibeli", "Disebut di dalam pesan"],
        ["Waktu Pesan", "Tanggal/bulan/tahun, misalnya 28/12/2026 14:30", "Menentukan pesannya. Belanja 7 hari terakhir: Terima kasih. 30 sampai 45 hari lalu: Ajakan beli lagi"],
    ].iter().enumerate() {
        let row = 4 + i as u32;
        guide.write_with_format(row, 0, *a, &bold)?.write_with_format(row, 1, *b, &wrap)?.write_with_format(row, 2, *c, &wrap)?;
    }
    guide.write_with_format(9, 0, "Contoh isi", &title)?;
    for (i, (t, _)) in columns.iter().enumerate() {
        guide.write_with_format(10, i as u16, *t, &head)?;
    }
    for (i, row) in [
        ["Sari Lestari", "081200000001", "Brightening Serum", "28/12/2026 14:30"],
        ["Dewi Anggraini", "6281200000002", "Paket Day Cream dan Night Cream", "25/12/2026 09:15"],
        ["Rina Safitri", "+62 812-0000-0003", "Hair Boost Tonic", "25/11/2026 19:40"],
    ].iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            guide.write_with_format(11 + i as u32, c as u16, *v, &text)?;
        }
    }
    book.save("web/public/contoh-customer-whatsapp.xlsx")
}
