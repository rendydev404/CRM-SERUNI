//! Mengenali kolom, lalu mengubah baris berkas menjadi pesanan per pelanggan. Tanpa database, jadi mudah diuji.
use crate::phone;
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

/// Nomor kolom (mulai 0) untuk tiap data. None = tidak ada di berkas.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Mapping {
    pub phone: Option<usize>,
    pub name: Option<usize>,
    pub order_no: Option<usize>,
    pub ordered_at: Option<usize>,
    pub status: Option<usize>,
    pub product: Option<usize>,
    pub sku: Option<usize>,
    pub qty: Option<usize>,
    pub total: Option<usize>,
    pub city: Option<usize>,
    pub address: Option<usize>,
}

// Judul kolom yang dikenal, sudah dinormalkan (huruf kecil dan angka saja), yang paling tepat di depan.
const PHONE: &[&str] = &["notelepon", "nomortelepon", "phone", "phonenumber", "nohp", "nomorhp", "hp", "telepon", "notelp", "nowa", "nomorwa", "whatsapp", "nowhatsapp", "nomorwhatsapp", "nomortelpon", "notelpon", "telpon", "nomortelp", "telp", "wa", "recipientphone", "shippingphone", "customerphone"];
const NAME: &[&str] = &["namapenerima", "recipient", "recipientname", "penerima", "namapelanggan", "customername", "namapembeli", "namacustomer", "namapemesan", "pemesan", "nama", "name", "shippingname", "usernamepembeli", "buyerusername", "namapenggunapembeli"];
const ORDER_NO: &[&str] = &["nopesananerp", "nopesanan", "orderid", "idpesanan", "nomorpesanan", "ordersn", "ordernumber", "noorder", "invoice", "nomorinvoice", "noinvoice"];
const ORDERED_AT: &[&str] = &["waktupesanandibuat", "createdtime", "waktudibuat", "ordercreationtime", "tanggalpesanan", "tanggalorder", "orderdate", "createtime", "waktupesan", "waktupesanan", "waktuorder", "tanggalpesan", "tglpesanan", "tglpesan", "tglorder", "tanggalbeli", "tanggalpembelian", "tanggaltransaksi", "tanggalpembayaran", "tanggal", "date"];
const STATUS: &[&str] = &["statuspesanan", "orderstatus", "statusterakhir", "status"];
const PRODUCT: &[&str] = &["namaproduk", "productname", "itemname", "produk", "product", "namabarang", "barang", "pemesanan", "produkyangdibeli", "pesanan", "orderan"];
const SKU: &[&str] = &["nomorreferensisku", "sellersku", "skupenjual", "skureferenceno", "nomorsku", "sku"];
const QTY: &[&str] = &["jumlah", "quantity", "qty", "jumlahprodukdibeli", "kuantitas"];
const TOTAL: &[&str] = &["totalpembayaran", "orderamount", "totalpesanan", "jumlahpesanan", "totalpenjualan", "grandtotal", "totalbelanja", "totalharga", "paidprice", "total", "gross", "transaksiorder", "nilaiproduk"];
const CITY: &[&str] = &["kotakabupaten", "regencyandcity", "kabupatenkota", "kota", "city", "shippingcity"];
const ADDRESS: &[&str] = &["alamatpengiriman", "detailaddress", "alamatlengkap", "alamat", "shippingaddress", "address"];

/// Judul kolom yang nilainya per barang: selalu dijumlahkan, walau kebetulan sama di semua baris.
const PER_ITEM: &[&str] = &["paidprice", "unitprice", "totalhargaproduk", "productsubtotal", "skusubtotalafterdiscount", "subtotalskusetelahdiskon"];

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase()
}

pub fn guess(header: &[String]) -> Mapping {
    let cols: Vec<String> = header.iter().map(|h| norm(h)).collect();
    let find = |names: &[&str]| names.iter().find_map(|n| cols.iter().position(|c| c == n));
    // "ORDER ID" di sheet retail/seller sering berisi tanggal, jadi tidak boleh dipakai menggabungkan baris.
    let order_no = if sheet(&cols).is_some() { find(&ORDER_NO[..1]) } else { find(ORDER_NO) };
    Mapping {
        phone: find(PHONE), name: find(NAME), order_no, ordered_at: find(ORDERED_AT), status: find(STATUS), product: find(PRODUCT),
        sku: find(SKU), qty: find(QTY), total: find(TOTAL), city: find(CITY), address: find(ADDRESS),
    }
}

