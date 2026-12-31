// ChatGerCep tiruan untuk komputer pengembang: percakapan fiktif, dan AI pura-pura menjawab. Tidak ada WhatsApp yang keluar.
//   node tools/chat-tiruan.mjs     lalu di .env: CHATGERCEP_URL=http://127.0.0.1:8795  CHATGERCEP_KEY=contoh  CHATGERCEP_NOMOR=3
import {createServer} from 'node:http';
const kini = () => Math.floor(Date.now() / 1000), chats = new Map(), antre = new Map();
// Seperti aslinya, id selalu naik, juga setelah dinyalakan ulang.
let idPesan = Date.now(), idAntre = 1;
const PERAN = {pelanggan: 'masuk', ai: 'ai', manusia: 'manusia'};
const tulis = (c, peran, teks, waktu = kini()) => (c.pesan.push({id: String(++idPesan), peran, teks, waktu}), c.jumlah[PERAN[peran]]++, Object.assign(c, {cuplikan: teks.replace(/\s+/g, ' ').slice(0, 120), pengirim_akhir: peran, terakhir_pada: waktu}));
const chat = (id, telepon, nama, isi) => {
  const c = {id: String(id), telepon, nama, jumlah: {masuk: 0, ai: 0, manusia: 0}, jeda: 0, bisu: false, pesan: []};
  for (const [menit, peran, teks] of isi) tulis(c, peran, teks, kini() - menit * 60);
  chats.set(c.id, c);
};
const p = i => `62812${String(90000000 + i * 4371).slice(0, 8)}`; // nomor yang sama dengan tools/contoh.mjs
chat(1, p(0), 'sari', [[190, 'pelanggan', 'Halo kak, cara pakai serumnya gimana ya?'], [189, 'ai', 'Halo Kak Sari! Brightening Serum dipakai pagi dan malam setelah cuci muka:\n1. Cuci muka dengan Acne Glow Facial Wash\n2. Teteskan serum, ratakan ke wajah\n3. Pagi hari lanjutkan dengan Sun Protection Cream\n\nDetail produknya: https://seruniofficial.com/produk/brightening-serum.'], [180, 'pelanggan', 'oke makasih. kalau dipakai barengan sama night cream boleh?'], [179, 'ai', 'Boleh Kak. Night Cream dipakai malam hari tipis-tipis saja, setelah cuci muka.'], [12, 'pelanggan', 'sip, nanti saya coba']]);
chat(2, p(1), 'dewi', [[46, 'pelanggan', 'Paket saya kok belum sampai ya, sudah 5 hari'], [45, 'ai', 'Sebentar ya Kak, pesanannya lagi dicek.'], [31, 'manusia', 'Halo Kak, saya bantu cek ya. Paketnya sudah di gudang kota tujuan, besok diantar kurir.'], [30, 'pelanggan', 'oh oke siap kak, terima kasih']]);
chat(3, p(2), null, [[9, 'pelanggan', 'botolnya bocor pas sampai, bisa ditukar?']]);
chat(4, '6285700001111', 'Dewi', [[60 * 30, 'pelanggan', 'Ini Seruni yang di Shopee?'], [60 * 30 - 1, 'ai', 'Betul Kak, ini nomor resmi Seruni. Ada yang bisa dibantu?']]);
for (let i = 5; i < 42; i++) chat(i, p(i), '', [[60 * 24 * (i - 3), 'pelanggan', 'Ada promo bulan ini kak?'], [60 * 24 * (i - 3) - 1, 'ai', 'Saat ini belum ada promo khusus Kak. Harga resminya bisa dilihat di https://seruniofficial.com']]);
// Kontak & aturan AI: telepon -> {nama, aturan}
const kontak = new Map([[p(2), {nama: 'Citra Gudang', aturan: 'diam'}], ['6285700009999', {nama: 'Ekspedisi J&T', aturan: 'diam'}], [p(5), {nama: 'Pelanggan setia', aturan: 'balas'}]]);
for (let i = 0; i < 70; i++) kontak.set(`6281311${String(100000 + i * 37)}`, {nama: `Kontak HP ${i + 1}`, aturan: 'umum'});
let sakelar = false, bot = true;
// Pengetahuan. Seperti aslinya, dokumen pertama menyalakan balasan otomatis.
const dokumen = new Map();
let idDok = 0, instruksi = '';
const saran = [{telepon: '6285700001111', nama: 'Dewi'}, {telepon: p(7), nama: null}, {telepon: '6285711112222', nama: 'HR Recruitment'}];
const diam = t => { const k = kontak.get(t); return !!k && (k.aturan === 'diam' || (k.aturan === 'umum' && sakelar)); };
const bentuk = c => ({kontak: kontak.get(c.telepon) ?? null, kontak_diam: diam(c.telepon), id: c.id, telepon: c.telepon, nama: c.nama, cuplikan: c.cuplikan, pengirim_akhir: c.pengirim_akhir, jumlah: c.jumlah, terakhir_pada: c.terakhir_pada, bot: c.bisu ? 'dibisukan' : c.jeda > kini() ? 'dijeda' : 'aktif', jeda_sampai: c.jeda});
createServer(async (req, res) => {
  const u = new URL(req.url, 'http://x'), j = (s, b) => (res.writeHead(s, {'content-type': 'application/json'}), res.end(JSON.stringify(b)));
  const isi = await new Promise(r => { let b = ''; req.on('data', d => (b += d)).on('end', () => r(b ? JSON.parse(b) : {})); });
  const m = /^\/api\/v1\/nomor\/3\/percakapan(?:\/(\d+)(\/pesan|\/balas)?)?$/.exec(u.pathname), c = chats.get(m?.[1]);
  // Untuk uji: customer mengirim pesan. POST /masuk {id, teks}
  if (u.pathname === '/masuk') return tulis(chats.get(String(isi.id)), 'pelanggan', isi.teks), j(200, {});
  if (req.headers.authorization !== 'Bearer contoh') return j(401, {galat: {kode: 'key_tidak_sah', pesan: 'API key tidak sah.'}});
  if (u.pathname === '/api/v1/nomor/3') return req.method === 'PATCH' && (bot = isi.bot_aktif), j(200, {id: '3', bot_aktif: bot});
  if (u.pathname === '/api/v1/nomor/3/bot') return (instruksi = isi.instruksi ?? instruksi), j(200, {bot_aktif: bot, instruksi});
  if (u.pathname === '/api/v1/nomor/3/pelajaran') return j(200, {data: [], total: 137, berikutnya: null});
  if (u.pathname === '/api/v1/nomor/3/knowledge') {
    if (req.method !== 'POST') return j(200, {data: [...dokumen].map(([id, d]) => ({id: String(id), judul: d.judul, karakter: d.teks.length}))});
    if (!dokumen.size) bot = true;
    return dokumen.set(++idDok, isi), j(201, {id: String(idDok)});
  }
  const d = /^\/api\/v1\/nomor\/3\/knowledge\/(\d+)$/.exec(u.pathname), dok = dokumen.get(Number(d?.[1]));
  if (d) return !dok ? j(404, {galat: {kode: 'tidak_ditemukan', pesan: 'Dokumen tidak ditemukan.'}}) : req.method === 'DELETE' ? (dokumen.delete(Number(d[1])), j(200, {ok: true})) : j(200, dok);
  if (u.pathname === '/api/v1/ai/jawab') return setTimeout(() => j(200, {jawaban: 'untuk Exclusive Day Cream di Shopee lagi Rp57.203 kak, sudah termasuk diskonnya yaa🥰 kalau mau promo WhatsApp, nanti admin kirim daftar harganya di sini', ms: 2400}), 900);
  if (u.pathname === '/api/v1/nomor/3/kontak/ambil') return kontak.set('6281399990000', {nama: 'Kontak dari HP', aturan: 'umum'}), j(200, {jumlah: 1});
  if (u.pathname === '/api/v1/nomor/3/kontak') {
    if (req.method === 'PUT') return isi.data.forEach(k => { const l = kontak.get(k.telepon); kontak.set(k.telepon, {nama: k.nama || l?.nama || null, aturan: k.aturan ?? l?.aturan ?? 'umum'}); }), j(200, {disimpan: isi.data.length, dilewati: 0});
    if (req.method === 'PATCH') return (sakelar = isi.abaikan_kontak), j(200, {abaikan_kontak: sakelar});
    if (req.method === 'DELETE') return isi.telepon.forEach(t => kontak.delete(t)), j(200, {dihapus: isi.telepon.length});
    const s = n => u.searchParams.get(n) ?? '', mulai = Number(s('mulai')), batas = Number(s('batas')) || 50, n = a => [...kontak.values()].filter(k => k.aturan === a).length;
    const ada = [...kontak].map(([telepon, k]) => ({telepon, ...k})).filter(k => (!s('aturan') || k.aturan === s('aturan')) && `${k.nama} ${k.telepon}`.toLowerCase().includes(s('cari').toLowerCase())).sort((a, b) => (a.nama ?? '~').localeCompare(b.nama ?? '~', 'id', {numeric: true}));
    return j(200, {abaikan_kontak: sakelar, jumlah: {umum: n('umum'), balas: n('balas'), diam: n('diam')}, data: ada.slice(mulai, mulai + batas), berikutnya: ada.length > mulai + batas ? mulai + batas : null, saran: mulai || s('cari') || s('aturan') ? [] : saran.filter(x => !kontak.has(x.telepon)), hp: {nomor_id: '2', label: 'seruni cs'}});
  }
  if (u.pathname.startsWith('/api/v1/pesan/')) return j(200, antre.get(u.pathname.split('/').pop()) ?? {status: 'antre'});
  if (!m || (m[1] && !c)) return j(404, {galat: {kode: 'tidak_ditemukan', pesan: 'Percakapan tidak ditemukan.'}});
  if (!m[1]) {
    const [w, id] = (u.searchParams.get('setelah') ?? '9999999999_9999999999').split('_').map(Number), n = Number(u.searchParams.get('batas'));
    const semua = [...chats.values()].filter(x => x.terakhir_pada < w || (x.terakhir_pada === w && x.id < id)).sort((a, b) => b.terakhir_pada - a.terakhir_pada || b.id - a.id), data = semua.slice(0, n), akhir = data.at(-1);
    return j(200, {data: data.map(bentuk), berikutnya: semua.length > n ? `${akhir.terakhir_pada}_${akhir.id}` : null});
  }
  if (m[2] === '/pesan') {
    const sebelum = Number(u.searchParams.get('sebelum')) || Infinity, n = Number(u.searchParams.get('batas')), ada = c.pesan.filter(x => Number(x.id) < sebelum);
    return j(200, {percakapan: bentuk(c), data: ada.slice(-n), ada_sebelumnya: ada.length > n});
  }
  if (m[2] === '/balas') {
    const id = String(idAntre++), gagal = /gagal/i.test(isi.teks);
    antre.set(id, {id, status: 'antre'});
    // Sama seperti aslinya: jedanya hanya semenit, dan balasan yang terkirim dicatat sekali lagi sebagai AI.
    setTimeout(() => (antre.set(id, {id, status: gagal ? 'gagal' : 'terkirim', alasan: gagal ? 'Nomor tujuan tidak bisa dihubungi.' : null}), gagal || tulis(c, 'ai', isi.teks)), 700);
    c.jeda = kini() + 60;
    tulis(c, 'manusia', isi.teks);
    return j(202, {id, status: 'antre'});
  }
  if (isi.bot === 'jeda') c.jeda = kini() + isi.menit * 60;
  if (isi.bot === 'lanjut') c.jeda = 0;
  if (isi.layani_lagi) c.bisu = false;
  j(200, bentuk(c));
}).listen(8795, '127.0.0.1', () => console.log('ChatGerCep tiruan di http://127.0.0.1:8795'));
