import { keepPreviousData, useMutation, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, Bot, BotOff, ContactRound, Hand, SlidersHorizontal, Sparkles } from 'lucide-react'
import { Fragment, lazy, Suspense, useState } from 'react'
import { toast } from 'sonner'
import { api } from '@/api/client'
import { useMe } from '@/api/me'
import type { ChatPage } from '@/api/types/ChatPage'
import type { ChatRow } from '@/api/types/ChatRow'
import type { ChatTabs } from '@/api/types/ChatTabs'
import type { ChatThread } from '@/api/types/ChatThread'
import { angka, isoDate, jam, rp, tgl, tglPendek, today } from '@/lib/format'
import { useLive } from '@/lib/live'
import { chatRoute } from '@/router'
import { Button, Chip, cx, Empty, ErrorBox, Skeleton } from '@/ui'
import { BrandLogo, CHANNEL, type Channel } from '@/ui/brands'
import { Search } from '@/ui/Search'
import { Bubble, Tick, when, WHO, WriteBox } from './chat/parts'
import { ShopList, ShopThreadView } from './chat/Shop'

/** Dimuat hanya saat aturan sebuah kontak dibuka. */
const ContactForm = lazy(() => import('./Contacts').then((m) => ({ default: m.ContactForm })))

/** Pesan baru dikabari server saat itu juga. Bertanya berkala hanya cadangan, dan baru sering bila sambungannya putus. */
const useEvery = () => (useLive() ? 60_000 : 5_000)
export default function Chat() {
  const s = chatRoute.useSearch()
  const every = useEvery()
  const tabs = useQuery({ queryKey: ['chat-tabs'], queryFn: ({ signal }) => api.get<ChatTabs>('/chat-tabs', undefined, signal), refetchInterval: every }).data
  const now: Channel = s.ch ?? 'whatsapp'
  return (
    <div className="card grid h-[calc(100dvh-68px-2rem-var(--dock))] min-h-96 overflow-hidden sm:h-[calc(100dvh-68px-3rem-var(--dock))] lg:grid-cols-[22.5rem_1fr]">
      <section aria-label="Daftar chat" data-tour="chat-list" className={cx('flex min-h-0 min-w-0 flex-col lg:border-r', !!s.id && 'max-lg:hidden')}>
        <div className="flex items-center justify-between gap-3 px-4 pt-4">
          <h1 className="text-[19px]">Chat</h1>
          <Link to={s.ch ? '/chat/ai' : '/chat/kontak'} className="btn btn-sm">
            {s.ch ? <Sparkles size={15} /> : <ContactRound size={15} />} {s.ch ? 'Pengetahuan AI' : 'Kontak'}
          </Link>
        </div>
        <nav aria-label="Aplikasi" className="channels mt-3">
          {(['whatsapp', 'shopee', 'tiktok'] as const).map((c) => (
            <Link key={c} to="/chat" search={{ ch: c === 'whatsapp' ? undefined : c }} data-on={c === now} aria-current={c === now ? 'page' : undefined}>
              <BrandLogo channel={c} /> {CHANNEL[c]}
              {!!tabs?.[c] && (
                <span className="num" title={`${angka(tabs[c])} perlu dibalas`}>
                  {tabs[c] > 99 ? '99+' : tabs[c]}
                </span>
              )}
            </Link>
          ))}
        </nav>
        {s.ch ? <ShopList key={s.ch} channel={s.ch} every={every} /> : <WaList />}
      </section>
      {s.id ? (
        s.ch ? (
          <ShopThreadView key={s.id} id={s.id} every={every} />
        ) : (
          <Thread key={s.id} id={s.id} />
        )
      ) : (
        <div data-tour="chat-room" className="grid place-items-center p-6 text-center text-muted max-lg:hidden">
          <p>Pilih satu chat untuk membaca percakapannya.</p>
        </div>
      )}
    </div>
  )
}

