//! Sumber belanja, mengikuti saluran penjualan di ERP Seruni. Kunci dipakai di database dan URL, urutannya dipakai grafik.
//! Tampilan memakai daftar yang sama di web/src/lib/format.ts; uji di bawah menjaga keduanya tetap sama.
pub const CHANNELS: [(&str, &str); 10] = [
    ("shopee", "Shopee"), ("tiktok", "TikTok Shop"), ("tiktok2", "TikTok Shop 2"), ("lazada", "Lazada"), ("tokopedia", "Tokopedia"), ("blibli", "Blibli"),
    ("website", "Website"), ("retail", "WhatsApp Retail"), ("seller", "WhatsApp Seller"), ("lainnya", "Lainnya"),
];
pub fn label(key: &str) -> Option<&'static str> {
    CHANNELS.iter().find(|c| c.0 == key).map(|c| c.1)
}
pub fn position(key: &str) -> usize {
    CHANNELS.iter().position(|c| c.0 == key).unwrap_or(CHANNELS.len())
}
/// Nama yang dibaca pelanggan di isi pesan. Pembagian internal (toko kedua, retail, seller) tidak disebut.
pub fn public_name(key: &str) -> &'static str {
    match key {
        "tiktok2" => "TikTok Shop",
        "retail" | "seller" => "WhatsApp",
        "lainnya" => "toko online",
        _ => label(key).unwrap_or("toko online"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daftar_sama_dengan_tampilan() {
        let ts = include_str!("../web/src/lib/format.ts");
        let body = ts.split("export const CHANNEL: Record<string, string> = {").nth(1).unwrap().split('}').next().unwrap();
        let web: Vec<(&str, &str)> = body.split(',').filter_map(|p| p.split_once(':')).map(|(k, v)| (k.trim(), v.trim().trim_matches('\''))).collect();
        assert_eq!(web, CHANNELS);
    }

    #[test]
    fn nama_untuk_pelanggan() {
        assert_eq!([public_name("shopee"), public_name("tiktok2"), public_name("seller"), public_name("lainnya")], ["Shopee", "TikTok Shop", "WhatsApp", "toko online"]);
    }
}
