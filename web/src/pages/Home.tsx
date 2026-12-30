import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { CheckCheck, ChevronRight, Clock, MessageCircleX, TriangleAlert, Users } from 'lucide-react'
import type { ReactNode } from 'react'
import { api } from '@/api/client'
import type { Growth } from '@/api/types/Growth'
import type { Now } from '@/api/types/Now'
import { nowQuery, PageTitle } from '@/app/Shell'
import { angka, CHANNEL, channelColor, hariLalu, rp, tgl } from '@/lib/format'
import { homeRoute } from '@/router'
import { Card, cx, Empty, ErrorBox, PeriodPicker, periodText, Skeleton, ContactButton } from '@/ui'
import { Bars } from './Bars'

export default function Home() {
  const now = useQuery(nowQuery)
  const n = now.data
  if (now.isError && !n) return <ErrorBox error={now.error} retry={() => now.refetch()} />
  if (!n) return <Skeleton />
  if (n.customers === 0) return <Start n={n} />
  return (
    <>
      <PageTitle title="Beranda" note={n.last_import ? `Data terakhir diimpor ${hariLalu(n.last_import.days).toLowerCase()} dari ${CHANNEL[n.last_import.channel] ?? n.last_import.channel}` : undefined} />
      <div className="grid gap-5">
        <Notice n={n} />
        <First n={n} />
        <Progress greet={<Greet n={n} />} />
      </div>
    </>
  )
}

/** Belum ada data sama sekali: tunjukkan alurnya, satu langkah pertama. */
function Start({ n }: { n: Now }) {
  const steps = [
    ['Data customer masuk', 'Pesanan dari ERP masuk sendiri. Berkas dari toko lain bisa diunggah.', n.customers > 0],
    ['Nyalakan Otomasi WhatsApp', 'Sistem memilih pesan untuk tiap customer dari keadaan pesanannya.', n.wa_ready && n.wa_enabled],
    ['ChatGerCep melanjutkan', 'Saat customer membalas, percakapannya ditangani ChatGerCep.', false],
  ] as const
  return (
    <div className="card mx-auto mt-4 max-w-2xl p-6 sm:p-9" data-tour="home-start">
      <h1 className="text-[23px]">Mulai dari data customer</h1>
      <ol className="mt-6 grid gap-5">
        {steps.map(([title, text, done], i) => (
          <li key={title} className="flex gap-4">
            <span className={cx('grid size-8 shrink-0 place-items-center rounded-full text-[14px] font-bold', done ? 'bg-brand text-(--on-brand)' : 'bg-soft text-brand-ink')}>{done ? '✓' : i + 1}</span>
            <span>
              <strong className="block text-[15px]">{title}</strong>
              <span className="text-muted">{text}</span>
            </span>
          </li>
        ))}
      </ol>
      <Link to="/impor" className="btn btn-main mt-7 min-h-11 px-5">
        Impor data customer
      </Link>
    </div>
  )
}

/** Satu hal yang menahan pengiriman, bila ada. */
function Notice({ n }: { n: Now }) {
  const text = n.wa_paused
    ? `Pengiriman WhatsApp berhenti: ${n.wa_paused}`
    : n.wa.scheduled > 0 && !n.wa_enabled
      ? `${angka(n.wa.scheduled)} pesan menunggu, tetapi pengirimannya masih mati.`
      : null
  if (!text) return null
  return (
    <div role="status" className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-xl bg-(--warn-soft) px-4 py-3 text-[14px] font-medium text-warn sm:px-5">
      <TriangleAlert size={18} className="shrink-0" />
      <span className="min-w-0 flex-1">{text}</span>
      <Link to="/whatsapp" className="font-semibold underline underline-offset-3">
        Buka pengaturan
      </Link>
    </div>
  )
}

