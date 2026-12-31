// Shopee, TikTok Shop, dan AI tiruan untuk komputer pengembang. Semua pembelinya fiktif, dan tidak ada pesan yang keluar.
//   node tools/toko-tiruan.mjs     lalu di .env:
//   SHOPEE_URL=http://127.0.0.1:8796  SHOPEE_PARTNER_ID=1  SHOPEE_PARTNER_KEY=contoh  TIKTOK_URL=http://127.0.0.1:8796  TIKTOK_APP_KEY=contoh  TIKTOK_APP_SECRET=contoh
//   ERP_APP_KEY=contoh  AI_URL=http://127.0.0.1:8796/v1  AI_KEY=contoh
// Database ERP lokal butuh view crm_toko dan tabel marketplace_products (deploy/erp-toko.sql).
import {createServer} from 'node:http';
import {existsSync, readFileSync} from 'node:fs';
const kini = () => Math.floor(Date.now() / 1000);
const CONTOH = [['Seruni - Exclusive Day Cream - Membantu Mencerahkan Wajah [ 1 Pcs ]', 57203, 470], ['Seruni - Whitening Cream With Retinol - Untuk Membantu Menyamarkan Garis Halus', 64000, 32], ['Seruni - Calming Moisturizer Gel - Membantu Melembabkan Kulit [ 1 Pcs ]', 58900, 210], ['Seruni - Face Mist - Membantu Menyegarkan Wajah', 45000, 0], ['Seruni - Serum Dark Spot - Membantu Menyamarkan Noda Hitam', 51648, 95]];
// Katalog asli bila sudah pernah disimpan di komputer ini (tidak ikut ke repo).
const berkas = '.logs/pengetahuan/shopee.json';
const produk = existsSync(berkas) ? JSON.parse(readFileSync(berkas, 'utf8')).map(p => ({id: p.id, nama: p.nama, harga: p.harga, stok: p.stok, isi: p.deskripsi})) : CONTOH.map(([nama, harga, stok], i) => ({id: 100 + i, nama, harga, stok, isi: 'Dipakai pagi hari setelah cuci muka. Terdaftar BPOM.'}));
let idPesan = Date.now();
const chats = new Map();
const tulis = (c, dari, teks, waktu = kini(), sumber = 'new_webchat') => chats.get(c).pesan.push({id: ++idPesan, dari, teks, waktu, sumber});
const chat = (id, nama, isi) => (chats.set(id, {id, nama, pesan: []}), isi.forEach(([menit, dari, teks, sumber]) => tulis(id, dari, teks, kini() - menit * 60, sumber)));
chat(1, 'mawar.melati88', [[200, 1, 'min ini bpom kan?'], [198, 0, 'sudah BPOM ya bunda, nomornya ada di deskripsi produk🥰'], [2, 1, 'oke, kalau day cream berapa ya'], [2, 1, 'ready kan?']]);
chat(2, 'ibu_kenanga', [[3, 1, 'kak aku lagi hamil 4 bulan, cream retinolnya boleh dipakai ga?']]);
chat(3, 'dahlia_shop21', [[5, 1, 'paket saya sampai tapi botol serumnya bocor, gimana ini?'], [5, 0, 'Terima kasih sudah menghubungi kami. Admin akan membalas pada jam operasional.', 'server']]);
chat(4, 'anggrekputih', [[90, 1, 'urutan pakai yang paket glowing gimana min'], [88, 0, 'Pagi: facial wash, toner, serum vitamin C, moisturizer, day cream, sunscreen ya bunda🥰']]);
for (let i = 5; i < 24; i++) chat(i, `pembeli_contoh${i}`, [[60 * 26 * (i - 3), 1, 'Kapan dikirim ya?'], [60 * 26 * (i - 3) - 6, 0, 'mohon ditunggu proses pengirimannya sesuai estimasi sistem ya bunda🥰']]);
// Nama terpendek yang cocok: produk satuannya, bukan paketnya.
const kode = (t, cari) => [...t.matchAll(/^(P\d+) \| ([^|\n]*) \| ([^\n]*)/gm)].filter(m => m[2].includes(cari)).sort((a, b) => a[2].length - b[2].length)[0]?.slice(1).filter((_, i) => i !== 1) ?? [];
/** AI pura-pura: jawaban tetap untuk beberapa pertanyaan, dengan harga dari data yang dikirim CRM. */
const jawab = pesan => {
  const data = pesan[1].content, tanya = /DIJAWAB SEKARANG\n<<<\n([\s\S]*)\n>>>/.exec(data)?.[1].toLowerCase() ?? '', rp = s => /Rp(\d+)/.exec(s)?.[1].replace(/\B(?=(\d{3})+$)/g, '.');
  const [k, h] = kode(data, tanya.includes('retinol') ? 'Whitening Cream With Retinol' : 'Exclusive Day Cream');
  if (tanya.includes('retinol')) return {aksi: 'balas', balasan: 'mohon maaf bunda, cream retinol belum bisa dipakai selama hamil ya. sebagai gantinya bunda bisa pakai Calming Moisturizer yang aman untuk bumil🥰', produk: [k]};
  const [k2, h2] = kode(data, 'Double Exclusive Day Cream');
  if (tanya.includes('day cream') && /stok 0$/.test(h) && h2) return {aksi: 'balas', balasan: `mohon maaf bunda, untuk Exclusive Day Cream yang isi 1 sedang habis ya. yang ready isi 2 pcs harganya Rp${rp(h2)}, jadi lebih hemat bunda🥰`, produk: [k, k2]};
  if (tanya.includes('day cream')) return {aksi: 'balas', balasan: `ready ya bunda, Exclusive Day Cream harganya Rp${rp(h)}. bisa langsung di-checkout ya bunda🥰`, produk: [k]};
  if (tanya.includes('urutan')) return {aksi: 'balas', balasan: 'baik bunda, urutannya ya:\nPagi: facial wash, toner hydrating, serum vitamin C, moisturizer, day cream, sunscreen.\nMalam: micellar water, facial wash, toner hydrating, serum dark spot, moisturizer, night cream🥰', produk: []};
  return {aksi: 'oper', alasan: 'Jawabannya tidak ada di data'};
};
createServer(async (req, res) => {
  const u = new URL(req.url, 'http://x'), j = b => (res.writeHead(200, {'content-type': 'application/json'}), res.end(JSON.stringify(b))), ok = response => j({error: '', response}), q = n => u.searchParams.get(n);
  const isi = await new Promise(r => { let b = ''; req.on('data', d => (b += d)).on('end', () => r(b ? JSON.parse(b) : {})); });
  // Untuk uji: pembeli mengirim pesan. POST /masuk {id, teks}
  if (u.pathname === '/masuk') return tulis(isi.id, 1, isi.teks), j({});
  if (u.pathname === '/v1/chat/completions') return setTimeout(() => j({choices: [{message: {content: JSON.stringify(isi.messages[0].content.startsWith('Kamu pemeriksa') ? {benar: true, masalah: ''} : jawab(isi.messages))}}], usage: {total_tokens: 1200}}), 700);
  if (u.pathname.startsWith('/customer_service/')) return j({code: 105005, message: 'Access denied'});
  if (u.pathname.endsWith('/get_conversation_list')) return ok({conversations: [...chats.values()].map(c => ({conversation_id: String(c.id), to_id: c.id + 9000, to_name: c.nama, latest_message_id: String(c.pesan.at(-1).id), last_message_timestamp: c.pesan.at(-1).waktu * 1e9})), page_result: {more: false}});
  if (u.pathname.endsWith('/get_message')) return ok({messages: chats.get(Number(q('conversation_id'))).pesan.map(p => ({message_id: String(p.id), from_id: p.dari ? Number(q('conversation_id')) + 9000 : 1, message_type: 'text', source: p.sumber, content: {text: p.teks}, created_timestamp: p.waktu}))});
  if (u.pathname.endsWith('/send_message')) return tulis(isi.to_id - 9000, 0, isi.content.text, kini(), 'openapi'), ok({message_id: String(idPesan)});
  if (u.pathname.endsWith('/get_item_list')) return ok({item: produk.map(p => ({item_id: p.id, update_time: 1})), has_next_page: false});
  if (u.pathname.endsWith('/get_item_base_info')) { const ids = q('item_id_list').split(','); return ok({item_list: produk.filter(p => ids.includes(String(p.id))).map(p => ({item_id: p.id, item_name: p.nama, description: p.isi, item_status: 'NORMAL', update_time: 1, price_info: [{current_price: p.harga}], stock_info_v2: {summary_info: {total_available_stock: p.stok}}}))}); }
  j({error: 'tidak dikenal', message: u.pathname});
}).listen(8796, '127.0.0.1', () => console.log('Toko tiruan siap di 8796'));