function WaList() {
  const s = chatRoute.useSearch()
  const go = chatRoute.useNavigate()
  const [limit, setLimit] = useState(30)
  const every = useEvery()
  const q = useQuery({
    queryKey: ['chats', s.q, s.waiting, limit],
    queryFn: ({ signal }) => api.get<ChatPage>('/chats', { q: s.q, waiting: s.waiting, limit }, signal),
    refetchInterval: every,
    placeholderData: keepPreviousData,
  })
  const d = q.data
  return (
    <>
        <div className="grid gap-3 p-4 pb-3">
          <div className="flex">
            <Search full value={s.q} label="Cari nama atau nomor HP" onChange={(v) => go({ search: { ...s, q: v }, replace: true })} />
          </div>
          <nav aria-label="Kelompok chat" className="flex gap-1">
            {([undefined, true] as const).map((w) => (
              <Link key={String(w)} to="/chat" search={{ ...s, waiting: w }} className="tab" data-on={s.waiting === w} aria-current={s.waiting === w ? 'page' : undefined}>
                {w ? 'Perlu dibalas' : 'Semua'} {w && d && <span>{angka(d.waiting)}</span>}
              </Link>
            ))}
          </nav>
        </div>
        {d?.problem && (
          <p role="alert" className="border-t bg-(--warn-soft) px-4 py-2.5 text-[13px] text-warn">
            {d.problem} Yang tampil adalah chat yang sudah tersimpan.
          </p>
        )}
        <div className="min-h-0 flex-1 overflow-y-auto">
          {q.isError && !d ? (
            <ErrorBox error={q.error} retry={() => q.refetch()} />
          ) : !d ? (
            <Skeleton />
          ) : d.rows.length === 0 ? (
            !d.connected ? (
              <Empty title="Belum tersambung ke ChatGerCep">Kunci ChatGerCep belum dipasang di server, jadi chat belum bisa diambil.</Empty>
            ) : s.q ? (
              <Empty title="Tidak ada yang cocok" />
            ) : s.waiting ? (
              <Empty title="Semua sudah dibalas">Chat yang belum dijawab AI maupun admin muncul di sini.</Empty>
            ) : (
              <Empty title="Belum ada chat">Pesan otomatis yang terkirim dan balasan customer muncul di sini.</Empty>
            )
          ) : (
            <ul>
              {d.rows.map((r) => (
                <li key={r.id} className="border-t">
                  <Link to="/chat" search={{ ...s, id: r.id }} className={cx('block px-4 py-3', r.id === s.id ? 'bg-soft' : 'hover:bg-(--softer)')} aria-current={r.id === s.id ? 'true' : undefined}>
                    <span className="flex items-baseline justify-between gap-3">
                      <span className="truncate font-semibold">{r.name}</span>
                      <time className="num shrink-0 text-[12.5px] text-muted">{when(r.last_at)}</time>
                    </span>
                    <span className="mt-0.5 flex items-center gap-1.5 text-muted">
                      <Tick status={r.last_status} bare />
                      <span className="min-w-0 flex-1 truncate text-[13px] text-muted">
                        {WHO[r.last_by] && <span className={cx(r.last_by === 'admin' && 'font-semibold text-brand-ink')}>{WHO[r.last_by]}: </span>}
                        {r.snippet}
                      </span>
                      {r.waiting ? <Chip tone="warn">Perlu dibalas</Chip> : r.ai_silent ? <Chip>Tanpa AI</Chip> : r.ai !== 'on' && <Chip>AI dijeda</Chip>}
                    </span>
                  </Link>
                </li>
              ))}
              {d.more && (
                <li className="border-t p-3 text-center">
                  <Button small busy={q.isPlaceholderData} onClick={() => setLimit(limit + 60)}>
                    Tampilkan lebih banyak
                  </Button>
                </li>
              )}
            </ul>
          )}
        </div>
    </>
  )
}

function Thread({ id }: { id: number }) {
  const s = chatRoute.useSearch()
  const [limit, setLimit] = useState(50)
  const every = useEvery()
  const q = useQuery({
    queryKey: ['chat', id, limit],
    queryFn: ({ signal }) => api.get<ChatThread>(`/chats/${id}`, { limit }, signal),
    refetchInterval: every,
    placeholderData: keepPreviousData,
  })
  const reply = useMutation({ mutationFn: (text: string) => api.post(`/chats/${id}/reply`, { text }), onError: (e) => toast.error(e.message, { duration: 9000 }) })
  const d = q.data
  const back = (
    <Link to="/chat" search={{ ...s, id: undefined }} aria-label="Kembali ke daftar chat" className="-ml-2 grid size-10 shrink-0 place-items-center rounded-lg hover:bg-soft lg:hidden">
      <ArrowLeft size={20} />
    </Link>
  )
  if (!d)
    return (
      <section className="min-w-0 p-4">
        {back}
        {q.isError ? <ErrorBox error={q.error} retry={() => q.refetch()} /> : <Skeleton />}
      </section>
    )
  const c = d.customer
  return (
    <section aria-label={`Chat dengan ${d.chat.name}`} data-tour="chat-thread" className="flex min-h-0 min-w-0 flex-col">
      <header className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b px-4 py-3 sm:px-5">
        {back}
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-[16px]">
            {c ? (
              <Link to="/customer/$id" params={{ id: c.id }} className="hover:underline">
                {d.chat.name}
              </Link>
            ) : (
              d.chat.name
            )}
          </h2>
          <p className="truncate text-[13px] text-muted">
            {c ? [`${angka(c.orders_count)} pesanan, ${rp(c.total_spent)}`, c.last_summary && `terakhir ${c.last_summary}`].filter(Boolean).join(', ') : `+${d.chat.phone.replace(/^\+/, '')}, belum ada di data customer`}
          </p>
        </div>
        {d.chat.started && <Ai key={d.chat.id} chat={d.chat} />}
      </header>
      {/* column-reverse: selalu mulai dari pesan terbaru, dan posisi baca tidak melompat saat pesan lama dimuat. */}
      <div className="flex min-h-0 flex-1 flex-col-reverse overflow-y-auto bg-(--strip) px-4 py-4 sm:px-5" tabIndex={0} role="log" aria-label="Isi percakapan">
        <div className="grid gap-2">
          {d.more && (
            <Button small className="mb-2 justify-self-center" busy={q.isPlaceholderData} onClick={() => setLimit(limit + 100)}>
              Pesan sebelumnya
            </Button>
          )}
          {d.messages.map((m, i) => {
            const day = isoDate(m.at)
            const prev = d.messages[i - 1]
            return (
              <Fragment key={`${m.by}${m.id}`}>
                {(!prev || isoDate(prev.at) !== day) && <p className="my-2 justify-self-center rounded-full bg-card px-3 py-1 text-[12.5px] font-medium text-muted">{day === today() ? 'Hari ini' : tgl(day)}</p>}
                <Bubble m={m} />
              </Fragment>
            )
          })}
          {reply.isPending && <Bubble m={{ id: 0, by: 'admin', text: reply.variables, error: null, status: null, template: false, at: new Date(reply.submittedAt).toISOString() }} sending />}
        </div>
      </div>
      <Composer id={id} until={d.reply_until} replied={d.replied} ai={d.chat.ai_silent ? 'silent' : d.chat.ai} busy={reply.isPending} send={(text, failed) => reply.mutate(text, { onError: failed })} />
    </section>
  )
}

