import { keepPreviousData, useMutation, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, Bot, BotOff, Check, CheckCheck, CircleAlert, ContactRound, Hand, SendHorizontal, SlidersHorizontal, UserRound } from 'lucide-react'
import { Fragment, lazy, type ReactNode, Suspense, useState } from 'react'
import { toast } from 'sonner'
import { api } from '@/api/client'
import { useMe } from '@/api/me'
import type { ChatMessage } from '@/api/types/ChatMessage'
import type { ChatPage } from '@/api/types/ChatPage'
import type { ChatRow } from '@/api/types/ChatRow'
import type { ChatThread } from '@/api/types/ChatThread'
import { angka, isoDate, jam, rp, tgl, tglPendek, today } from '@/lib/format'
import { useLive } from '@/lib/live'
import { chatRoute } from '@/router'
import { Button, Chip, cx, Empty, ErrorBox, Skeleton, Textarea } from '@/ui'
import { Search } from '@/ui/Search'

/** Dimuat hanya saat aturan sebuah kontak dibuka. */
const ContactForm = lazy(() => import('./Contacts').then((m) => ({ default: m.ContactForm })))

/** Pesan baru dikabari server saat itu juga. Bertanya berkala hanya cadangan, dan baru sering bila sambungannya putus. */
const useEvery = () => (useLive() ? 60_000 : 5_000)
const WHO: Record<string, string> = { ai: 'AI', admin: 'Admin', crm: 'Pesan otomatis' }
const LABEL: Record<string, string> = { ai: 'AI ChatGerCep', admin: 'Admin', crm: 'Pesan otomatis dari CRM' }

export default function Chat() {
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
    <div className="card grid h-[calc(100dvh-68px-2rem-var(--dock))] min-h-96 overflow-hidden sm:h-[calc(100dvh-68px-3rem-var(--dock))] lg:grid-cols-[21rem_1fr]">
      <section aria-label="Daftar chat" data-tour="chat-list" className={cx('flex min-h-0 min-w-0 flex-col lg:border-r', !!s.id && 'max-lg:hidden')}>
        <div className="grid gap-3 p-4 pb-3">
          <div className="flex items-center justify-between gap-3">
            <h1 className="text-[19px]">Chat</h1>
            <Link to="/chat/kontak" className="btn btn-sm">
              <ContactRound size={15} /> Kontak
            </Link>
          </div>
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
      </section>
      {s.id ? (
        <Thread key={s.id} id={s.id} />
      ) : (
        <div data-tour="chat-room" className="grid place-items-center p-6 text-center text-muted max-lg:hidden">
          <p>Pilih satu chat untuk membaca percakapannya.</p>
        </div>
      )}
    </div>
  )
}

/** Tanda seperti di WhatsApp: satu centang terkirim, dua centang sampai, dua centang biru dibaca. */
const TICK: Record<string, [typeof Check, string, string]> = {
  sent: [Check, 'Terkirim', ''],
  delivered: [CheckCheck, 'Sampai', ''],
  read: [CheckCheck, 'Dibaca', 'text-brand-ink'],
  failed: [CircleAlert, 'Gagal', 'text-bad'],
}
function Tick({ status, bare }: { status: string | null; bare?: boolean }) {
  const t = TICK[status ?? '']
  if (!t) return null
  const [Icon, label, color] = t
  return (
    <span className={cx('inline-flex shrink-0 items-center gap-1', color)} title={bare ? label : undefined}>
      <Icon size={bare ? 15 : 14} strokeWidth={2.2} role={bare ? 'img' : undefined} aria-label={bare ? label : undefined} aria-hidden={bare ? undefined : true} />
      {!bare && label}
    </span>
  )
}

const when = (at: string) => (isoDate(at) === today() ? jam(at) : tglPendek(isoDate(at)))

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

