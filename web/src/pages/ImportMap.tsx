import { keepPreviousData, useMutation, useQuery } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { ChevronDown } from 'lucide-react'
import { type ReactNode, useState } from 'react'
import { toast } from 'sonner'
import { api } from '@/api/client'
import type { ApplyInput } from '@/api/types/ApplyInput'
import type { ImportRow } from '@/api/types/ImportRow'
import type { Mapping } from '@/api/types/Mapping'
import type { Preview } from '@/api/types/Preview'
import type { UploadInfo } from '@/api/types/UploadInfo'
import { nowQuery, PageTitle } from '@/app/Shell'
import { angka, CHANNEL, channelColor, rp, tgl } from '@/lib/format'
import { importMapRoute } from '@/router'
import { Button, Card, Chip, cx, Empty, ErrorBox, Field, optionsOf, Select, Skeleton } from '@/ui'

/** Empat kolom yang dipakai untuk pesan WhatsApp, sama dengan petunjuk di halaman Impor. */
const MAIN: [keyof Mapping, string][] = [
  ['name', 'Nama customer'],
  ['phone', 'Nomor WhatsApp'],
  ['product', 'Pesanan'],
  ['ordered_at', 'Waktu pesan'],
]
const MORE: [keyof Mapping, string][] = [
  ['order_no', 'Nomor pesanan'],
  ['status', 'Status pesanan'],
  ['qty', 'Jumlah barang'],
  ['total', 'Total pesanan'],
  ['city', 'Kota'],
  ['address', 'Alamat'],
  ['sku', 'SKU'],
]

export default function ImportMap() {
  const { token } = importMapRoute.useParams()
  const q = useQuery({ queryKey: ['upload', token], queryFn: ({ signal }) => api.get<UploadInfo>(`/uploads/${token}`, undefined, signal), staleTime: Infinity, retry: false })
  if (q.isError && !q.data) {
    return (
      <Card>
        <div className="p-6">
          <p className="mb-4 font-semibold">{q.error.message}</p>
          <Link to="/impor" className="btn btn-main">
            Unggah berkas
          </Link>
        </div>
      </Card>
    )
  }
  return q.data ? <Form token={token} info={q.data} /> : <Skeleton />
}

