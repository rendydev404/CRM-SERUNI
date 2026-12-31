//! Mencocokkan produk TikTok dengan produk Shopee yang sama, supaya deskripsinya bisa dipakai. Lebih baik tanpa deskripsi daripada deskripsi produk lain.
use std::collections::BTreeSet;

/// Rangkaian yang isinya berbeda walau namanya mirip. Harus sama-sama ada, atau sama-sama tidak ada.
const LINES: &[&str] = &["acne", "acne calm", "acne off", "next level", "level up", "retinol", "arbutin", "niacinamide 7", "exclusive", "body", "lip", "night", "day", "toner", "facial", "cleanser", "anti aging", "vitamin c", "dark spot", "sun protection", "calming", "tone up", "pearl", "soft cream", "hydra lock", "floral", "angle", "velora", "alora", "mist", "essence", "powder"];

fn plain(name: &str) -> String {
    let mut t = name.to_lowercase().replace(['–', '-'], " ");
    // Label promo di depan: "[TOKO 2]", "( SPECIAL … )".
    for (open, close) in [('[', ']'), ('(', ')')] {
        while let Some(i) = t.find(open) {
            let Some(j) = t[i..].find(close) else { break };
            t.replace_range(i..=i + j, " ");
        }
    }
    let t = t.replace("sunscreen", "sun protection cream").replace("suncreen", "sun protection cream").replace("darkspot", "dark spot").replace("vit c", "vitamin c").replace("brightella", "brightening").replace("moisturizing", "moisturizer").replace("angel", "angle");
    // Kalimat manfaat di belakang nama bukan bagian namanya.
    let cut = ["membantu", "untuk ", "mencerahkan", "menyamarkan", "merawat", "meratakan", "melindungi"].iter().filter_map(|w| t.find(w)).filter(|i| *i > 12).min().unwrap_or(t.len());
    t[..cut].split(|c: char| !c.is_alphanumeric() && c != '%').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}
fn words(plain: &str) -> BTreeSet<&str> {
    plain.split(' ').filter(|w| !["seruni", "dan", "with", "pcs", "isi", "item", "ekonomis", "1", "gram", "satuan", "seller", "skincare"].contains(w)).collect()
}
/// 0 sampai 1, atau None bila rangkaiannya berbeda.
fn likeness(a: &str, b: &str) -> Option<f32> {
    if LINES.iter().any(|l| a.contains(l) != b.contains(l)) {
        return None;
    }
    let (x, y) = (words(a), words(b));
    let same = x.intersection(&y).count() as f32;
    Some(same / x.union(&y).count().max(1) as f32).filter(|s| *s >= 0.5)
}
/// Untuk tiap nama, urutan produk di `known` yang sama.
pub fn find(names: &[String], known: &[String]) -> Vec<Option<usize>> {
    let known: Vec<String> = known.iter().map(|n| plain(n)).collect();
    names.iter().map(|n| {
        let n = plain(n);
        known.iter().enumerate().filter_map(|(i, k)| Some((likeness(&n, k)?, i))).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|b| b.1)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hanya_yang_benar_benar_sama() {
        let known: Vec<String> = ["Seruni - Day Cream Next Level Glowing - Membantu Mencerahkan Kulit [ 1 Pcs ]", "Seruni – Acne Glow Day Cream – Membantu Merawat Kulit Berjerawat [ 1 Pcs ]", "Seruni – Exclusive Day Cream – Membantu Mencerahkan [ 1 Pcs ]", "Seruni - Brightening Tone Up Moisturizing - Soft Cream - Lotion Tone Up [ 1 Pcs ]", "Seruni - Sun Protection Cream - Membantu Mencerahkan"].map(String::from).into();
        let ask = |n: &str| find(&[n.to_string()], &known)[0];
        assert_eq!(ask("Seruni – Acne Glow Day Cream – Mencerahkan dan Meratakan Warna Kulit – [ 1 Pcs ]"), Some(1));
        assert_eq!(ask("[TOKO 2] Seruni – Exclusive Day Cream – Membantu"), Some(2));
        assert_eq!(ask("( SPECIAL SERUNI X NAJLA ) Seruni - Sunscreen - Membantu"), Some(4));
        assert_eq!(ask("Seruni - EAU DE PARFUME GOLDEN AURA - [ 1 PCS ]"), None);
        assert_eq!(ask("Seruni - Night Cream Next Level Glowing [ 1 Pcs ]"), None);
    }
}
