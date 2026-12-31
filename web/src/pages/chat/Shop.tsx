import { keepPreviousData, useMutation, useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { ArrowLeft, Bot, BotOff, Hand, TriangleAlert } from 'lucide-react'
import { Fragment, useState } from 'react'
import { toast } from 'sonner'
import { api } from '@/api/client'
import type { ShopChatPage } from '@/api/types/ShopChatPage'
import type { ShopThread } from '@/api/types/ShopThread'
import { angka, isoDate, jam, rp, tgl, tglPendek, today } from '@/lib/format'
import { chatRoute } from '@/router'
import { Button, Chip, cx, Empty, ErrorBox, Skeleton } from '@/ui'
import { CHANNEL } from '@/ui/brands'
import { Search } from '@/ui/Search'
import { cardBody, Note, noteText } from './Card'
import { Bubble, when, WHO, WriteBox } from './parts'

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
          <Skeleton />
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
          <ul>
            {d.rows.map((r) => (
              <li key={r.id} className="border-t">
                <Link to="/chat" search={{ ...s, id: r.id }} className={cx('block px-4 py-3', r.id === s.id ? 'bg-soft' : 'hover:bg-(--softer)')} aria-current={r.id === s.id ? 'true' : undefined}>
                  <span className="flex items-baseline justify-between gap-3">
                    <span className="truncate font-semibold">{r.name}</span>
                    <time className="num shrink-0 text-[12.5px] text-muted">{when(r.last_at)}</time>
                  </span>
                  <span className="mt-0.5 flex items-center gap-1.5">
                    <span className="min-w-0 flex-1 truncate text-[13px] text-muted">
                      {WHO[r.last_by] && <span className={cx(r.last_by === 'admin' && 'font-semibold text-brand-ink')}>{WHO[r.last_by]}: </span>}
                      {r.snippet}
                    </span>
                    {r.handoff ? <Chip tone="bad">Butuh tim</Chip> : r.waiting ? <Chip tone="warn">Perlu dibalas</Chip> : r.paused_until && d.mode !== 'off' && <Chip>AI dijeda</Chip>}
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
  const bubble = (m: (typeof d.messages)[number]) => ({ ...m, error: null, status: null, template: false })
  return (
    <section aria-label={`Chat dengan ${d.chat.name}`} className="flex min-h-0 min-w-0 flex-col">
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
          <p className="truncate text-[13px] text-muted">{c ? [`${angka(c.orders_count)} pesanan, ${rp(c.total_spent)}`, c.last_summary && `terakhir ${c.last_summary}`].filter(Boolean).join(', ') : `Pembeli ${name}, belum ada pesanan yang tercatat`}</p>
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
            const note = noteText(m.text, m.card)
            // Kartu otomatis yang beruntun cukup disebut sekali.
            if (note && prev && isoDate(prev.at) === day && noteText(prev.text, prev.card) === note) return null
            return (
              <Fragment key={m.id}>
                {(!prev || isoDate(prev.at) !== day) && <p className="my-2 justify-self-center rounded-full bg-card px-3 py-1 text-[12.5px] font-medium text-muted">{day === today() ? 'Hari ini' : tgl(day)}</p>}
                {note ? <Note>{note}</Note> : <Bubble m={bubble(m)} ai="AI Seruni" body={m.card ? cardBody(m.card, m.seen) : undefined} />}
              </Fragment>
            )
          })}
          {reply.isPending && <Bubble m={bubble({ id: 0, by: 'admin', text: reply.variables, at: new Date(reply.submittedAt).toISOString(), card: null, seen: null })} sending />}
        </div>
      </div>
      <WriteBox id={`toko${id}`} max={1000} busy={reply.isPending} suggest={d.draft} send={(text, failed) => reply.mutate(text, { onError: failed })}>
        Dikirim ke chat {name} atas nama toko Seruni.{d.mode === 'auto' && !d.chat.paused_until && ' AI berhenti 1 jam di chat ini setelah Anda membalas.'}
      </WriteBox>
    </section>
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
