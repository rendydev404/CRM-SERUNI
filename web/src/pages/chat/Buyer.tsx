import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ChevronRight } from 'lucide-react'
import { type ReactNode, useSyncExternalStore } from 'react'
import { api } from '@/api/client'
import type { ChatCustomer } from '@/api/types/ChatCustomer'
import type { CustomerDetail } from '@/api/types/CustomerDetail'
import { angka, rp, tgl } from '@/lib/format'
import { cx, Face } from '@/ui'

const wide = matchMedia('(min-width: 96rem)')
const watch = (f: () => void) => (wide.addEventListener('change', f), () => wide.removeEventListener('change', f))

const STATE: Record<string, string> = { unpaid: 'Belum bayar', paid: 'Disiapkan', packed: 'Dikemas', shipped: 'Dikirim', completed: 'Selesai', cancelled: 'Batal', refund: 'Dikembalikan' }

/** Siapa yang sedang diajak bicara dan apa yang pernah dibelinya. Hanya di layar lebar; di layar lain ringkasannya ada di judul chat. */
export function Buyer({ name, from, customer }: { name: string; from: string; customer: ChatCustomer | null }) {
  const show = useSyncExternalStore(watch, () => wide.matches)
  const q = useQuery({ queryKey: ['customers', customer?.id], queryFn: ({ signal }) => api.get<CustomerDetail>(`/customers/${customer!.id}`, undefined, signal), enabled: show && !!customer, staleTime: 60_000 })
  if (!show) return null
  const orders = q.data?.orders.slice(0, 5)
  return (
    <aside aria-label={`Tentang ${name}`} className="flex min-h-0 flex-col overflow-y-auto border-l bg-card px-5 pt-7 pb-5">
      <Face name={name} className="size-16 text-[24px]" />
      <h2 className="mt-3.5 text-[17px] leading-tight [overflow-wrap:anywhere]">{name}</h2>
      <p className="mt-0.5 text-[13px] text-muted">{[from, q.data?.profile.city].filter(Boolean).join(', ')}</p>
      {customer ? (
        <>
          <dl className="mt-5 grid grid-cols-2 gap-x-4 gap-y-3.5 border-y py-4">
            <Fact label="Total belanja">{rp(customer.total_spent)}</Fact>
            <Fact label="Pesanan">{angka(customer.orders_count)}</Fact>
            <Fact label="Pertama beli">{q.data ? tgl(q.data.profile.first_order_at) : '…'}</Fact>
            <Fact label="Terakhir beli">{tgl(customer.last_order_at)}</Fact>
          </dl>
          <h3 className="mt-5 text-[13.5px]">Pesanan terbaru</h3>
          {q.isError ? (
            <p className="mt-2 text-[13px] text-bad">{q.error.message}</p>
          ) : !orders ? (
            <div className="mt-3 grid gap-3" role="status" aria-label="Memuat">
              <div className="skel h-12" />
              <div className="skel h-12" />
            </div>
          ) : (
            <ul className="mt-1">
              {orders.map((o) => (
                <li key={o.id} className="border-b py-3 last:border-b-0">
                  <p className="line-clamp-2 text-[13.5px] leading-snug font-medium">{o.summary || 'Tanpa keterangan barang'}</p>
                  <p className="num mt-1 flex justify-between gap-3 text-[12.5px] text-muted">
                    <span>
                      {tgl(o.ordered_at)}
                      {o.status && `, ${(STATE[o.status] ?? o.status).toLowerCase()}`}
                    </span>
                    <span className={cx('font-semibold', o.cancelled ? 'line-through' : 'text-ink')}>{rp(o.total)}</span>
                  </p>
                </li>
              ))}
            </ul>
          )}
          <Link to="/customer/$id" params={{ id: customer.id }} className="link mt-3 inline-flex items-center gap-1 text-[13.5px]">
            Buka data lengkapnya <ChevronRight size={15} />
          </Link>
        </>
      ) : (
        <p className="mt-5 border-t pt-4 text-[13.5px] text-muted">Belum ada pesanan yang tercatat atas akun ini. Begitu ia belanja, riwayatnya muncul di sini.</p>
      )}
    </aside>
  )
}

const Fact = ({ label, children }: { label: string; children: ReactNode }) => (
  <div>
    <dt className="text-[12.5px] text-muted">{label}</dt>
    <dd className="num text-[14.5px] font-semibold">{children}</dd>
  </div>
)
