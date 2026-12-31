//! Pagar jawaban AI. Semuanya aturan pasti, bukan penilaian AI: yang tidak lolos tidak pernah terkirim.
use super::shopee::Model;

/// "Rp49.500", seperti admin menulisnya.
pub fn rupiah(n: i64) -> String {
    crate::wa::rupiah(n).replace(' ', "")
}

/// Satu produk seperti yang diberikan ke AI.
#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct Product {
    pub item_id: String,
    pub name: String,
    pub description: String,
    pub price: i64,
    /// Harga sebelum diskon. 0 = sedang tidak diskon.
    #[sqlx(default)]
    pub original: i64,
    pub stock: i32,
    #[sqlx(json)]
    pub models: Vec<Model>,
    pub url: String,
}
impl Product {
    /// "Seruni - Lip Serum" dari "Seruni - Lip Serum - Membantu Melembabkan Bibir [ 1 Pcs ]".
    pub fn short(&self) -> String {
        let pcs = self.name.rfind('[').map(|i| self.name[i..].split_inclusive(']').next().unwrap_or_default()).filter(|t| t.to_lowercase().contains("pcs")).map(|t| t.replace(' ', "")).unwrap_or_default();
        let name = self.name.replace('–', "-");
        // Penanda gudang di depan nama, bukan untuk pembeli.
        let name = name.trim_start().strip_prefix('[').and_then(|n| n.split_once(']')).filter(|n| n.0.to_lowercase().contains("toko")).map_or(name.as_str(), |n| n.1).trim().to_string();
        let cut = ["Membantu", "Untuk Membantu", "Untuk Mencerahkan", "Untuk Menyamarkan", "Mencerahkan dan", "Menyamarkan"].iter().filter_map(|w| name.find(w)).filter(|i| *i > 12).min().unwrap_or(name.len());
        let short = name[..cut].trim().trim_end_matches(['-', ',', '&']).trim().to_string();
        if pcs.is_empty() || short.contains('[') && short.to_lowercase().contains("pcs") { short } else { format!("{short} {pcs}") }
    }
    fn prices(&self) -> impl Iterator<Item = i64> + '_ {
        self.models.iter().map(|m| m.price).chain([self.price])
    }
    /// (tidak boleh untuk ibu hamil, tidak boleh untuk ibu menyusui), dari nama dan deskripsinya sendiri.
    pub fn unsafe_for(&self) -> (bool, bool) {
        let name = self.name.to_lowercase();
        let has = |w: &str| name.contains(w);
        // Larangan yang ditulis di deskripsi selalu berlaku, juga untuk produk baru yang belum ada di daftar.
        // Catatan tentang alpha arbutin juga ditulis di produk yang tidak memuatnya, sebagai saran memilih bahan lain.
        let arbutin = has("alpha ar") || has("alpha air");
        let banned = |who: &str| self.description.to_lowercase().split(['\n', '.']).any(|l| l.contains(who) && (arbutin || !l.contains("alpha arbutin")) && ["tidak disarankan", "tidak direkomendasikan", "tidak boleh", "tidak aman", "jangan"].iter().any(|w| l.contains(w)));
        let both = has("next level") && (has("night") || !has("day cream")) || arbutin || has("acne off") || has("see you acne") || has("hi glow");
        let pregnant = both || has("retinol") || has("level up") || has("calm balance") || banned("hamil") || banned("bumil");
        (pregnant, both || banned("menyusui") || banned("menyesui") || banned("menysui") || banned("busui"))
    }
}

