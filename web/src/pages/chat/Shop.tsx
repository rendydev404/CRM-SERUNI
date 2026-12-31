import { keepPreviousData, useMutation, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, Bot, BotOff, Hand, TriangleAlert } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { api } from '@/api/client'
import type { ShopChatPage } from '@/api/types/ShopChatPage'
import type { ShopThread } from '@/api/types/ShopThread'
import { angka, isoDate, jam, tglPendek, today } from '@/lib/format'
import { chatRoute } from '@/router'
import { Button, Chip, cx, Empty, ErrorBox, Face, Skeleton } from '@/ui'
import { CHANNEL } from '@/ui/brands'
import { Search } from '@/ui/Search'
import { cardBody, Note, noteText } from './Card'
import { Buyer } from './Buyer'
import { ChatRowLink, ChatRows, ChatRowsLoading, type Line, spent, Talk, WHO, WriteBox } from './parts'

const NO_PERMISSION = 'Izin chat belum diberikan'

export function ShopList({ channel, every }: { channel: 'shopee' | 'tiktok'; every: number }) {
  const s = chatRoute.useSearch()
  const go = chatRoute.useNavigate()
  const [limit, setLimit] = useState(30)
  const q = useQuery({
    queryKey: ['shop-chats', channel, s.q, s.waiting, limit],
    queryFn: ({ signal }) => api.get<ShopChatPage>('/shop-chats', { channel, q: s.q, waiting: s.waiting, limit }, signal),
    refetchInterval: every,
    placeholderData: keepPreviousData,
  })
  const d = q.data
  const name = CHANNEL[channel]
  const locked = !!d?.problem?.startsWith(NO_PERMISSION)
  if (locked && !d?.rows.length)
    return (
      <div className="overflow-y-auto p-5 text-[13.5px]">
        <h2 className="text-[15px]">Chat {name} siap dipakai, tinggal izinnya</h2>
        <p className="mt-1.5 text-muted">{name} belum mengizinkan aplikasi toko membaca chat pembeli. Setelah diizinkan, chat masuk ke sini dengan sendirinya.</p>
        <ol className="mt-4 grid list-decimal gap-2.5 pl-5 marker:font-semibold marker:text-brand-ink">
          <li>Buka {name} Shop Partner Center, lalu pilih aplikasi yang dipakai ERP Seruni.</li>
          <li>Tambahkan izin Customer Service, lalu tunggu disetujui.</li>
          <li>Sambungkan ulang kedua toko {name} dari ERP.</li>
        </ol>
      </div>
    )
  return (
    <>
      <div className="grid gap-3 p-4 pb-3">
        <div className="flex">
          <Search full value={s.q} label="Cari username pembeli" onChange={(v) => go({ search: { ...s, q: v }, replace: true })} />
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
          {d.problem}
        </p>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {q.isError && !d ? (
          <ErrorBox error={q.error} retry={() => q.refetch()} />
        ) : !d ? (
          <ChatRowsLoading />
        ) : d.rows.length === 0 ? (
          d.connected === false ? (
            <Empty title={`Belum tersambung ke ${name}`}>Kunci toko {name} belum dipasang di server, jadi chat belum bisa diambil.</Empty>
          ) : s.q ? (
            <Empty title="Tidak ada yang cocok" />
          ) : s.waiting ? (
            <Empty title="Semua sudah dibalas">Chat yang belum dijawab, atau yang dioper AI ke tim, muncul di sini.</Empty>
          ) : (
            <Empty title="Belum ada chat">Pesan dari pembeli {name} muncul di sini.</Empty>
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
                who={WHO[r.last_by]}
                admin={r.last_by === 'admin'}
                text={r.snippet}
                waiting={r.waiting && !r.handoff}
                chip={r.handoff ? <Chip tone="bad">Butuh tim</Chip> : !r.waiting && r.paused_until && d.mode !== 'off' ? <BotOff size={15} className="shrink-0 text-muted" role="img" aria-label="AI dijeda" /> : null}
              />
            ))}
          </ChatRows>
        )}
      </div>
    </>
  )
}

