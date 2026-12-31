import { keepPreviousData, useMutation, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, Bot, BotOff, ContactRound, Hand, SlidersHorizontal, Sparkles } from 'lucide-react'
import { type CSSProperties, lazy, Suspense, useState } from 'react'
import { toast } from 'sonner'
import { api } from '@/api/client'
import { useMe } from '@/api/me'
import type { ChatPage } from '@/api/types/ChatPage'
import type { ChatRow } from '@/api/types/ChatRow'
import type { ChatTabs } from '@/api/types/ChatTabs'
import type { ChatThread } from '@/api/types/ChatThread'
import { angka, isoDate, jam, tglPendek, today } from '@/lib/format'
import { useLive } from '@/lib/live'
import { chatRoute } from '@/router'
import { Flower } from '@/brand/Flower'
import { Button, cx, Empty, ErrorBox, Face, Skeleton, Switch } from '@/ui'
import { BrandLogo, CHANNEL, type Channel } from '@/ui/brands'
import { Search } from '@/ui/Search'
import { Buyer } from './chat/Buyer'
import { waNote } from './chat/Media'
import { ChatRowLink, ChatRows, ChatRowsLoading, type Line, plainLabel, spent, Talk, Tick, WHO, WriteBox } from './chat/parts'
import { ShopList, ShopThreadView } from './chat/Shop'

/** Dimuat hanya saat aturan sebuah kontak dibuka. */
const ContactForm = lazy(() => import('./Contacts').then((m) => ({ default: m.ContactForm })))