fn has_word(text: &str, words: &[&str]) -> bool {
    let t = text.to_lowercase();
    t.split(|c: char| !c.is_alphanumeric()).any(|w| words.contains(&w))
}
const PREGNANT: &[&str] = &["hamil", "bumil", "promil", "kehamilan", "ibuhamil", "hamidun"];
const NURSING: &[&str] = &["busui", "menyusui", "asi", "menyusuin"];
/// Ada kata itu, dan bukan "tidak hamil" atau "ga lagi hamil atau menyusui".
fn claims(text: &str, topic: &[&str]) -> bool {
    let t = text.to_lowercase();
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut denied = vec![false; words.len()];
    for i in 0..words.len() {
        if PREGNANT.contains(&words[i]) || NURSING.contains(&words[i]) {
            let near = &words[i.saturating_sub(2)..i];
            denied[i] = near.iter().any(|w| ["tidak", "tdk", "ga", "gak", "gk", "nggak", "ngga", "enggak", "engga", "bukan"].contains(w))
                || i >= 2 && ["atau", "dan", "maupun"].contains(&words[i - 1]) && denied[i - 2];
            if topic.contains(&words[i]) && !denied[i] {
                return true;
            }
        }
    }
    false
}
pub fn about_pregnancy(t: &str) -> bool {
    claims(t, PREGNANT)
}
pub fn about_nursing(t: &str) -> bool {
    claims(t, NURSING)
}
/// Pertanyaan bumil atau busui dijawab "aman" tanpa menyebut produknya: larangan per produk jadi tidak bisa diperiksa.
pub fn vague_safety(reply: &str, asked: &str, named: bool) -> Option<String> {
    if named || !(about_pregnancy(asked) || about_nursing(asked)) {
        return None;
    }
    let mut t = reply.to_lowercase();
    for w in ["boleh tau", "boleh tahu", "boleh info", "boleh disebut", "boleh sebut", "bisa disebut", "bisa sebut", "bisa diinfo", "bisa info", "bisa kami bantu", "bisa dibantu", "tidak boleh", "tidak bisa", "tidak aman", "belum boleh", "belum bisa"] {
        t = t.replace(w, " ");
    }
    has_word(&t, &["aman", "boleh", "bisa", "cocok"]).then(|| "Untuk ibu hamil atau menyusui jangan bilang aman secara umum, karena ada produk sejenis yang dilarang. Sebut nama produk pastinya dan isi `produk`, atau tanyakan produk mana yang dimaksud.".into())
}

/// "kulit sensitif gampang kemerahan cocoknya apa?" dari calon pembeli, bukan keluhan setelah memakai.
fn shopping(t: &str) -> bool {
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    has(&["sensitif", "gampang", "mudah", "rekomendasi", "cocok", "aman", "bingung"]) && !has(&["pakai", "pake", "makek", "habis", "abis", "setelah", "jadi ", "jd ", "malah", "makin", "tambah", "sekarang"])
}

/// Urusan yang selalu ditangani orang. Hasilnya sebabnya.
pub fn needs_human(text: &str) -> Option<&'static str> {
    let t = text.to_lowercase();
    // "jangan sampai salah kirim ya" adalah pesan titipan, bukan komplain. "skin barrier rusak" adalah obrolan kulit.
    let any = |words: &[&str]| words.iter().any(|w| t.match_indices(w).any(|(i, _)| {
        let before: Vec<&str> = t[..i].split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).rev().take(4).collect();
        let warned = before.iter().any(|x| x.starts_with("jang") || x.starts_with("jng") || *x == "jgn") && ["salah kirim", "rusak", "bocor", "pecah", "tumpah", "penyok", "kurang satu", "kurang 1", "barang kurang"].contains(w);
        let skin = *w == "rusak" && before.first().is_some_and(|x| x.starts_with("barri") || x.starts_with("bari"));
        !warned && !skin
    }));
    if any(&["refund", "retur", "komplain", "pengembalian", "kembalikan", "kembaliin", "salah kirim", "barang kurang", "kurang satu", "kurang 1", "rusak", "bocor", "pecah", "tumpah", "penyok", "segel", "tidak sesuai", "ga sesuai", "gak sesuai", "uang saya", "penipu", "lapor"]) {
        Some("Komplain atau pengembalian barang")
    } else if any(&["batalkan", "batalin", "dibatal", "cancel", "ganti alamat", "ubah alamat", "salah alamat", "tukar"]) {
        Some("Pembatalan atau perubahan pesanan")
    } else if !shopping(&t) && any(&["gatal", "perih", "bengkak", "alergi", "iritasi", "melepuh", "bernanah", "breakout", "break out", "makin parah", "tambah parah", "makin banyak jerawat", "kemerahan", "terbakar", "panas di wajah"]) {
        Some("Reaksi kulit atau urusan medis")
    } else if any(&["mau bicara admin", "bicara dengan admin", "admin asli", "bukan bot", "ini bot", "ini robot"]) {
        Some("Minta dilayani orang")
    } else {
        None
    }
}