pub fn per_item(header: &[String], m: &Mapping) -> bool {
    m.total.and_then(|c| header.get(c)).is_some_and(|h| PER_ITEM.contains(&norm(h).as_str()))
}

/// Berapa kolom yang dikenal di baris ini. Dipakai mencari baris judul.
pub fn score(row: &[String]) -> usize {
    let m = guess(row);
    [m.phone, m.name, m.order_no, m.ordered_at, m.status, m.product, m.sku, m.qty, m.total, m.city, m.address].iter().flatten().count()
}

/// Sheet admin atau ekspor "CRM / WhatsApp" dari ERP: retail (eceran) atau seller (grosir).
fn sheet(cols: &[String]) -> Option<&'static str> {
    let has = |n: &str| cols.iter().any(|c| c == n);
    if !has("pemesanan") {
        None
    } else if has("akun") || has("feecod") || has("subsidiongkir") {
        Some("retail")
    } else {
        (has("class") || has("nilaiproduk") || has("cashback")).then_some("seller")
    }
}

/// Sumber belanja dari nama berkas dan judul kolomnya, sebagai tebakan awal.
pub fn guess_channel(header: &[String], file_name: &str) -> &'static str {
    let cols: Vec<String> = header.iter().map(|h| norm(h)).collect();
    let has = |n: &str| cols.iter().any(|c| c == n);
    if let Some(key) = sheet(&cols) {
        return key;
    }
    let file = file_name.to_lowercase();
    // "TikTok Shop 2.csv" adalah toko kedua, "tiktok 2026-12.csv" bukan.
    let words: Vec<&str> = file.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let digit = |i: usize| words.get(i).is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()));
    let second = |i: usize| words.get(i) == Some(&"2") && !digit(i + 1); // "tiktok-2-12-2026" adalah tanggal
    if words.iter().enumerate().any(|(i, w)| matches!(*w, "tiktok2" | "tiktokshop2") || matches!(*w, "tiktok" | "tiktokshop") && (second(i + 1) || words.get(i + 1) == Some(&"shop") && second(i + 2))) {
        return "tiktok2";
    }
    for key in ["tokopedia", "lazada", "blibli", "tiktok", "shopee", "website"] {
        if file.contains(key) {
            return key;
        }
    }
    if file.contains("whatsapp") {
        return "retail";
    }
    if has("ordersubstatus") || has("buyerusername") && has("skuid") {
        "tiktok"
    } else if has("usernamepembeli") || has("nomorreferensisku") || has("waktupesanandibuat") {
        "shopee"
    } else if has("lazadaid") || has("lazadasku") || has("paidprice") {
        "lazada"
    } else {
        "lainnya"
    }
}

pub fn money(raw: &str) -> i64 {
    let s: String = raw.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',')).collect();
    // Dua angka terakhir setelah titik/koma adalah sen ("150.000,00"); tiga angka adalah ribuan ("150.000").
    let s = match s.rfind(['.', ',']) {
        Some(i) if s.len() - i <= 3 => &s[..i],
        _ => &s[..],
    };
    s.chars().filter(char::is_ascii_digit).take(12).collect::<String>().parse().unwrap_or(0)
}

/// Nama bulan Inggris atau Indonesia, singkatan atau lengkap.
fn month(word: &str) -> Option<u32> {
    let w: String = word.to_lowercase().chars().take(3).collect();
    if word.len() < 3 {
        return None;
    }
    [["jan", "jan"], ["feb", "feb"], ["mar", "mar"], ["apr", "apr"], ["may", "mei"], ["jun", "jun"], ["jul", "jul"], ["aug", "agu"], ["sep", "sep"], ["oct", "okt"], ["nov", "nov"], ["dec", "des"]]
        .iter().position(|m| m.contains(&w.as_str())).map(|i| i as u32 + 1)
}