function First({ n }: { n: Now }) {
  const w = n.wa
  const items = [
    [Users, 'Customer', n.customers, 'di data CRM', { to: '/customer' }],
    [Clock, 'Menunggu dikirim', w.scheduled, w.today > 0 ? `${angka(w.today)} terkirim hari ini` : 'Belum ada yang terkirim hari ini', { to: '/whatsapp', search: { status: 'scheduled' } }],
    [CheckCheck, 'Sudah dikirimi', w.sent, w.sent > 0 ? `${Math.round((w.read / w.sent) * 100)}% sudah dibaca` : 'Belum ada', { to: '/whatsapp', search: { status: 'sent' } }],
    [MessageCircleX, 'Gagal', w.failed, w.failed > 0 ? 'Lihat alasannya' : 'Tidak ada yang gagal', { to: '/whatsapp', search: { status: 'failed' } }],
  ] as const
  return (
    <section className="card overflow-hidden" data-tour="home">
      <header className="bar flex min-h-12 items-center justify-between gap-4 px-4 sm:px-5">
        <h2 className="truncate text-[16px] sm:text-[17px]">Otomasi WhatsApp</h2>
        <Link to="/whatsapp" className="flex shrink-0 items-center gap-1 text-[13.5px] font-semibold hover:underline">
          Lihat semua <ChevronRight size={16} />
        </Link>
      </header>
      <div className="grid grid-cols-2 xl:grid-cols-4">
        {items.map(([Icon, label, value, note, link]) => (
          <Link key={label} {...link} className="flex gap-3.5 p-4 hover:bg-(--softer) max-sm:flex-col max-sm:gap-2 sm:p-5">
            <span className="tile">
              <Icon size={22} strokeWidth={1.8} />
            </span>
            <span className="min-w-0">
              <span className="block text-[13.5px] font-medium text-muted">{label}</span>
              <span className={cx('num block text-[27px] leading-tight font-bold', label === 'Gagal' && value > 0 && 'text-bad')}>{angka(value)}</span>
              <span className="block text-[13px] text-muted">{note}</span>
            </span>
          </Link>
        ))}
      </div>
    </section>
  )
}

function Greet({ n }: { n: Now }) {
  return (
    <Card
      title="Perlu disapa lagi"
      note="Terakhir beli 31 sampai 90 hari lalu, belanja terbesar di atas."
      action={
        n.greet.length > 0 && (
          <Link to="/customer" search={{ segment: 'sapa', sort: 'belanja' }} className="link text-[13px]">
            Lihat semua
          </Link>
        )
      }
    >
      {n.greet.length === 0 ? (
        <Empty title="Belum ada">Customer yang produknya kira-kira sudah habis muncul di sini.</Empty>
      ) : (
        <ul>
          {n.greet.map((c) => (
            <Row key={c.id} id={c.id} name={c.name} note={`${hariLalu(c.days)}, ${c.orders_count} kali beli`}>
              <ContactButton c={c} label="Sapa" text={`Halo Kak ${c.name}, ini dari Seruni. Produknya masih ada atau sudah mau habis, Kak?`} />
            </Row>
          ))}
        </ul>
      )}
    </Card>
  )
}

const Row = ({ id, name, note, children }: { id?: number; name: string; note?: string; children: ReactNode }) => (
  <li className="flex items-center gap-3 border-t px-4 py-2.5 sm:px-5">
    <div className="min-w-0 flex-1">
      {id ? (
        <Link to="/customer/$id" params={{ id }} className="block truncate font-semibold hover:underline">
          {name}
        </Link>
      ) : (
        <span className="line-clamp-2 font-semibold">{name}</span>
      )}
      {note && <span className="block truncate text-[13px] text-muted">{note}</span>}
    </div>
    <div className="num shrink-0 font-semibold">{children}</div>
  </li>
)

