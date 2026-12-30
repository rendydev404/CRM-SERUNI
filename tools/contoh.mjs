// Data contoh fiktif: satu berkas CSV per sumber belanja yang dicatat ERP, diimpor lewat API biasa. Hanya untuk server lokal.
const base = `${process.env.CRM_API ?? 'http://127.0.0.1:8791'}/api`;
let seed = 7;
const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648, pick = a => a[Math.floor(rnd() * a.length)];
const first = ['Sari', 'Dewi', 'Rina', 'Putri', 'Ayu', 'Wulan', 'Fitri', 'Nadia', 'Indah', 'Maya', 'Lestari', 'Tuti', 'Ratna', 'Yuni', 'Siti'];
const last = ['Rahmawati', 'Lestari', 'Wijayanti', 'Hidayah', 'Permata', 'Anggraini', 'Kurniasih', 'Safitri', 'Maharani', 'Utami'];
const goods = [['Seruni - Paket Perfect Glowing - Membantu Mencerahkan Wajah [ 4 Pcs ]', 189], ['Seruni - Sun Protection Cream [ 1 Pcs ]', 65], ['Seruni - Calming Moisturizer Gel [ 1 Pcs ]', 72], ['Seruni - Exclusive Night Cream [ 1 Pcs ]', 59], ['Seruni - Acne Glow Facial Wash [ 1 Pcs ]', 49], ['Seruni - Diamond Secret Dark Spot & Brightening Serum', 95]];
const cities = ['KOTA BANDUNG', 'KOTA DEPOK', 'KOTA SURABAYA', 'KAB. BOGOR', 'KOTA SEMARANG', 'KOTA MEDAN'];
const people = Array.from({length: 160}, (_, i) => ({name: `${pick(first)} ${pick(last)}`, phone: `0812${String(90000000 + i * 4371).slice(0, 8)}`, city: pick(cities)}));
const two = n => String(n).padStart(2, '0');
const row = (no, channel) => {
  const p = people[Math.floor(rnd() ** 1.4 * people.length)], [g, k] = pick(goods), qty = rnd() < 0.8 ? 1 : 2, d = new Date(Date.now() - rnd() ** 1.6 * 200 * 864e5);
  return {no, status: rnd() < 0.05 ? 'Dibatalkan' : 'Selesai', d, g, qty, total: k * 1000 * qty, name: p.name, city: p.city, phone: rnd() < 0.12 ? `62812****${p.phone.slice(-2)}` : p.phone, channel};
};
const ymd = d => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`;
const dmy = d => `${two(d.getDate())}/${two(d.getMonth() + 1)}/${d.getFullYear()} ${two(d.getHours())}:${two(d.getMinutes())}:00`;
const make = (n, prefix) => Array.from({length: n}, (_, i) => row(`${prefix}${1000 + i}`));
const csv = (head, rows, f) => [head, ...rows.map(r => f(r).join(','))];
const TIKTOK = 'Order ID,Order Status,Created Time,Product Name,Quantity,Order Amount,Recipient,Phone #,Regency and City';
const tiktok = r => [r.no, r.status === 'Selesai' ? 'Completed' : 'Canceled', dmy(r.d), r.g, r.qty, r.total, r.name, r.phone, r.city];
const full = r => ({...r, phone: r.phone.includes('*') ? pick(people).phone : r.phone}); // pesanan website dan WhatsApp tidak pernah disensor
const files = [
  ['Order.shopee.csv', csv('No. Pesanan,Status Pesanan,Waktu Pesanan Dibuat,Nama Produk,Jumlah,Total Pembayaran,Nama Penerima,No. Telepon,Kota/Kabupaten', make(200, '2612SPE'), r => [r.no, r.status, ymd(r.d), r.g, r.qty, r.total.toLocaleString('id-ID'), r.name, r.phone, r.city])],
  ['Pesanan TikTok Shop.csv', csv(TIKTOK, make(150, '583810'), tiktok)],
  ['Pesanan TikTok Shop 2.csv', csv(TIKTOK, make(70, '584220'), tiktok)],
  ['Lazada orders.csv', csv('orderNumber,status,createTime,itemName,paidPrice,customerName,shippingPhone,shippingCity', make(50, '2261'), r => [r.no, r.status === 'Selesai' ? 'delivered' : 'canceled', ymd(r.d), r.g, r.total, r.name, r.phone, r.city])],
  ['Pesanan website.csv', csv('No. Pesanan,Status,Tanggal,Nama Produk,Jumlah,Total,Nama,No HP,Kota', make(60, 'WEB-').map(full), r => [r.no, r.status, ymd(r.d), r.g, r.qty, r.total, r.name, r.phone, r.city])],
  ['CRM Retail.csv', csv('NO,TANGGAL ORDER,ORDER ID,PICK UP,AKUN,CS,PEMESANAN,NAMA,KOTA,NO HP,GROSS,NET,STATUS,NO PESANAN ERP', make(55, 'CRM-').map(full), r => ['', dmy(r.d), '', 'DEPOK', 'RETAIL SERUNI', 'CS', r.g, r.name, r.city, r.phone, r.total + 12000, r.total, r.status, r.no])],
  ['CRM Seller.csv', csv('NO,TANGGAL,NAMA,PEMESANAN,NO HP,NET,CLASS,TRANSAKSI ORDER,NILAI PRODUK,STATUS,NO PESANAN ERP', make(14, 'SLR-').map(full), r => ['', dmy(r.d), r.name, `${r.g} 5 pcs`, r.phone, r.total * 4, '20%', r.total * 4, r.total * 4, r.status, r.no])],
];
const post = async (path, body, cookie) => {
  const form = body instanceof FormData;
  const r = await fetch(base + path, {method: 'POST', headers: {'x-crm': '1', cookie: cookie ?? '', ...(form ? {} : {'content-type': 'application/json'})}, body: form ? body : JSON.stringify(body)});
  if (!r.ok) throw new Error(`${path}: ${r.status} ${await r.text()}`);
  return r;
};
const cookie = (await post('/auth/login', {email: 'admin@contoh.test', password: 'contoh-crm-123'})).headers.get('set-cookie').split(';')[0];
for (const [name, lines] of files) {
  const f = new FormData();
  f.append('file', new Blob([lines.join('\n')]), name);
  const token = await (await post('/imports', f, cookie)).json();
  const info = await (await fetch(`${base}/uploads/${token}`, {headers: {cookie}})).json();
  const r = await (await post(`/uploads/${token}/apply`, {channel: info.channel, mapping: info.mapping, send: true, consent: true}, cookie)).json();
  console.log(`${name} (${info.channel}): ${r.customers_new} pelanggan, ${r.orders_new} pesanan`);
}