/// Jam di berkas adalah jam toko (WIB). Tanggal bergaris miring dibaca hari/bulan/tahun.
pub fn time(raw: &str) -> Option<DateTime<Utc>> {
    let s = raw.trim();
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Some(t.with_timezone(&Utc));
    }
    let mut words = s.split([' ', 'T', ',']).filter(|w| !w.is_empty());
    let mut date = words.next()?.to_string();
    // "02 Dec 2026 14:05" atau "2 Desember 2026": nama bulan menjadi angka dulu.
    if date.len() <= 2 && date.chars().all(|c| c.is_ascii_digit()) {
        date = format!("{date}-{}-{}", month(words.next()?)?, words.next()?);
    } else if let [d, m, y] = date.split('-').collect::<Vec<_>>()[..]
        && let Some(m) = month(m)
    {
        date = format!("{d}-{m}-{y}");
    }
    let clock = words.next().unwrap_or("");
    let n: Vec<u32> = date.split(['-', '/', '.']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [a, b, c] = n[..] else { return None };
    let date = if a > 31 {
        NaiveDate::from_ymd_opt(a as i32, b, c)
    } else {
        let y = if c < 100 { 2000 + c } else { c } as i32;
        NaiveDate::from_ymd_opt(y, b, a).or_else(|| NaiveDate::from_ymd_opt(y, a, b))
    }?;
    let hm: Vec<u32> = clock.split([':', '.']).filter_map(|p| p.trim().parse().ok()).collect();
    let at: NaiveDateTime = date.and_hms_opt(*hm.first().unwrap_or(&0), *hm.get(1).unwrap_or(&0), 0)?;
    let at = FixedOffset::east_opt(7 * 3600)?.from_local_datetime(&at).single()?.with_timezone(&Utc);
    // Tanggal ngawur (tahun 1900, jauh di masa depan) lebih baik dianggap tidak terbaca.
    (at.timestamp() > 946_684_800 && at <= Utc::now() + chrono::Duration::days(1)).then_some(at)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Ok,
    Cancelled,
    Unpaid,
}
fn state(raw: &str) -> State {
    let s = raw.to_lowercase();
    // Shopee: "Pesanan diterima, namun Pembeli masih dapat mengajukan pengembalian hingga …" adalah pesanan yang berhasil.
    if s.starts_with("pesanan diterima") || s.contains("dapat mengajukan pengembalian") {
        State::Ok
    } else if ["batal", "cancel", "pengembalian", "refund", "return", "failed", "gagal"].iter().any(|w| s.contains(w)) {
        State::Cancelled
    } else if ["unpaid", "belum bayar", "belum dibayar", "menunggu pembayaran"].iter().any(|w| s.contains(w)) {
        State::Unpaid
    } else {
        State::Ok
    }
}

#[derive(Debug, Clone)]
pub struct Item {
    pub sku: String,
    pub name: String,
    pub qty: i32,
}
#[derive(Debug, Clone)]
pub struct ParsedOrder {
    /// None = berkas hanya berisi data pelanggan, tanpa pesanan.
    pub order_no: Option<String>,
    /// None = berkasnya tidak memuat tanggal pesanan ini.
    pub ordered_at: Option<DateTime<Utc>>,
    pub total: i64,
    pub items: Vec<Item>,
    pub phone_key: String,
    pub phone: String,
    pub name: String,
    pub city: String,
    pub address: String,
}
impl ParsedOrder {
    pub fn summary(&self) -> String {
        summary(&self.items)
    }
}
/// "Serum x2, Sabun"
pub fn summary(items: &[Item]) -> String {
    let s = items.iter().map(|i| if i.qty > 1 { format!("{} x{}", i.name, i.qty) } else { i.name.clone() }).collect::<Vec<_>>().join(", ");
    s.chars().take(300).collect()
}

#[derive(Debug, Default, Clone, Serialize, TS)]
#[ts(export)]
pub struct Skipped {
    /// Nomor disensor oleh toko online (08**…).
    pub masked: u32,
    pub no_phone: u32,
    pub bad_phone: u32,
    pub unpaid: u32,
    /// Tanggal ada kolomnya tetapi tidak terbaca.
    pub bad_date: u32,
}
impl Skipped {
    pub fn total(&self) -> u32 {
        self.masked + self.no_phone + self.bad_phone + self.unpaid + self.bad_date
    }
}

fn hash(parts: &[&str]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(&Sha256::digest(parts.join("|"))[..8])
}

#[derive(Debug, Default)]
pub struct Parsed {
    pub orders: Vec<ParsedOrder>,
    /// Nomor pesanan yang batal. Cukup nomornya: toko sering menyensor nomor HP setelah pesanan dibatalkan.
    pub cancelled: Vec<String>,
    pub skipped: Skipped,
}

/// Angka panjang yang sudah rusak karena berkasnya disimpan ulang dari Excel: 5,83812E+17.
fn broken_number(s: &str) -> bool {
    s.to_ascii_uppercase().split_once("E+").is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && a.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') && b.chars().all(|c| c.is_ascii_digit()))
}