function Progress({ greet }: { greet: ReactNode }) {
  const search = homeRoute.useSearch()
  const navigate = homeRoute.useNavigate()
  const q = useQuery({ queryKey: ['home', 'growth', search], queryFn: ({ signal }) => api.get<Growth>('/home/growth', search, signal), placeholderData: keepPreviousData })
  const g = q.data
  const total = g?.channels.reduce((a, c) => a + c.value, 0) ?? 0
  const orders = g?.channels.reduce((a, c) => a + c.orders, 0) ?? 0
  const p = g?.previous
  const change = p && p.value > 0 ? Math.round(((total - p.value) / p.value) * 100) : null
  const span = p ? (p.from === p.to ? tgl(p.from) : `${tgl(p.from)} sampai ${tgl(p.to)}`) : ''
  return (
    <>
      <div className="mt-2 flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-[18px]">Belanja customer</h2>
        <div className="flex items-center gap-2">
          <PeriodPicker value={search} onChange={(s) => navigate({ search: s, resetScroll: false })} />
        </div>
      </div>
      {q.isError && !g ? (
        <ErrorBox error={q.error} retry={() => q.refetch()} />
      ) : !g ? (
        <Card>
          <Skeleton rows={7} />
        </Card>
      ) : (
        <div className={cx('grid items-start gap-5 xl:grid-cols-[1.7fr_1fr]', q.isPlaceholderData && 'opacity-60')}>
          <div className="grid gap-5">
            <Card title="Belanja customer yang dikenali" note="Pesanan yang data pembelinya disensor, seperti dari TikTok Shop, tidak ikut dihitung. Ini bukan omzet; omzet semua toko ada di ERP.">
              <div className="px-4 pb-4 sm:px-5">
                <p className="num text-[28px] leading-tight font-bold sm:text-[32px]">{rp(total)}</p>
                {change !== null ? (
                  <p className={cx('text-[13.5px] font-semibold', change >= 0 ? 'text-(--ok)' : 'text-bad')}>
                    {change === 0 ? 'Sama dengan' : `${change > 0 ? 'Naik' : 'Turun'} ${angka(Math.abs(change))}% dari`} {span}
                  </p>
                ) : (
                  span && <p className="text-[13.5px] text-muted">Belum ada data pada {span}</p>
                )}
                <p className="num mt-3 grid grid-cols-2 gap-x-5 gap-y-1.5 text-[13.5px] text-muted sm:flex sm:flex-wrap">
                  {g.channels.map((c) => (
                    <span key={c.channel}>
                      <i className="mr-1.5 inline-block size-2.5 rounded-[3px]" style={{ background: channelColor(c.channel) }} />
                      {CHANNEL[c.channel] ?? c.channel} <strong className="whitespace-nowrap text-ink max-sm:block max-sm:pl-4">{rp(c.value)}</strong>
                    </span>
                  ))}
                </p>
              </div>
              {total > 0 ? <Bars data={g.trend} channels={g.channels.map((c) => c.channel)} monthly={g.unit === 'month'} /> : <Empty title="Belum ada pesanan pada periode ini">Pilih periode lain, atau impor data yang lebih baru.</Empty>}
            </Card>
            <div className="grid items-start gap-5 md:grid-cols-2">
              <Card title="Produk terlaris" note={periodText(search)}>
                {g.products.length === 0 ? <Empty title="Belum ada" /> : <ul>{g.products.map((x) => <Row key={x.name} name={x.name}>{angka(x.qty)} pcs</Row>)}</ul>}
              </Card>
              <Card title="Belanja terbesar" note={periodText(search)}>
                {g.customers.length === 0 ? <Empty title="Belum ada" /> : <ul>{g.customers.map((c) => <Row key={c.id} id={c.id} name={c.name} note={`${angka(c.orders)} pesanan`}>{rp(c.total)}</Row>)}</ul>}
              </Card>
            </div>
          </div>
          <div className="grid gap-5">
            <section className="card divide-y">
              <Fact label="Pesanan" value={angka(orders)}>
                {orders > 0 ? `Rata-rata ${rp(total / orders)} per pesanan` : 'Belum ada pesanan'}
              </Fact>
              <Fact label="Customer yang belanja" value={angka(g.buyers)}>
                {angka(g.returning)} di antaranya beli lebih dari sekali
              </Fact>
            </section>
            {greet}
          </div>
        </div>
      )}
    </>
  )
}

const Fact = ({ label, value, children }: { label: string; value: ReactNode; children?: ReactNode }) => (
  <div className="p-4 sm:px-5">
    <h3 className="text-[13.5px] font-semibold text-muted">{label}</h3>
    <p className="num text-[24px] leading-snug font-bold">{value}</p>
    <p className="text-[13px] text-muted">{children}</p>
  </div>
)