function Form({ token, info }: { token: string; info: UploadInfo }) {
  const navigate = useNavigate()
  const [channel, setChannel] = useState(info.channel)
  const [mapping, setMapping] = useState(info.mapping)
  const [send, setSend] = useState(false)
  const [consent, setConsent] = useState(false)
  const now = useQuery(nowQuery).data
  const ready = mapping.phone !== null
  const p = useQuery({ queryKey: ['upload', token, 'preview', channel, mapping], queryFn: () => api.post<Preview>(`/uploads/${token}/preview`, { channel, mapping }), enabled: ready, placeholderData: keepPreviousData, staleTime: 60_000 })
  const apply = useMutation({
    mutationFn: () => api.post<ImportRow>(`/uploads/${token}/apply`, { channel, mapping, send, consent } satisfies ApplyInput),
    onSuccess: (r) => {
      toast.success(`${angka(r.customers_new)} customer baru dan ${angka(r.orders_new)} pesanan masuk.${r.messages > 0 ? ` ${angka(r.messages)} pesan dijadwalkan.` : ''}`)
      navigate({ to: '/impor' })
    },
  })
  const d = ready ? p.data : undefined
  const s = d?.skipped
  const skipped = s
    ? ([
        [s.masked, 'nomornya disensor oleh toko (08**…), jadi tidak bisa dihubungi'],
        [s.no_phone, 'tidak ada nomor WhatsApp'],
        [s.bad_phone, 'nomornya bukan nomor HP Indonesia'],
        [s.unpaid, 'belum dibayar'],
        [s.bad_date, 'tanggalnya tidak terbaca'],
      ] as const).filter(([n]) => n > 0)
    : []
  const usable = d ? d.customers_new + d.customers_known : 0
  const column = ([key, label]: [keyof Mapping, string]) => {
    const col = mapping[key]
    const sample = col === null ? '' : (info.sample.map((r) => r[col]).find(Boolean) ?? '')
    return (
      <div key={key} className="grid gap-x-3 gap-y-1 sm:grid-cols-[9rem_1fr] sm:items-center">
        <label htmlFor={`k-${key}`} className="text-[13.5px] font-semibold">
          {label}
          {key === 'phone' && <span className="text-bad"> wajib</span>}
        </label>
        <Select id={`k-${key}`} aria-invalid={key === 'phone' && col === null} value={`${col ?? ''}`} options={[{ value: '', label: 'Tidak ada' }, ...info.header.map((h, i) => ({ value: `${i}`, label: h || `Kolom ${i + 1}` }))]} onChange={(v) => setMapping({ ...mapping, [key]: v === '' ? null : Number(v) })} />
        {sample && <span className="truncate text-[12.5px] text-muted sm:col-start-2">Contoh: {sample}</span>}
      </div>
    )
  }
  return (
    <>
      <PageTitle title="Periksa data customer sebelum disimpan" note={`${info.file_name}, ${angka(info.rows)} baris. Belum ada yang tersimpan.`} />
      <div className="grid items-start gap-5 xl:grid-cols-[1fr_1.5fr]">
        <Card title="Cocokkan kolom" className="max-xl:order-last" note="Sudah ditebak dari judul kolomnya. Perbaiki bila ada yang keliru.">
          <div className="grid gap-3.5 border-t p-4 sm:p-5">
            <Field label="Sumber belanja" hint={channel.startsWith('tiktok') ? 'Berkas TikTok Shop 1 dan 2 sama bentuknya, pastikan tokonya benar.' : undefined}>
              {(x) => (
                <Select value={channel} options={optionsOf(CHANNEL, channelColor)} onChange={setChannel} {...x} />
              )}
            </Field>
            {MAIN.map(column)}
            <details className="group border-t pt-3.5">
              <summary className="flex items-center gap-1.5 text-[13.5px] font-semibold text-brand-ink">
                <ChevronDown size={16} className="transition-transform group-open:rotate-180" /> Kolom lain, boleh kosong
              </summary>
              <div className="mt-3.5 grid gap-3.5">{MORE.map(column)}</div>
            </details>
          </div>
        </Card>

        <div className="grid gap-5">
          {!ready ? (
            <Card>
              <Empty title="Pilih kolom nomor WhatsApp dulu">Tanpa nomornya, customer tidak bisa dihubungi.</Empty>
            </Card>
          ) : p.isError ? (
            <ErrorBox error={p.error} retry={() => p.refetch()} />
          ) : !d ? (
            <Card>
              <Skeleton rows={5} />
            </Card>
          ) : (
            <div className={cx('grid gap-5', p.isPlaceholderData && 'opacity-60')}>
              <Card>
                <dl className="grid grid-cols-2 divide-x">
                  <div className="p-4 sm:p-5">
                    <dt className="text-[13.5px] font-semibold text-muted">Customer baru</dt>
                    <dd className="num text-[28px] leading-tight font-bold">{angka(d.customers_new)}</dd>
                    <dd className="text-[13px] text-muted">{d.customers_known > 0 ? `${angka(d.customers_known)} lainnya sudah ada di CRM` : 'Belum ada yang tercatat di CRM'}</dd>
                  </div>
                  <div className="p-4 sm:p-5">
                    <dt className="text-[13.5px] font-semibold text-muted">Pesanan baru</dt>
                    <dd className="num text-[28px] leading-tight font-bold">{angka(d.orders_new)}</dd>
                    <dd className="text-[13px] text-muted">{d.orders_updated > 0 ? `${angka(d.orders_updated)} yang sudah ada diperbarui` : 'Tidak ada yang dobel'}</dd>
                  </div>
                </dl>
                {(skipped.length > 0 || d.cancelled > 0) && (
                  <div className="border-t bg-(--warn-soft) px-4 py-3 text-[13.5px] text-warn sm:px-5">
                    <strong>Tidak ikut diimpor</strong>
                    <ul className="mt-0.5">
                      {skipped.map(([n, why]) => (
                        <li key={why} className="num">
                          {angka(n)} pesanan: {why}
                        </li>
                      ))}
                      {d.cancelled > 0 && <li className="num">{angka(d.cancelled)} pesanan: dibatalkan pembeli</li>}
                    </ul>
                  </div>
                )}
                {d.undated > 0 && (
                  <p className="border-t bg-(--warn-soft) px-4 py-3 text-[13.5px] text-warn sm:px-5">
                    <strong>{angka(d.undated)} pesanan tidak punya tanggal.</strong> {mapping.ordered_at === null ? 'Pilih kolom tanggalnya bila ada. ' : ''}Tanpa itu, pesanannya dicatat pada hari ini.
                  </p>
                )}
                {d.rows.length > 0 && (mapping.name === null || mapping.product === null) && (
                  <p className="border-t bg-(--warn-soft) px-4 py-3 text-[13.5px] text-warn sm:px-5">
                    <strong>Kolom {[mapping.name === null && 'nama customer', mapping.product === null && 'pesanan'].filter(Boolean).join(' dan ')} belum dipilih.</strong> Tanpa itu, pesannya memakai sebutan umum: “Sahabat Seruni” dan “produk Seruni”.
                  </p>
                )}
                {d.rows.length === 0 ? (
                  <Empty title="Tidak ada yang bisa diimpor">Periksa kolom nomor WhatsApp, atau lihat alasannya di atas.</Empty>
                ) : (
                  <div className="overflow-x-auto">
                    <table className="table">
                      <thead>
                        <tr>
                          <th>Customer</th>
                          <th>Pesanan</th>
                          {mapping.total !== null && <th className="r">Total</th>}
                        </tr>
                      </thead>
                      <tbody>
                        {d.rows.slice(0, 8).map((r, i) => (
                          <tr key={i}>
                            <td className="whitespace-nowrap">
                              <span className="font-semibold">{r.name}</span> {r.known && <Chip>Sudah ada</Chip>}
                              <span className="block text-[13px] text-muted">{r.phone}</span>
                            </td>
                            <td>
                              <span className="line-clamp-2 min-w-40">{r.summary || '-'}</span>
                              <span className="block text-[13px] text-muted">{tgl(r.ordered_at)}</span>
                            </td>
                            {mapping.total !== null && <td className="r">{rp(r.total)}</td>}
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </Card>

              {usable > 0 && (
                <Card title="Pesan otomatis">
                  <div className="grid gap-3 border-t p-4 sm:p-5">
                    {d.messages === 0 ? (
                      <p className="text-muted">Tidak ada customer di berkas ini yang bisa dikirimi WhatsApp.</p>
                    ) : (
                      <>
                        <Check checked={send} onChange={(v) => (setSend(v), v || setConsent(false))} label={`Izinkan pesan otomatis ke ${angka(d.messages)} customer`}>
                          Sistem memilih pesannya dari keadaan pesanan. Pesanan yang sudah lama tidak dikirimi. {now && !now.wa_enabled ? 'Pengiriman sekarang masih mati, jadi pesannya menunggu sampai dinyalakan.' : 'Dikirim bertahap pada jam kirim.'}
                        </Check>
                        {send && (
                          <Check checked={consent} onChange={setConsent} label="Customer ini sudah setuju dihubungi lewat WhatsApp">
                            Meta mewajibkannya, dan Shopee serta TikTok Shop membatasi pemakaian data pembeli di luar aplikasinya.
                          </Check>
                        )}
                      </>
                    )}
                  </div>
                </Card>
              )}
              {apply.isError && <ErrorBox error={apply.error} />}
              <div className="flex flex-wrap justify-end gap-2">
                <Link to="/impor" className="btn">
                  Ganti berkas
                </Link>
                <Button tone="main" busy={apply.isPending} disabled={p.isPlaceholderData || (usable === 0 && d.orders_updated === 0) || (send && !consent)} onClick={() => apply.mutate()}>
                  {apply.isPending ? 'Menyimpan…' : 'Simpan data'}
                </Button>
              </div>
            </div>
          )}
        </div>
      </div>
    </>
  )
}

const Check = ({ checked, onChange, label, children }: { checked: boolean; onChange: (v: boolean) => void; label: string; children: ReactNode }) => (
  <label className="flex items-start gap-2.5">
    <input type="checkbox" className="mt-1 size-4 shrink-0 accent-(--brand)" checked={checked} onChange={(e) => onChange(e.target.checked)} />
    <span>
      <span className="font-semibold">{label}</span>
      <span className="block text-[13.5px] text-muted">{children}</span>
    </span>
  </label>
)