/// Baris dengan nomor pesanan yang sama digabung menjadi satu pesanan. Hitungan `Skipped` per pesanan, bukan per baris.
/// `per_item`: kolom total berisi nilai per barang (lihat PER_ITEM).
pub fn parse(rows: &[Vec<String>], m: &Mapping, per_item: bool) -> Result<Parsed, String> {
    let get = |r: &[String], c: Option<usize>| c.and_then(|c| r.get(c)).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut groups: Vec<Vec<&Vec<String>>> = vec![];
    let mut by_no: HashMap<String, usize> = HashMap::new();
    for r in rows {
        let no = get(r, m.order_no);
        if broken_number(&no) {
            return Err(format!("Nomor pesanan di berkas ini rusak ({no}) karena disimpan ulang dari Excel. Unduh ulang dari toko, lalu unggah tanpa membukanya di Excel."));
        }
        // Baris penjelasan kolom milik TikTok ("Platform unique order ID.") bukan pesanan.
        if no.split_whitespace().count() > 2 {
            continue;
        }
        if no.is_empty() {
            groups.push(vec![r]);
        } else if let Some(i) = by_no.get(&no) {
            groups[*i].push(r);
        } else {
            by_no.insert(no, groups.len());
            groups.push(vec![r]);
        }
    }

    let (mut out, mut cancelled, mut skip) = (vec![], vec![], Skipped::default());
    let mut seen_auto = HashMap::new();
    for g in groups {
        let first = |c: Option<usize>| g.iter().map(|r| get(r, c)).find(|v| !v.is_empty() && v != "-").unwrap_or_default();
        let st = state(&first(m.status));
        if st == State::Unpaid {
            skip.unpaid += 1;
            continue;
        }
        if st == State::Cancelled {
            let no = first(m.order_no);
            if !no.is_empty() {
                cancelled.push(no.chars().take(80).collect());
            }
            continue;
        }
        let phone_raw = first(m.phone);
        if phone_raw.is_empty() {
            skip.no_phone += 1;
            continue;
        }
        if phone_raw.contains('*') {
            skip.masked += 1;
            continue;
        }
        // Hanya nomor seluler: tujuan utama data ini adalah WhatsApp.
        let (Some(phone_key), Some(phone)) = (phone::key(&phone_raw), phone::whatsapp(&phone_raw)) else {
            skip.bad_phone += 1;
            continue;
        };
        let date_raw = first(m.ordered_at);
        let ordered_at = time(&date_raw);
        if !date_raw.is_empty() && ordered_at.is_none() {
            skip.bad_date += 1;
            continue;
        }
        let items: Vec<Item> = g.iter().filter_map(|r| {
            let (name, sku) = (get(r, m.product), get(r, m.sku));
            let name = if name.is_empty() { sku.clone() } else { name };
            (!name.is_empty()).then(|| Item { sku: sku.chars().take(80).collect(), name: name.chars().take(200).collect(), qty: money(&get(r, m.qty)).clamp(1, 100_000) as i32 })
        }).collect();
        // Total pesanan biasanya diulang di tiap baris produk; bila berbeda-beda berarti nilainya per produk dan dijumlahkan.
        let totals: Vec<i64> = g.iter().map(|r| money(&get(r, m.total))).collect();
        let total = if !per_item && totals.iter().all(|t| *t == totals[0]) { totals[0] } else { totals.iter().sum() };

        let mut order_no = first(m.order_no);
        if order_no.is_empty() && (ordered_at.is_some() || total > 0 || !items.is_empty()) {
            // Tanpa nomor pesanan: kunci dari isinya, supaya berkas yang sama diimpor dua kali tidak menjadi dobel.
            let key = hash(&[&phone_key, &date_raw, &total.to_string(), &items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join("+")]);
            let n = seen_auto.entry(key.clone()).and_modify(|n| *n += 1).or_insert(1);
            order_no = if *n > 1 { format!("AUTO-{key}-{n}") } else { format!("AUTO-{key}") };
        }
        let name = first(m.name);
        out.push(ParsedOrder {
            order_no: (!order_no.is_empty()).then(|| order_no.chars().take(80).collect()),
            ordered_at,
            total, items, phone_key,
            phone: format!("0{}", &phone[2..]),
            name: if name.is_empty() || name.contains('*') { "Customer".into() } else { name.chars().take(120).collect() },
            city: first(m.city).chars().take(80).collect(),
            address: Some(first(m.address)).filter(|a| !a.contains("**")).unwrap_or_default().chars().take(400).collect(),
        });
    }
    Ok(Parsed { orders: out, cancelled, skipped: skip })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows(s: &[&[&str]]) -> Vec<Vec<String>> {
        s.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect()
    }

    #[test]
    fn mengenali_kolom_shopee_dan_tiktok() {
        let shopee: Vec<String> = ["No. Pesanan", "Status Pesanan", "Waktu Pesanan Dibuat", "Nama Produk", "Nomor Referensi SKU", "Jumlah", "Total Pembayaran", "Username (Pembeli)", "Nama Penerima", "No. Telepon", "Alamat Pengiriman", "Kota/Kabupaten"].map(String::from).to_vec();
        let m = guess(&shopee);
        assert_eq!((m.order_no, m.status, m.ordered_at, m.product, m.sku), (Some(0), Some(1), Some(2), Some(3), Some(4)));
        assert_eq!((m.qty, m.total, m.name, m.phone, m.address, m.city), (Some(5), Some(6), Some(8), Some(9), Some(10), Some(11)));
        assert_eq!(guess_channel(&shopee, "Order.all.xlsx"), "shopee");
        let tiktok: Vec<String> = ["Order ID", "Order Status", "Order Substatus", "SKU ID", "Seller SKU", "Product Name", "Quantity", "Order Amount", "Created Time", "Buyer Username", "Recipient", "Phone #", "Regency and City", "Detail Address"].map(String::from).to_vec();
        let m = guess(&tiktok);
        assert_eq!((m.order_no, m.phone, m.name, m.total, m.sku, m.city), (Some(0), Some(11), Some(10), Some(7), Some(4), Some(12)));
        assert_eq!(guess_channel(&tiktok, "pesanan.csv"), "tiktok");
    }

    #[test]
    fn uang_dan_waktu() {
        for (s, n) in [("150.000", 150_000), ("Rp 1.250.000,00", 1_250_000), ("150000.0", 150_000), ("IDR 99,000", 99_000), ("", 0), ("-", 0)] {
            assert_eq!(money(s), n, "{s}");
        }
        let at = |s: &str| time(s).map(|t| t.format("%Y-%m-%d %H:%M").to_string());
        assert_eq!(at("2026-11-02 14:05").as_deref(), Some("2026-11-02 07:05"));
        assert_eq!(at("02/11/2026 14:05:33").as_deref(), Some("2026-11-02 07:05"));
        assert_eq!(at("11/25/2026").as_deref(), Some("2026-11-24 17:00"));
        assert_eq!(at("02 Dec 2026 14:05").as_deref(), Some("2026-12-02 07:05"));
        assert_eq!(at("2 Desember 2026").as_deref(), Some("2026-12-01 17:00"));
        assert_eq!(at("02-Agu-2026 07:00").as_deref(), Some("2026-08-02 00:00"));
        for s in ["", "besok", "2", "12 kali beli", "2099-01-01", "1899-12-30", "99/99/2026"] {
            assert_eq!(at(s), None, "{s}");
        }
    }

    #[test]
    fn baris_digabung_dan_yang_tidak_layak_dilewati() {
        let m = Mapping { order_no: Some(0), status: Some(1), phone: Some(2), name: Some(3), product: Some(4), qty: Some(5), total: Some(6), ordered_at: Some(7), ..Default::default() };
        let r = parse(&rows(&[
            &["Platform unique order ID.", "", "", "", "", "", "", ""],
            &["A1", "Selesai", "+62 812-3456-7890", "Sari", "Serum", "2", "150.000", "2026-11-02"],
            &["A1", "Selesai", "+62 812-3456-7890", "Sari", "Sabun", "1", "150.000", "2026-11-02"],
            &["A2", "Selesai", "(+62)812****90", "S***i", "Serum", "1", "99.000", "2026-11-02"],
            &["A3", "Belum Bayar", "081200001111", "Tono", "Serum", "1", "99.000", "2026-11-02"],
            &["A4", "Dibatalkan", "081200002222", "Tini", "Serum", "1", "99.000", "2026-11-02"],
            &["A5", "Selesai", "", "Tanpa Nomor", "Serum", "1", "99.000", "2026-11-02"],
            &["A6", "Selesai", "0217654321", "Kantor", "Serum", "1", "99.000", "2026-11-02"],
            &["A7", "Selesai", "081200003333", "Rudi", "Serum", "1", "99.000", "kapan ya"],
            &["A8", "Pesanan diterima, namun Pembeli masih dapat mengajukan pengembalian hingga 2026-12-30", "081200004444", "Sari", "Serum", "1", "99.000", "2026-11-02"],
            &["A9", "Dibatalkan", "0812****44", "", "Serum", "1", "99.000", ""],
        ]), &m, false).unwrap();
        let (o, s) = (r.orders, r.skipped);
        assert_eq!((o.len(), r.cancelled), (2, vec!["A4".to_string(), "A9".to_string()]));
        assert_eq!((o[0].total, o[0].summary().as_str(), o[0].phone.as_str(), o[0].phone_key.as_str()), (150_000, "Serum x2, Sabun", "081234567890", "81234567890"));
        assert_eq!(o[1].name, "Sari", "diterima dan masih bisa retur bukan batal");
        assert_eq!((s.masked, s.no_phone, s.bad_phone, s.unpaid, s.bad_date, s.total()), (1, 1, 1, 1, 1, 5));
    }

    #[test]
    fn tanpa_nomor_pesanan() {
        let m = Mapping { phone: Some(0), name: Some(1), product: Some(2), ..Default::default() };
        let data = rows(&[&["081200001111", "Sari", "Serum"], &["081200001111", "Sari", "Serum"], &["081200002222", "Tini", ""]]);
        let a = parse(&data, &m, false).unwrap().orders;
        assert_ne!(a[0].order_no, a[1].order_no);
        assert_eq!(a[2].order_no, None);
        assert_eq!(parse(&data, &m, false).unwrap().orders[0].order_no, a[0].order_no, "berkas yang sama menghasilkan kunci yang sama");
    }

    #[test]
    fn harga_per_barang_dan_nomor_rusak() {
        let header: Vec<String> = ["orderNumber", "customerPhone", "paidPrice"].map(String::from).to_vec();
        let m = guess(&header);
        assert_eq!(guess_channel(&header, "x.csv"), "lazada");
        let data = rows(&[&["L1", "081200001111", "84000.00"], &["L1", "081200001111", "84000.00"]]);
        assert_eq!(parse(&data, &m, per_item(&header, &m)).unwrap().orders[0].total, 168_000);
        assert!(parse(&rows(&[&["5,83812E+17", "081200001111", "1"]]), &m, false).unwrap_err().contains("Excel"));
    }

    #[test]
    fn mengenali_sumber_seperti_di_erp() {
        let h = |t: &str| t.split(',').map(String::from).collect::<Vec<_>>();
        let umum = h("Order ID,Recipient,Phone #");
        for (file, key) in [("Pesanan TikTok Shop.csv", "tiktok"), ("Pesanan TikTok Shop 2.csv", "tiktok2"), ("tiktok2 des.csv", "tiktok2"), ("tiktok 2026-12.csv", "tiktok"), ("tiktok-2-12-2026.csv", "tiktok"), ("blibli.xlsx", "blibli"), ("Pesanan website.csv", "website"), ("data.csv", "lainnya")] {
            assert_eq!(guess_channel(&umum, file), key, "{file}");
        }
        // Judul kolom ekspor CRM / WhatsApp dari ERP.
        let retail = h("NO,TANGGAL ORDER,ORDER ID,PICK UP,AKUN,CS,FW,PEMESANAN,NAMA,ALAMAT,PROV,KOTA,KECAMATAN,KODE POS,NO HP,EKSPEDISI,METODE BAYAR,GROSS,NET,SUBSIDI ONGKIR,ONGKIR,FEE COD,STATUS,NO PESANAN ERP");
        let m = guess(&retail);
        assert_eq!((guess_channel(&retail, "ekspor.xlsx"), m.order_no, m.ordered_at, m.product, m.name, m.city, m.phone, m.total), ("retail", Some(23), Some(1), Some(7), Some(8), Some(11), Some(14), Some(17)));
        let seller = h("NO,TANGGAL,NAMA,FW,PEMESANAN,ALAMAT,KODE POS,NO HP,BANK,CASHBACK,ONGKIR,NET,CLASS,TRANSAKSI ORDER,NILAI PRODUK");
        let m = guess(&seller);
        assert_eq!((guess_channel(&seller, "sheet.xlsx"), m.order_no, m.ordered_at, m.total), ("seller", None, Some(1), Some(13)));
        // Sheet mentah tanpa nomor ERP: ORDER ID (sering tanggal) tidak dipakai, supaya orang berbeda tidak tergabung.
        assert_eq!(guess(&retail[..23]).order_no, None);
    }
}