function Ai({ chat }: { chat: ChatRow }) {
  const on = chat.ai === 'on'
  const [open, setOpen] = useState(false)
  const m = useMutation({
    mutationFn: () => api.put(`/chats/${chat.id}/ai`, { on: !on }),
    onSuccess: () => toast.success(on ? 'AI berhenti di chat ini selama 24 jam. Silakan dibalas.' : 'AI menjawab lagi di chat ini.'),
    onError: (e) => toast.error(e.message),
  })
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <span className={cx('flex items-center gap-1.5 text-[13px] font-semibold', on && !chat.ai_silent ? 'text-(--ok)' : 'text-muted')}>
        {chat.ai_silent ? <BotOff size={16} /> : <Bot size={16} />}
        {chat.ai_silent ? 'AI tidak membalas kontak ini' : on ? 'Dijawab AI' : chat.ai === 'muted' ? 'AI diam' : `AI dijeda${chat.paused_until ? ` sampai ${isoDate(chat.paused_until) === today() ? '' : `${tglPendek(isoDate(chat.paused_until))}, `}${jam(chat.paused_until)}` : ''}`}
      </span>
      <span className="flex gap-2">
        {!chat.ai_silent && (
          <Button small busy={m.isPending} onClick={() => m.mutate()}>
            {on ? (
              <>
                <Hand size={15} /> Ambil alih
              </>
            ) : (
              'Serahkan ke AI'
            )}
          </Button>
        )}
        <Button small onClick={() => setOpen(true)}>
          <SlidersHorizontal size={15} /> Aturan AI
        </Button>
      </span>
      {open && (
        <Suspense>
          <ContactForm phone={chat.phone} name={chat.name === chat.phone ? '' : chat.name} rule={chat.contact_rule} onClose={() => setOpen(false)} />
        </Suspense>
      )}
    </div>
  )
}

function Composer({ id, until, replied, ai, busy, send }: { id: number; until: string | null; replied: boolean; ai: string; busy: boolean; send: (text: string, failed: () => void) => void }) {
  const admin = useMe().role === 'admin'
  if (!until)
    return (
      <p className="border-t px-4 py-3.5 text-[13.5px] text-muted sm:px-5">
        {replied ? 'Sudah lebih dari 24 jam sejak customer terakhir chat, jadi WhatsApp tidak menerima balasan biasa.' : 'Customer ini belum pernah membalas, jadi WhatsApp belum menerima balasan biasa.'} Kotak balas muncul begitu customer mengirim pesan.
      </p>
    )
  return (
    <WriteBox id={`wa${id}`} max={4000} busy={busy} send={send}>
      Dikirim dari nomor resmi Seruni, bisa sampai {isoDate(until) === today() ? '' : `${tglPendek(isoDate(until))}, `}pukul {jam(until)}.{ai === 'on' && ' AI berhenti dulu di chat ini setelah Anda membalas.'}
      {admin && ai === 'muted' && ' Chat ini dibisukan penyaring ChatGerCep.'}
    </WriteBox>
  )
}
