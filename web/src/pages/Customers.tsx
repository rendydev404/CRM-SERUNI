import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { api } from '@/api/client'
import type { CustomerPage } from '@/api/types/CustomerPage'
import type { CustomerRow } from '@/api/types/CustomerRow'
import { PageTitle } from '@/app/Shell'
import { angka, CHANNEL, channelColor, contact, hariLalu, rp } from '@/lib/format'
import { customersRoute } from '@/router'
import { Card, Chip, cx, Empty, ErrorBox, Face, optionsOf, Pager, Select, Skeleton, ContactButton, WaChip } from '@/ui'

const TABS = [
  [undefined, 'Semua', 'all', 'Satu baris per orang, dikenali dari nomor HP, atau akun Shopee dan TikTok-nya.'],
  ['aktif', 'Aktif', 'aktif', 'Beli dalam 30 hari terakhir.'],
  ['sapa', 'Perlu disapa', 'sapa', 'Terakhir beli 31 sampai 90 hari lalu. Produknya kira-kira sudah habis.'],
  ['hilang', 'Lama tidak beli', 'hilang', 'Tidak beli lebih dari 90 hari.'],
] as const

/** Status pesan otomatis. Yang nomornya disensor toko memang tidak bisa dikirimi. */
const WaState = ({ c }: { c: CustomerRow }) => (c.phone || c.wa_status ? <WaChip status={c.wa_status} /> : <span className="text-[13px] text-muted">Nomor HP disensor</span>)

export default function Customers() {
  const s = customersRoute.useSearch()
  const navigate = customersRoute.useNavigate()
  const set = (p: Partial<typeof s>) => navigate({ search: { ...s, page: undefined, ...p }, resetScroll: 'page' in p })
  const q = useQuery({ queryKey: ['customers', s], queryFn: ({ signal }) => api.get<CustomerPage>('/customers', s, signal), placeholderData: keepPreviousData })
  const d = q.data
  const tab = TABS.find((t) => t[0] === s.segment) ?? TABS[0]
  const filtered = !!(s.q || s.channel)
  return (
    <>
      <PageTitle title="Customer" note={tab[3]} />
      <Card>
        <div className="flex flex-col gap-3 p-3 xl:flex-row xl:items-center xl:justify-between">
          <nav aria-label="Kelompok customer" data-tour="customers" className="flex gap-1 overflow-x-auto [scrollbar-width:none]">
            {TABS.map(([k, label, count]) => (
              <Link key={label} to="/customer" search={{ ...s, segment: k, page: undefined }} className="tab" data-on={s.segment === k} aria-current={s.segment === k ? 'page' : undefined}>
                {label} <span>{d && angka(d.counts[count])}</span>
              </Link>
            ))}
          </nav>
          <div className="flex flex-wrap gap-2">
            <Select aria-label="Sumber belanja" className="w-auto max-sm:flex-1" value={s.channel ?? ''} options={[{ value: '', label: 'Semua sumber' }, ...optionsOf(CHANNEL, channelColor)]} onChange={(v) => set({ channel: (v || undefined) as typeof s.channel })} />
            <Select aria-label="Urutkan" className="w-auto max-sm:flex-1" value={s.sort ?? ''} options={optionsOf({ '': 'Terakhir beli', belanja: 'Belanja terbesar', sering: 'Paling sering beli' })} onChange={(v) => set({ sort: (v || undefined) as typeof s.sort })} />
          </div>
        </div>
        {s.q && (
          <p className="flex flex-wrap items-center gap-x-3 border-t px-4 py-2.5 sm:px-5">
            <span>
              Hasil pencarian <strong>{s.q}</strong>
            </span>
            <button type="button" className="link" onClick={() => set({ q: undefined })}>
              Hapus
            </button>
          </p>
        )}
        {q.isError && !d ? (
          <ErrorBox error={q.error} retry={() => q.refetch()} />
        ) : !d ? (
          <Skeleton />
        ) : d.rows.length === 0 ? (
          <Empty title={filtered ? 'Tidak ada yang cocok' : 'Belum ada customer di sini'}>
            {filtered ? (
              <Link to="/customer" className="link">
                Hapus pencarian
              </Link>
            ) : (
              'Customer muncul otomatis dari pesanan di ERP dan data yang diimpor.'
            )}
          </Empty>
        ) : (
          <div className={cx(q.isPlaceholderData && 'opacity-60')}>
            <table className="table max-md:hidden">
              <thead>
                <tr>
                  <th>Customer</th>
                  <th>Sumber</th>
                  <th className="r">Pesanan</th>
                  <th className="r">Total belanja</th>
                  <th>Terakhir beli</th>
                  <th>Pesan otomatis</th>
                  <th>
                    <span className="sr-only">Chat</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {d.rows.map((c) => (
                  <tr key={c.id} className="[&>td]:align-middle!">
                    <td>
                      <span className="flex items-center gap-3">
                        <Face name={c.name} className="size-9 text-[13.5px]" />
                        <span className="min-w-0">
                          <Link to="/customer/$id" params={{ id: c.id }} className="font-semibold hover:underline">
                            {c.name}
                          </Link>
                          <span className="block text-[13px] text-muted">{[contact(c) !== `@${c.name}` && contact(c), c.city].filter(Boolean).join(', ')}</span>
                        </span>
                      </span>
                    </td>
                    <td>{CHANNEL[c.channel] ?? c.channel}</td>
                    <td className="r">{angka(c.orders_count)}</td>
                    <td className="r font-semibold">{rp(c.total_spent)}</td>
                    <td className="whitespace-nowrap">{hariLalu(c.days)}</td>
                    <td>{c.opted_out ? <Chip>Jangan dihubungi</Chip> : <WaState c={c} />}</td>
                    <td className="r">{!c.opted_out && <ContactButton c={c} />}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <ul className="md:hidden">
              {d.rows.map((c) => (
                <li key={c.id} className="flex items-center gap-3 border-t px-4 py-3">
                  <Face name={c.name} className="size-10 text-[15px]" />
                  <Link to="/customer/$id" params={{ id: c.id }} className="min-w-0 flex-1">
                    <span className="block truncate font-semibold">{c.name}</span>
                    <span className="block truncate text-[13px] text-muted">
                      {hariLalu(c.days)}, {CHANNEL[c.channel]}
                    </span>
                    <span className="mt-1 block">{c.opted_out ? <Chip>Jangan dihubungi</Chip> : <WaState c={c} />}</span>
                  </Link>
                  <div className="num text-right font-semibold">
                    {rp(c.total_spent)}
                    <span className="block text-[13px] font-normal text-muted">{angka(c.orders_count)} pesanan</span>
                  </div>
                </li>
              ))}
            </ul>
            <Pager page={d.page} perPage={d.per_page} total={d.total} onPage={(p) => set({ page: p })} />
          </div>
        )}
      </Card>
    </>
  )
}
