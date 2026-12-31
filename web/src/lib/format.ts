const BULAN = ['Jan', 'Feb', 'Mar', 'Apr', 'Mei', 'Jun', 'Jul', 'Agu', 'Sep', 'Okt', 'Nov', 'Des']
const num = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 0 })

export const angka = (n: number | null | undefined) => num.format(n ?? 0)
export const rp = (n: number | null | undefined) => `Rp ${num.format(n ?? 0)}`
/** Rp 1,2 jt untuk sumbu grafik. */
export const rpPendek = (n: number) => {
  const f = (v: number, s: string) => `${(Math.round(v * 10) / 10).toString().replace('.', ',')} ${s}`
  return n >= 1e9 ? f(n / 1e9, 'M') : n >= 1e6 ? f(n / 1e6, 'jt') : n >= 1e3 ? f(n / 1e3, 'rb') : String(n)
}

const wib = new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Jakarta', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })
const parts = (iso: string) => {
  const p = Object.fromEntries(wib.formatToParts(new Date(iso)).map((x) => [x.type, x.value]))
  return { date: `${p.year}-${p.month}-${p.day}`, time: `${p.hour}.${p.minute}` }
}
/** Tanggal WIB (yyyy-mm-dd) dari waktu ISO; tanggal saja dikembalikan apa adanya. */
export const isoDate = (v: string) => (v.length === 10 ? v : parts(v).date)
export const today = () => parts(new Date().toISOString()).date
/** 28 Des 2026 */
export const tgl = (v: string | null | undefined) => {
  if (!v) return '-'
  const [y, m, d] = isoDate(v).split('-').map(Number)
  return `${d} ${BULAN[m! - 1]} ${y}`
}
/** 14.05 */
export const jam = (v: string) => parts(v).time
/** 28 Des 2026, 14.05 */
export const tglJam = (v: string | null | undefined) => (v ? `${tgl(v)}, ${parts(v).time}` : '-')
/** 28 Des, atau Des 26 untuk titik bulanan. */
export const tglPendek = (v: string, bulanan = false) => {
  const [y, m, d] = v.split('-').map(Number)
  return bulanan ? `${BULAN[m! - 1]} ${String(y).slice(2)}` : `${d} ${BULAN[m! - 1]}`
}
export const hariLalu = (n: number | null | undefined) => (n === null || n === undefined ? '-' : n <= 0 ? 'Hari ini' : `${n} hari lalu`)

/** Tautan chat WhatsApp. null bila bukan nomor seluler Indonesia. */
export const waLink = (phone: string, text?: string) => {
  if (phone.includes('*')) return null
  const key = phone.replace(/\D/g, '').replace(/^62/, '').replace(/^0+/, '')
  return /^8\d{8,12}$/.test(key) ? `https://wa.me/62${key}${text ? `?text=${encodeURIComponent(text)}` : ''}` : null
}

/** Profil pembeli di Shopee, tempat tombol Chat-nya berada. */
export const shopeeLink = (username: string) => `https://shopee.co.id/${encodeURIComponent(username)}`
/** Pengenal customer di daftar: nomor HP, atau username Shopee / TikTok bila nomornya disensor. Kosong bila tidak ada yang diketahui. */
export const contact = (c: { phone: string; username: string | null; tiktok_name: string | null }) => c.phone || ((c.username ?? c.tiktok_name) ? `@${c.username ?? c.tiktok_name}` : '')

/** Sumber belanja, sama dengan src/channel.rs (dijaga uji di sana). */
export const CHANNEL: Record<string, string> = {
  shopee: 'Shopee',
  tiktok: 'TikTok Shop',
  tiktok2: 'TikTok Shop 2',
  lazada: 'Lazada',
  tokopedia: 'Tokopedia',
  blibli: 'Blibli',
  website: 'Website',
  retail: 'WhatsApp Retail',
  seller: 'WhatsApp Seller',
  lainnya: 'Lainnya',
}
/** Warna toko di grafik, dari styles.css. */
export const channelColor = (c: string) => `var(--c-${c in CHANNEL ? c : 'lainnya'})`

/** Status pesan WhatsApp pertama. */
export const WA: Record<string, { label: string; tone: Tone }> = {
  scheduled: { label: 'Menunggu dikirim', tone: 'plain' },
  sending: { label: 'Sedang dikirim', tone: 'plain' },
  sent: { label: 'Terkirim', tone: 'info' },
  delivered: { label: 'Sampai', tone: 'info' },
  read: { label: 'Dibaca', tone: 'ok' },
  failed: { label: 'Gagal', tone: 'bad' },
  skipped: { label: 'Tidak dikirim', tone: 'plain' },
}
export type Tone = 'plain' | 'ok' | 'warn' | 'info' | 'bad'