function Bubble({ m, sending }: { m: ChatMessage; sending?: boolean }) {
  const mine = m.by !== 'customer'
  const admin = m.by === 'admin'
  return (
    <div className={cx('max-w-[85%] sm:max-w-[72%]', mine ? 'justify-self-end' : 'justify-self-start')}>
      {admin ? (
        <p className="by-admin mb-1 ml-auto flex w-fit items-center gap-1 rounded-full px-2.5 py-0.5 text-[12px] font-bold">
          <UserRound size={13} strokeWidth={2.6} aria-hidden /> {LABEL.admin}
        </p>
      ) : (
        mine && <p className="mb-0.5 text-right text-[12px] font-semibold text-muted">{m.by === 'ai' && m.template ? 'Pesan otomatis' : LABEL[m.by]}</p>
      )}
      <div className={cx('rounded-xl px-3.5 py-2', mine ? 'rounded-br-sm' : 'rounded-bl-sm', admin ? 'by-admin' : mine ? 'bg-soft' : 'bg-card', sending && 'opacity-60')}>
        <p className="whitespace-pre-line [overflow-wrap:anywhere]">{linked(m.text)}</p>
        <p className="num mt-0.5 flex items-center justify-end gap-2 text-[11.5px] text-muted">
          {sending ? 'Mengirim…' : jam(m.at)}
          <Tick status={m.status} />
        </p>
      </div>
      {m.error && <p className="mt-0.5 text-right text-[12.5px] font-medium text-bad">Tidak terkirim. {m.error}</p>}
    </div>
  )
}
/** Alamat web di dalam pesan bisa dibuka. Tanda baca di ujungnya bukan bagian dari alamat. */
const linked = (text: string): ReactNode[] =>
  text.split(/(https?:\/\/[^\s<>"]+[^\s<>".,!?;:)\]])/g).map((t, i) =>
    i % 2 ? (
      <a key={i} href={t} target="_blank" rel="noopener noreferrer" className="link underline underline-offset-2">
        {t}
      </a>
    ) : (
      t
    ),
  )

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

/** Tulisan yang belum dikirim tetap ada saat berpindah chat. */
const drafts = new Map<number, string>()

function Composer({ id, until, replied, ai, busy, send }: { id: number; until: string | null; replied: boolean; ai: string; busy: boolean; send: (text: string, failed: () => void) => void }) {
  const admin = useMe().role === 'admin'
  const [text, setText] = useState(drafts.get(id) ?? '')
  const write = (v: string) => (drafts.set(id, v), setText(v))
  if (!until)
    return (
      <p className="border-t px-4 py-3.5 text-[13.5px] text-muted sm:px-5">
        {replied ? 'Sudah lebih dari 24 jam sejak customer terakhir chat, jadi WhatsApp tidak menerima balasan biasa.' : 'Customer ini belum pernah membalas, jadi WhatsApp belum menerima balasan biasa.'} Kotak balas muncul begitu customer mengirim pesan.
      </p>
    )
  const submit = () => {
    const t = text.trim()
    if (!t || busy) return
    write('')
    // Gagal: tulisannya dikembalikan, kecuali sudah mulai menulis yang baru.
    send(t, () => !drafts.get(id) && write(t))
  }
  return (
    <form
      className="border-t p-3 sm:px-5"
      onSubmit={(e) => {
        e.preventDefault()
        submit()
      }}
    >
      <div className="flex items-end gap-2">
        <Textarea
          aria-label="Tulis balasan"
          placeholder="Tulis balasan"
          rows={1}
          maxLength={4000}
          className="field-sizing-content max-h-36 min-h-11 resize-none py-2.5"
          value={text}
          onChange={(e) => write(e.target.value)}
          onKeyDown={(e) => {
            // Di HP, Enter tetap membuat baris baru.
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing && matchMedia('(pointer: fine)').matches) {
              e.preventDefault()
              submit()
            }
          }}
        />
        <Button type="submit" tone="main" className="h-11" disabled={!text.trim()} busy={busy}>
          <SendHorizontal size={17} /> Kirim
        </Button>
      </div>
      <p className="mt-1.5 text-[12.5px] text-muted">
        Dikirim dari nomor resmi Seruni, bisa sampai {isoDate(until) === today() ? '' : `${tglPendek(isoDate(until))}, `}pukul {jam(until)}.{ai === 'on' && ' AI berhenti dulu di chat ini setelah Anda membalas.'}
        {admin && ai === 'muted' && ' Chat ini dibisukan penyaring ChatGerCep.'}
      </p>
    </form>
  )
}
