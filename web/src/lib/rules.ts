/** Jenis pesan otomatis: nama dan kapan dikirim. Angkanya sama dengan RULES di src/rules.rs. */
export const KIND: Record<string, { label: string; when: string }> = {
  unpaid: { label: 'Belum dibayar', when: 'Pesanan belum dibayar lebih dari 2 jam, paling lama 3 hari.' },
  shipped: { label: 'Barang dikirim', when: 'Nomor resinya sudah ada, dalam 5 hari sejak dikirim.' },
  thanks: { label: 'Terima kasih', when: 'Belanja dalam 7 hari terakhir. Paling banyak sekali seminggu.' },
  repeat: { label: 'Ajakan beli lagi', when: 'Terakhir belanja 30 sampai 45 hari lalu, dan tidak sedang mengobrol.' },
}
export const kindLabel = (k: string) => KIND[k]?.label ?? k
