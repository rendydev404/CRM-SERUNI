//! Nomor HP Indonesia: 0812…, +62 812…, dan 62812-… adalah orang yang sama.

/// Kunci pelanggan: angka saja tanpa awalan 0 / 62. None bila nomornya tidak wajar (kosong, disensor, terlalu pendek).
pub fn key(raw: &str) -> Option<String> {
    // Disensor toko (08**…), atau rusak menjadi notasi ilmiah oleh Excel (6,28123E+12).
    if raw.contains('*') || raw.to_ascii_uppercase().contains("E+") {
        return None;
    }
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    let local = digits.strip_prefix("62").unwrap_or(&digits).trim_start_matches('0');
    (5..=20).contains(&local.len()).then(|| local.to_string())
}

/// Nomor untuk WhatsApp (62…). Hanya nomor seluler: diawali 8, panjang wajar.
pub fn whatsapp(raw: &str) -> Option<String> {
    key(raw).filter(|k| k.starts_with('8') && (9..=13).contains(&k.len())).map(|k| format!("62{k}"))
}

/// Potongan nomor yang diketik di kotak cari (minimal 3 angka), dicocokkan ke phone_key. None bila teksnya bukan nomor.
pub fn digits(text: &str) -> Option<String> {
    let d: String = text.chars().filter(char::is_ascii_digit).collect();
    let numeric = text.chars().all(|c| c.is_ascii_digit() || " +-()".contains(c));
    (numeric && d.len() >= 3).then(|| d.strip_prefix("62").unwrap_or(&d).trim_start_matches('0').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn satu_orang_dengan_banyak_cara_tulis() {
        for raw in ["0812 3456 7890", "+62 812-3456-7890", "6281234567890", "81234567890", "(0812) 34567890"] {
            assert_eq!(key(raw).as_deref(), Some("81234567890"), "{raw}");
        }
        assert_eq!(whatsapp("0812-3456-7890").as_deref(), Some("6281234567890"));
        for raw in ["", "-", "0", "0812****90", "021", "6.281234567E+12"] {
            assert_eq!(key(raw), None, "{raw}");
        }
        assert_eq!(whatsapp("0217654321"), None);
    }
}