/** Pesan baru dikabari server saat itu juga. Bertanya berkala hanya cadangan, dan baru sering bila sambungannya putus. */
const useEvery = () => (useLive() ? 60_000 : 5_000)
const CHANNELS = ['whatsapp', 'shopee', 'tiktok'] as const
export default function Chat() {
  const s = chatRoute.useSearch()
  const every = useEvery()
  const tabs = useQuery({ queryKey: ['chat-tabs'], queryFn: ({ signal }) => api.get<ChatTabs>('/chat-tabs', undefined, signal), refetchInterval: every }).data
  const now: Channel = s.ch ?? 'whatsapp'
  return (
    <div className={cx('grid h-[calc(100dvh-var(--head)-var(--dock))] min-h-96 overflow-hidden bg-card lg:grid-cols-[23.5rem_minmax(0,1fr)] lg:rounded-t-[22px]', !!s.id && '2xl:grid-cols-[23.5rem_minmax(0,1fr)_20rem]')}>
      <section aria-label="Daftar chat" data-tour="chat-list" className={cx('flex min-h-0 min-w-0 flex-col lg:border-r', !!s.id && 'max-lg:hidden')}>
        <div className="flex items-center justify-between gap-3 px-5 pt-4">
          <h1 className="text-[21px]">Chat</h1>
          <span className="flex gap-2">
            {!s.ch && (
              <Link to="/chat/kontak" className="btn btn-sm">
                <ContactRound size={15} /> Kontak
              </Link>
            )}
            <Link to="/chat/ai" className="btn btn-sm">
              <Sparkles size={15} /> Pengetahuan AI
            </Link>
          </span>
        </div>
        <nav aria-label="Aplikasi" className="channels mx-4 mt-3.5" style={{ '--at': CHANNELS.indexOf(now) } as CSSProperties}>
          {CHANNELS.map((c) => (
            <Link key={c} to="/chat" search={{ ch: c === 'whatsapp' ? undefined : c }} data-on={c === now} aria-current={c === now ? 'page' : undefined}>
              <BrandLogo channel={c} size={17} /> {CHANNEL[c]}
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
        <div data-tour="chat-room" className="grid place-content-center justify-items-center bg-(--strip) p-6 text-center max-lg:hidden">
          <Flower className="size-28" />
          <h2 className="mt-5 text-[17px]">Pilih percakapan</h2>
          <p className="mt-1 max-w-72 text-muted">{tabs?.[now] ? `${angka(tabs[now])} chat ${CHANNEL[now]} masih menunggu dibalas.` : `Tidak ada chat ${CHANNEL[now]} yang menunggu dibalas.`}</p>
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
        {d && <WaAi on={d.ai_on} connected={d.connected} />}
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
            <ChatRowsLoading />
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
            <ChatRows more={d.more} busy={q.isPlaceholderData} onMore={() => setLimit(limit + 60)}>
              {d.rows.map((r) => (
                <ChatRowLink
                  key={r.id}
                  search={{ ...s, id: r.id }}
                  on={r.id === s.id}
                  name={r.name}
                  at={r.last_at}
                  // Reaksi selalu dari customer, sedangkan last_by tetap yang terakhir bicara.
                  who={r.snippet === '[Reaction]' ? undefined : WHO[r.last_by]}
                  admin={r.last_by === 'admin'}
                  text={plainLabel(r.snippet)}
                  waiting={r.waiting}
                  tick={<Tick status={r.last_status} bare />}
                  chip={!r.waiting && d.ai_on && (r.ai_silent || r.ai !== 'on') ? <BotOff size={15} className="shrink-0 text-muted" role="img" aria-label={r.ai_silent ? 'Tanpa AI' : 'AI dijeda'} /> : null}
                />
              ))}
            </ChatRows>
          )}
        </div>
    </>
  )
}

/** Sakelar utama balasan AI. Pesan otomatis berbayar diatur di menu Otomasi WhatsApp dan tidak terpengaruh. */
function WaAi({ on, connected }: { on: boolean; connected: boolean }) {
  const admin = useMe().role === 'admin'
  const m = useMutation({
    mutationFn: (on: boolean) => api.put('/chat-ai', { on }),
    onSuccess: (_, on) => toast.success(on ? 'Balasan AI WhatsApp dinyalakan.' : 'Balasan AI WhatsApp dimatikan. Pesan otomatis berbayar tidak ikut mati.'),
    onError: (e) => toast.error(e.message),
  })
  return (
    <div className="mx-4 mt-3 flex items-center gap-3 rounded-2xl bg-(--softer) px-3.5 py-3">
      <span className={cx('shrink-0', on ? 'text-brand-ink' : 'text-muted')}>{on ? <Bot size={20} /> : <BotOff size={20} />}</span>
      <div className="min-w-0 flex-1">
        <h2 className="text-[14px]">Balasan AI WhatsApp</h2>
        <p className="text-[12.5px] leading-snug text-muted">
          {on ? 'AI menjawab chat yang masuk.' : 'Chat yang masuk dibalas tim.'} {connected ? 'Pesan otomatis berbayar tidak ikut berubah.' : 'Berlaku begitu ChatGerCep tersambung.'}
        </p>
      </div>
      <Switch on={on} label="Balasan AI WhatsApp" busy={!admin || m.isPending} onChange={(v) => m.mutate(v)} />
    </div>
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
  const lines: Line[] = d.messages.map((m) => ({ m, note: waNote(m, d.chat.name) }))
  if (reply.isPending) lines.push({ m: { id: 0, by: 'admin', text: reply.variables, error: null, status: null, template: false, media: null, at: new Date(reply.submittedAt).toISOString() }, sending: true })
  return (
    <>
      <section aria-label={`Chat dengan ${d.chat.name}`} data-tour="chat-thread" className="flex min-h-0 min-w-0 flex-col bg-(--strip)">
        <header className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b bg-card px-4 py-2.5 sm:px-6">
          {back}
          <Face name={d.chat.name} className="size-10 text-[15px]" />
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
              {c ? spent(c) : `+${d.chat.phone.replace(/^\+/, '')}, belum ada di data customer`}
            </p>
          </div>
          {d.chat.started && <Ai key={d.chat.id} chat={d.chat} off={!d.ai_on} />}
        </header>
        <Talk name={d.chat.name} lines={lines} more={d.more} busy={q.isPlaceholderData} onMore={() => setLimit(limit + 100)} />
        <Composer id={id} until={d.reply_until} replied={d.replied} ai={!d.ai_on ? 'off' : d.chat.ai_silent ? 'silent' : d.chat.ai} busy={reply.isPending} send={(text, failed) => reply.mutate(text, { onError: failed })} />
      </section>
      <Buyer name={d.chat.name} from={`+${d.chat.phone.replace(/^\+/, '')}`} customer={c} />
    </>
  )
}

function Ai({ chat, off }: { chat: ChatRow; off: boolean }) {
  const on = chat.ai === 'on'
  const [open, setOpen] = useState(false)
  const m = useMutation({
    mutationFn: () => api.put(`/chats/${chat.id}/ai`, { on: !on }),
    onSuccess: () => toast.success(on ? 'AI berhenti di chat ini selama 24 jam. Silakan dibalas.' : 'AI menjawab lagi di chat ini.'),
    onError: (e) => toast.error(e.message),
  })
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <span className={cx('flex items-center gap-1.5 text-[13px] font-semibold', on && !chat.ai_silent && !off ? 'text-(--ok)' : 'text-muted')}>
        {off || chat.ai_silent ? <BotOff size={16} /> : <Bot size={16} />}
        {off ? 'Balasan AI sedang mati' : chat.ai_silent ? 'AI tidak membalas kontak ini' : on ? 'Dijawab AI' : chat.ai === 'muted' ? 'AI diam' : `AI dijeda${chat.paused_until ? ` sampai ${isoDate(chat.paused_until) === today() ? '' : `${tglPendek(isoDate(chat.paused_until))}, `}${jam(chat.paused_until)}` : ''}`}
      </span>
      <span className="flex gap-2">
        {!off && !chat.ai_silent && (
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
      <p className="border-t px-4 py-3.5 text-[13.5px] text-muted sm:px-6">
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
