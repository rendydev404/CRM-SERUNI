/** Data yang bisa mengisi penanda template: label dan contohnya. Kunci dan contohnya sama dengan FIELDS di src/templates.rs. */
export const FIELDS: Record<string, [string, string]> = {
  nama: ['Nama depan', 'Sari'],
  nama_lengkap: ['Nama lengkap', 'Sari Lestari'],
  toko: ['Tempat beli', 'Shopee'],
  produk: ['Barang terakhir', 'Brightening Serum'],
  no_pesanan: ['Nomor pesanan', '2612270ABC'],
  total: ['Total pesanan', 'Rp 149.000'],
  kota: ['Kota', 'Bandung'],
  kurir: ['Kurir', 'J&T Express'],
  resi: ['Nomor resi', 'JX0123456789'],
  lacak: ['Link lacak paket', 'https://cekresi.com/?noresi=JX0123456789'],
}

/** Banyaknya {{1}}, {{2}}, … di teks template. null bila penomorannya bolong atau bukan angka. Sama dengan placeholders() di src/templates.rs. */
export const countVars = (body: string) => {
  const found = [...body.matchAll(/\{\{([^}]*)\}\}/g)].map((m) => (/^\s*\d+\s*$/.test(m[1]!) ? Number(m[1]) : NaN))
  const set = [...new Set(found)].sort((a, b) => a - b)
  return set.every((n, i) => n === i + 1) ? set.length : null
}
export const fill = (body: string, vars: string[]) => body.replace(/\{\{\s*(\d+)\s*\}\}/g, (m, n) => vars[Number(n) - 1] ?? m)
/** Potongan contoh pesan untuk ditampilkan: `field` terisi bila potongannya dari data customer, `bold` untuk *huruf tebal* gaya WhatsApp. */
export type Piece = { text: string; bold: boolean; field?: string }
export const pieces = (body: string, params: string[]): Piece[] =>
  body.split(/(\*(?! )[^*\n]+(?<! )\*)/g).flatMap((part, i) => {
    const bold = i % 2 === 1
    return (bold ? part.slice(1, -1) : part)
      .split(/(\{\{\s*\d+\s*\}\})/g)
      .filter(Boolean)
      .map((text) => {
        const n = /^\{\{\s*(\d+)\s*\}\}$/.exec(text)?.[1]
        const field = n && FIELDS[params[Number(n) - 1] ?? '']
        return n ? { text: field ? field[1] : `{{${n}}}`, bold, field: field ? field[0] : 'Belum dipilih' } : { text, bold }
      })
  })
/** Contoh isi pesan. Penanda yang belum dipilih isinya tetap terlihat sebagai {{n}}. */
export const sample = (body: string, params: string[]) => fill(body, params.map((p, i) => FIELDS[p]?.[1] ?? `{{${i + 1}}}`))
