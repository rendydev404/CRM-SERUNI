import { Download } from 'lucide-react'
import { Card, Chip } from '@/ui'

/** "28/12/2026 14:30", n hari yang lalu. */
const past = (days: number, clock: string) => `${new Intl.DateTimeFormat('en-GB', { timeZone: 'Asia/Jakarta', day: '2-digit', month: '2-digit', year: 'numeric' }).format(Date.now() - days * 86_400_000)} ${clock}`
const COLUMNS = ['Nama Customer', 'Nomor WhatsApp', 'Pesanan', 'Waktu Pesan']
/** Isian yang dimengerti CRM. Judul kolomnya sama dengan berkas contoh (examples/berkas_contoh.rs). */
const FIELDS: { name: string; must?: boolean; how: string; use: string }[] = [
  { name: 'Nama Customer', how: 'Nama orangnya, bukan username.', use: 'Untuk menyapa, misalnya “Halo Kak Sari”.' },
  { name: 'Nomor WhatsApp', must: true, how: '0812…, 62812…, atau +62 812…', use: 'Tujuan pesannya. Nomor yang disensor (08**…) tidak bisa dipakai.' },
  { name: 'Pesanan', how: 'Nama produk yang dibeli.', use: 'Disebut di dalam pesan, jadi tulis nama yang dikenal customer.' },
  { name: 'Waktu Pesan', how: 'Tanggal/bulan/tahun, jamnya boleh kosong.', use: 'Menentukan pesan mana yang dikirim.' },
]

/** Petunjuk mengisi data customer: contoh lembarnya, arti tiap kolom, dan berkas siap isi. */
export function ImportGuide() {
  const rows: [string[], string][] = [
    [['Sari Lestari', '081200000001', 'Brightening Serum', past(2, '14:30')], 'Terima kasih'],
    [['Dewi Anggraini', '6281200000002', 'Paket Day Cream dan Night Cream', past(5, '09:15')], 'Terima kasih'],
    [['Rina Safitri', '+62 812-0000-0003', 'Hair Boost Tonic', past(35, '19:40')], 'Ajakan beli lagi'],
  ]
  return (
    <Card
      title="Siapkan datanya seperti ini"
      note="Satu baris untuk satu pesanan. Cukup empat kolom ini."
      action={
        <a href="/contoh-customer-whatsapp.xlsx" download className="btn btn-sm">
          <Download size={16} /> Unduh berkas contoh
        </a>
      }
    >
      <div className="overflow-x-auto border-t px-4 pt-4 sm:px-5" tabIndex={0} role="region" aria-label="Contoh isi berkas">
        <table className="w-full min-w-[46rem] border-separate border-spacing-0 text-[13.5px]">
          <thead>
            <tr className="text-left">
              {COLUMNS.map((c) => (
                <th key={c} className="border border-l-0 bg-brand px-3 py-2 font-semibold whitespace-nowrap text-(--on-brand) first:rounded-tl-lg first:border-l nth-4:rounded-tr-lg">
                  {c}
                </th>
              ))}
              <th className="pl-5 text-[13px] font-semibold whitespace-nowrap text-muted">WhatsApp yang dikirim</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(([cells, message], i) => (
              <tr key={cells[1]}>
                {cells.map((v, c) => (
                  <td key={c} className={`num border border-t-0 border-l-0 px-3 py-2 whitespace-nowrap first:border-l ${i === rows.length - 1 ? 'first:rounded-bl-lg nth-4:rounded-br-lg' : ''}`}>
                    {v}
                  </td>
                ))}
                <td className="pl-5">
                  <Chip tone="info">{message}</Chip>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <dl className="grid gap-x-6 gap-y-4 p-4 sm:grid-cols-2 sm:p-5 xl:grid-cols-4">
        {FIELDS.map((f) => (
          <div key={f.name} className="text-[13.5px]">
            <dt className="font-semibold">
              {f.name} {f.must && <span className="text-bad">wajib</span>}
            </dt>
            <dd className="mt-0.5">{f.how}</dd>
            <dd className="text-muted">{f.use}</dd>
          </div>
        ))}
      </dl>
      <p className="border-t px-4 py-3 text-[13.5px] text-muted sm:px-5">
        Belanja <strong className="font-semibold text-ink">7 hari terakhir</strong> dikirimi Terima kasih, dan <strong className="font-semibold text-ink">30 sampai 45 hari lalu</strong> dikirimi Ajakan beli lagi. Di luar itu datanya tetap tersimpan, tetapi tidak dikirimi pesan. Setelah mengunggah, centang <strong className="font-semibold text-ink">Izinkan pesan otomatis</strong> supaya pesannya dijadwalkan.
      </p>
    </Card>
  )
}