export function ShopThreadView({ id, every }: { id: number; every: number }) {
  const s = chatRoute.useSearch()
  const [limit, setLimit] = useState(50)
  const q = useQuery({
    queryKey: ['shop-chat', id, limit],
    queryFn: ({ signal }) => api.get<ShopThread>(`/shop-chats/${id}`, { limit }, signal),
    refetchInterval: every,
    placeholderData: keepPreviousData,
  })
  const reply = useMutation({ mutationFn: (text: string) => api.post(`/shop-chats/${id}/reply`, { text }), onError: (e) => toast.error(e.message, { duration: 9000 }) })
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
  const name = CHANNEL[d.channel as 'shopee' | 'tiktok']
  const lines: Line[] = d.messages.flatMap((m, i) => {
    const prev = d.messages[i - 1]
    const note = noteText(m.text, m.card)
    // Kartu otomatis yang beruntun cukup disebut sekali.
    if (note && prev && isoDate(prev.at) === isoDate(m.at) && noteText(prev.text, prev.card) === note) return []
    return [{ m: { ...m, error: null, status: null, template: false, media: null }, body: m.card ? cardBody(m.card, m.seen) : undefined, note: note ? <Note>{note}</Note> : undefined }]
  })
  if (reply.isPending) lines.push({ m: { id: 0, by: 'admin', text: reply.variables, error: null, status: null, template: false, media: null, at: new Date(reply.submittedAt).toISOString() }, sending: true })
  return (
    <>
      <section aria-label={`Chat dengan ${d.chat.name}`} className="flex min-h-0 min-w-0 flex-col bg-(--strip)">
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
            <p className="truncate text-[13px] text-muted">{c ? spent(c) : `Pembeli ${name}, belum ada pesanan yang tercatat`}</p>
          </div>
          {d.mode !== 'off' && <AiState id={id} until={d.chat.paused_until} handoff={!!d.chat.handoff} draft={d.mode === 'draft'} />}
        </header>
        {d.chat.handoff && (
          <p className="flex items-start gap-2 border-b bg-(--warn-soft) px-4 py-2.5 text-[13px] text-warn sm:px-5">
            <TriangleAlert size={16} className="mt-0.5 shrink-0" />
            <span className="min-w-0">
              <b>AI mengoper chat ini ke tim.</b> {d.chat.handoff}
            </span>
          </p>
        )}
        <Talk name={d.chat.name} lines={lines} more={d.more} busy={q.isPlaceholderData} onMore={() => setLimit(limit + 100)} ai="AI Seruni" />
        <WriteBox id={`toko${id}`} max={1000} busy={reply.isPending} suggest={d.draft} send={(text, failed) => reply.mutate(text, { onError: failed })}>
          Dikirim ke chat {name} atas nama toko Seruni.{d.mode === 'auto' && !d.chat.paused_until && ' AI berhenti 1 jam di chat ini setelah Anda membalas.'}
        </WriteBox>
      </section>
      <Buyer name={d.chat.name} from={`Pembeli ${name}`} customer={c} />
    </>
  )
}

function AiState({ id, until, handoff, draft }: { id: number; until: string | null; handoff: boolean; draft: boolean }) {
  const on = !until && !handoff
  const m = useMutation({
    mutationFn: () => api.put(`/shop-chats/${id}/ai`, { on: !on }),
    onSuccess: () => toast.success(on ? 'AI berhenti di chat ini selama 24 jam. Silakan dibalas.' : 'AI menangani chat ini lagi.'),
    onError: (e) => toast.error(e.message),
  })
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 max-sm:w-full max-sm:justify-between">
      <span className={cx('flex items-center gap-1.5 text-[13px] font-semibold', on ? 'text-(--ok)' : 'text-muted')}>
        {on ? <Bot size={16} /> : <BotOff size={16} />}
        {on ? (draft ? 'AI menyiapkan draf' : 'Dijawab AI') : until ? `AI dijeda sampai ${isoDate(until) === today() ? '' : `${tglPendek(isoDate(until))}, `}${jam(until)}` : 'Menunggu tim'}
      </span>
      <Button small busy={m.isPending} onClick={() => m.mutate()}>
        {on ? (
          <>
            <Hand size={15} /> Ambil alih
          </>
        ) : (
          'Serahkan ke AI'
        )}
      </Button>
    </div>
  )
}