/// Semua nominal uang di teks: "Rp99.000", "99rb", "Rp 1,2 juta".
pub fn amounts(text: &str) -> Vec<i64> {
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut out, mut i) = (vec![], 0);
    while i < t.len() {
        if !t[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let from = i;
        while i < t.len() && (t[i].is_ascii_digit() || matches!(t[i], '.' | ',') && t.get(i + 1).is_some_and(char::is_ascii_digit)) {
            i += 1;
        }
        let raw: String = t[from..i].iter().collect();
        let after: String = t[i..].iter().skip_while(|c| **c == ' ').take_while(|c| c.is_alphabetic()).collect();
        let before: String = t[..from].iter().rev().skip_while(|c| **c == ' ' || **c == '.').take(2).collect();
        let scale = match after.as_str() { "rb" | "ribu" | "k" => 1_000.0, "jt" | "juta" => 1_000_000.0, _ => 0.0 };
        if scale > 0.0 {
            out.extend(raw.replace(',', ".").parse::<f64>().ok().map(|n| (n * scale).round() as i64));
        } else if before == "pr" {
            out.extend(raw.replace(['.', ','], "").parse::<i64>());
        }
    }
    out
}

/// Sebab jawaban ini tidak boleh dikirim. Kosong = lolos.
/// `about`: produk yang disebut AI. `asked`: pertanyaan pembeli yang belum dijawab. `orders`: nilai pesanan pembeli ini.
pub fn check(reply: &str, about: &[&Product], asked: &str, orders: &[i64]) -> Vec<String> {
    let (mut bad, t) = (vec![], reply.to_lowercase());
    let n = reply.chars().count();
    if n < 2 || n > 900 {
        bad.push("Panjang balasan harus 2 sampai 900 huruf.".into());
    }
    for a in amounts(reply) {
        // Total beberapa barang boleh disebut hanya bila sama dengan harga produk atau nilai pesanannya.
        if !about.iter().any(|p| p.prices().any(|x| x == a)) && !orders.contains(&a) {
            bad.push(format!("Nominal {} tidak ada di harga produk yang kamu sebut di `produk`. Pakai harga persis dari data.", rupiah(a)));
        }
    }
    if (t.contains("ready") || t.contains("tersedia") || t.contains("masih ada")) && !["tidak ready", "belum ready", "tidak tersedia", "belum tersedia", "kosong", "habis"].iter().any(|w| t.contains(w)) {
        bad.extend(about.iter().filter(|p| p.stock <= 0).map(|p| format!("{} sedang habis, jangan ditulis ready.", p.short())));
    }
    // Tautan produk memang memuat nama aplikasi dan nomor panjang, dan diperiksa sendiri di bawah.
    let plain = t.split_whitespace().filter(|w| !w.contains("http")).collect::<Vec<_>>().join(" ");
    if ["whatsapp", "telegram", "instagram", "tokopedia", "lazada", "transfer", "rekening", "dm kami", "no wa", "nomor wa"].iter().any(|w| t.contains(w)) || has_word(&plain, &["wa", "tiktok", "ig", "shopee", "oren", "tokped"]) || t.contains("toko hitam") || t.contains("toko orange") {
        bad.push("Jangan mengarahkan pembeli ke luar aplikasi ini atau menyebut aplikasi lain.".into());
    }
    if t.split_whitespace().any(|w| (w.contains("http") || w.contains("www.") || w.contains(".com") || w.contains(".id/")) && !about.iter().any(|p| !p.url.is_empty() && w.contains(&p.url.to_lowercase()))) {
        bad.push("Tautan hanya boleh tautan produk dari data.".into());
    }
    if t.contains("[toko") || has_word(&plain, &["anda"]) || ["asisten virtual", "terima kasih telah menghubungi", "atas ketidaknyamanan"].iter().any(|w| t.contains(w)) {
        bad.push("Terlalu kaku atau memuat label gudang. Tulis seperti admin: panggil \"bunda\", sebut diri \"kami\".".into());
    }
    if t.split(|c: char| !c.is_alphanumeric()).any(|w| w.strip_prefix('p').is_some_and(|n| !n.is_empty() && n.len() <= 4 && n.bytes().all(|b| b.is_ascii_digit()))) {
        bad.push("Kode seperti P12 hanya untuk `produk`. Di balasan tulis nama produknya.".into());
    }
    if plain.chars().collect::<Vec<_>>().windows(9).any(|w| w.iter().all(char::is_ascii_digit)) {
        bad.push("Jangan menulis nomor panjang.".into());
    }
    if ["menyembuhkan", "sembuh total", "dijamin", "pasti hilang", "pasti cerah", "pasti putih", "permanen", "100%", "tanpa efek samping", "instan", "obat jerawat", "sebagai ai", "saya ai", "language model", "system prompt"].iter().any(|w| t.contains(w)) {
        bad.push("Ada janji hasil, klaim obat, atau menyebut diri AI. Tulis seperlunya: \"membantu\".".into());
    }
    let both = format!("{asked} {reply}");
    let (pregnant, nursing) = (about_pregnancy(&both), about_nursing(&both));
    if pregnant || nursing {
        let warns = ["tidak bisa", "tidak boleh", "jangan", "belum bisa", "belum boleh", "tidak disarankan", "kecuali", "hindari", "tidak aman", "tidak dianjurkan"].iter().any(|w| t.contains(w));
        for p in about {
            let (no_pregnant, no_nursing) = p.unsafe_for();
            if (pregnant && no_pregnant || nursing && no_nursing) && !warns {
                bad.push(format!("{} TIDAK boleh untuk {}. Katakan tidak boleh, dan tawarkan yang lain.", p.short(), if pregnant && no_pregnant { "ibu hamil" } else { "ibu menyusui" }));
            }
        }
        if t.contains("semua produk") && !t.contains("kecuali") {
            bad.push("Jangan bilang semua produk aman untuk ibu hamil atau menyusui tanpa menyebut kecualinya.".into());
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(name: &str, price: i64, stock: i32, description: &str) -> Product {
        Product { item_id: "1".into(), name: name.into(), description: description.into(), price, stock, url: "https://shopee.co.id/product/1/1".into(), ..Default::default() }
    }
    #[test]
    fn nominal_di_teks() {
        assert_eq!(amounts("Harganya Rp99.000 ya, atau 2 pcs 149rb. Isi 10 gram, 1,2 juta"), [99_000, 149_000, 1_200_000]);
        assert_eq!(amounts("dipakai 2-3x seminggu, Rp 57.203,"), [57_203]);
    }
    #[test]
    fn harga_dan_stok_harus_benar() {
        let day = p("Seruni – Double Exclusive Day Cream – Membantu Mencerahkan Wajah [ 2 Pcs ]", 99_000, 470, "");
        assert!(check("Ready ya bunda, harganya Rp99.000🥰", &[&day], "", &[]).is_empty());
        assert_eq!(check("Ready ya bunda, harganya Rp89.000🥰", &[&day], "", &[]).len(), 1);
        assert_eq!(check("Masih ready bunda🥰", &[&p("Face Mist", 1, 0, "")], "", &[]).len(), 1);
        assert!(check("Mohon maaf sedang habis bunda, belum ready🥰", &[&p("Face Mist", 1, 0, "")], "", &[]).is_empty());
        assert_eq!(day.short(), "Seruni - Double Exclusive Day Cream [2Pcs]");
        assert_eq!(p("[TOKO 2] Seruni - Lip Serum - Membantu Melembabkan [ 1 Pcs ]", 1, 1, "").short(), "Seruni - Lip Serum [1Pcs]");
        assert_eq!(p("[PAKET SELLER] Paket Acne Glow – Membantu Merawat Kulit [ 4 Pcs ] Acid", 1, 1, "").short(), "[PAKET SELLER] Paket Acne Glow [4Pcs]");
        assert_eq!(p("[PAKET SELLER] Seruni – Paket Glowing Set – Membantu Mencerahkan – 5 Pcs", 1, 1, "").short(), "[PAKET SELLER] Seruni - Paket Glowing Set");
    }
    #[test]
    fn ibu_hamil_dan_menyusui() {
        let retinol = p("Seruni - Whitening Cream With Retinol - Untuk Membantu", 64_000, 9, "");
        assert_eq!(retinol.unsafe_for(), (true, false));
        assert_eq!(check("Aman bunda, boleh dipakai🥰", &[&retinol], "aman untuk bumil?", &[]).len(), 1);
        assert!(check("Aman untuk busui bunda🥰", &[&retinol], "busui boleh?", &[]).is_empty());
        assert!(check("Mohon maaf, tidak bisa untuk bumil ya bunda🥰", &[&retinol], "aku hamil", &[]).is_empty());
        // Produk baru yang larangannya hanya tertulis di deskripsinya.
        assert_eq!(p("Seruni - Produk Baru", 1, 1, "Perhatian: tidak disarankan untuk dipakai anak dibawah 3 tahun dan ibu hamil").unsafe_for(), (true, false));
        assert_eq!(p("Seruni - Crystal Whitening Powder - Alpha Arbutin 4% - 10 Gram", 1, 1, "").unsafe_for(), (true, true));
        assert_eq!(p("Seruni - Exclusive Day Cream", 1, 1, "Aman untuk Bumil dan Busui.").unsafe_for(), (false, false));
        assert_eq!(p("Seruni – Paket Next Level Glowing", 1, 1, "").unsafe_for(), (true, true));
        assert_eq!(p("Seruni - Double Day Cream Next Level Glowing", 1, 1, "").unsafe_for(), (false, false));
        assert_eq!(p("Seruni - Powder Niacinamide 7%", 1, 1, "Alpha Arbutin tidak direkomendasikan untuk ibu hamil dan menyusui").unsafe_for(), (false, false));
        assert_eq!(check("Semua produk aman bunda🥰", &[], "bumil aman?", &[]).len(), 1);
    }
    #[test]
    fn kode_katalog_tidak_bocor() {
        assert!(!check("yang ingin dipastikan P86 atau P65 bunda?🥰", &[], "", &[]).is_empty());
        assert!(check("Paket 4 pcs dan niacinamide 7% ya bunda🥰", &[], "", &[]).is_empty());
    }
    #[test]
    fn aman_harus_menyebut_produk() {
        for s in ["aman untuk busui ya bunda, paket acne boleh digunakan🥰", "aman ya bunda, produk dengan bahan Niacinamide boleh untuk ibu hamil🥰", "boleh bunda, ada lagi yang bisa kami bantu?🥰"] {
            assert!(vague_safety(s, "aman buat busui ga?", false).is_some(), "{s}");
        }
        assert!(vague_safety("boleh tau paket acne yang mana bunda?🥰", "paket acne aman buat busui?", false).is_none());
        assert!(vague_safety("tidak boleh untuk bumil ya bunda🥰", "retinol bumil?", false).is_none());
        assert!(vague_safety("Exclusive Day Cream aman bunda🥰", "bumil?", true).is_none());
        assert!(vague_safety("boleh bunda🥰", "boleh tiap hari?", false).is_none());
    }
    #[test]
    fn hamil_atau_tidak() {
        for (s, yes) in [("aku lagi hamil 5 bulan", true), ("ga hamil kak", false), ("tidak sedang hamil atau menyusui", false), ("aku busui kak", true), ("engga kak, tapi busui", true), ("gapapa kan kalo bumil?", true)] {
            assert_eq!(about_pregnancy(s) || about_nursing(s), yes, "{s}");
        }
    }
    #[test]
    fn keluar_aplikasi_dan_janji() {
        for s in ["Chat WA kami ya bunda", "Pesan di whatsapp bunda", "Buka www.toko.com bunda", "Hubungi 081234567890 bunda", "Dijamin putih bunda", "bisa cek toko oren kami ya bunda", "order di Shopee ya bunda", "Transfer dulu ya bunda"] {
            assert!(!check(s, &[], "", &[]).is_empty(), "{s}");
        }
        assert!(check("Boleh bunda, dipakai pagi dan malam ya🥰", &[], "", &[]).is_empty());
        let day = Product { url: "https://shopee.co.id/product/123456789/22943865153".into(), stock: 1, ..p("Day Cream", 1, 1, "") };
        assert!(check("berikut ya bunda🥰 https://shopee.co.id/product/123456789/22943865153", &[&day], "", &[]).is_empty());
        assert!(!check("berikut ya bunda🥰 https://shopee.co.id/product/1/999999999", &[&day], "", &[]).is_empty());
    }
    #[test]
    fn dioper_ke_orang() {
        for (s, yes) in [("botolnya bocor kak", true), ("mau refund", true), ("muka aku jadi gatal", true), ("bisa batalin pesanan?", true), ("ready kak?", false), ("cocok untuk kulit kering?", false), ("tlong jngan sampe salah kirim barang ya", false), ("skin barrier rusak pakai apa?", false), ("saya pakai cream dokter", false), ("kok salah kirim sih", true), ("bingung mau pesan yang mana, wajah saya sensitif dan gampang kemerahan", false), ("kulit sensitif, habis pakai ini kemerahan", true)] {
            assert_eq!(needs_human(s).is_some(), yes, "{s}");
        }
    }
}
