//! Membaca .csv / .xlsx menjadi baris teks. Angka panjang (nomor HP, nomor pesanan) tidak boleh berubah menjadi notasi ilmiah.
use calamine::{Data, Reader, Xlsx};
use std::io::{Cursor, Read};

pub const MAX_ROWS: usize = 50_000;
const MAX_COLS: usize = 200;
/// Isi .xlsx setelah diekstrak. Berkas 20 MB yang wajar jauh di bawah ini; yang melewatinya sengaja dibuat untuk memenuhi memori.
const MAX_UNPACKED: u64 = 300 << 20;

pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn cell(d: &Data) -> String {
    match d {
        Data::Empty | Data::Error(_) => String::new(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{f:.0}"),
        Data::DateTime(t) => t.as_datetime().map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_default(),
        other => other.to_string(),
    }
}

/// Sel dirapikan: tanpa BOM, spasi tepi, dan tanda kutip tunggal yang dipasang Excel di depan angka.
fn tidy(s: &str) -> String {
    s.trim_start_matches('\u{feff}').trim().trim_start_matches('\'').trim().chars().filter(|c| *c != '\0').take(1000).collect()
}

fn read_xlsx(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let bad = || "Berkas Excel tidak bisa dibuka. Simpan ulang sebagai .xlsx atau .csv.".to_string();
    // Dihitung dari hasil ekstrak sungguhan, bukan ukuran yang tertulis di dalam berkas.
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad())?;
    let mut left = MAX_UNPACKED;
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(|_| bad())?;
        left = left.saturating_sub(std::io::copy(&mut file.take(left), &mut std::io::sink()).map_err(|_| bad())?);
        if left == 0 {
            return Err("Isi berkas Excel ini terlalu besar. Ekspor per rentang tanggal yang lebih pendek.".into());
        }
    }
    let mut book: Xlsx<_> = Xlsx::new(Cursor::new(bytes)).map_err(|_| bad())?;
    // Lembar dengan baris terbanyak: ekspor toko kadang punya lembar petunjuk di depan. Sel dibaca satu per satu, jadi satu sel
    // nyasar di kolom paling ujung tidak membuat seluruh kotak kosong di antaranya ikut memakan memori.
    let mut best: Vec<Vec<String>> = vec![];
    for name in book.sheet_names() {
        // Lembar petunjuk di berkas contoh kita berisi customer contoh, yang tidak boleh ikut terimpor.
        if name.trim().to_lowercase().starts_with("petunjuk") {
            continue;
        }
        let Ok(mut cells) = book.worksheet_cells_reader(&name) else { continue };
        let (mut rows, mut at): (Vec<Vec<String>>, _) = (vec![], None);
        while let Some(c) = cells.next_cell().map_err(|_| bad())? {
            let ((row, col), text) = (c.get_position(), cell(&c.get_value().clone().into()));
            if text.is_empty() || col as usize >= MAX_COLS {
                continue;
            }
            if at != Some(row) {
                at = Some(row);
                rows.push(vec![]);
                if rows.len() > MAX_ROWS + 20 {
                    return Err(too_long());
                }
            }
            if let Some(r) = rows.last_mut() {
                r.resize(r.len().max(col as usize + 1), String::new());
                r[col as usize] = text;
            }
        }
        if rows.len() > best.len() {
            best = rows;
        }
    }
    Ok(best)
}

fn read_csv(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    // CSV dari Excel lama sering bukan UTF-8: huruf di luar ASCII dibaca sebagai Latin-1.
    let text = String::from_utf8(bytes.to_vec()).unwrap_or_else(|_| bytes.iter().map(|b| *b as char).collect());
    // Pemisah yang paling banyak muncul di satu baris: baris pertama kadang hanya judul laporan.
    let count = |sep: u8| text.lines().take(15).map(|l| l.bytes().filter(|b| *b == sep).count()).max().unwrap_or(0);
    let sep = b"\t;,".iter().copied().max_by_key(|s| count(*s)).unwrap_or(b',');
    let mut out = vec![];
    for r in csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(sep).from_reader(text.as_bytes()).records() {
        let r = r.map_err(|_| "Berkas CSV rusak dan tidak bisa dibaca.".to_string())?;
        out.push(r.iter().take(MAX_COLS).map(str::to_string).collect());
        if out.len() > MAX_ROWS + 20 {
            return Err(too_long());
        }
    }
    Ok(out)
}

fn too_long() -> String {
    "Berkas lebih dari 50.000 baris. Ekspor per rentang tanggal yang lebih pendek.".into()
}

/// `score` menilai seberapa mirip sebuah baris dengan judul kolom; baris judul dicari di 15 baris pertama.
pub fn read(name: &str, bytes: &[u8], score: impl Fn(&[String]) -> usize) -> Result<Table, String> {
    let name = name.to_lowercase();
    let mut rows = if name.ends_with(".csv") || name.ends_with(".txt") {
        read_csv(bytes)?
    } else if name.ends_with(".xlsx") {
        read_xlsx(bytes)?
    } else {
        return Err("Berkas harus .csv atau .xlsx.".into());
    };
    for r in &mut rows {
        for c in r.iter_mut() {
            *c = tidy(c);
        }
    }
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    let at = (0..rows.len().min(15)).rev().max_by_key(|i| score(&rows[*i])).filter(|i| score(&rows[*i]) > 0).unwrap_or(0);
    if rows.len() < at + 2 {
        return Err("Berkas ini tidak berisi data. Baris pertama harus judul kolom, lalu datanya di bawahnya.".into());
    }
    let mut rows = rows.split_off(at);
    let header = rows.remove(0);
    let width = header.len();
    for r in &mut rows {
        r.resize(width, String::new());
    }
    Ok(Table { header, rows })
}
