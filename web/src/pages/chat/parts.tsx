import { Link, type LinkProps } from '@tanstack/react-router'
import { ArrowUp, Bot, Check, CheckCheck, CircleAlert, UserRound } from 'lucide-react'
import { Fragment, type ReactNode, useRef, useState } from 'react'
import type { ChatCustomer } from '@/api/types/ChatCustomer'
import type { ChatMessage } from '@/api/types/ChatMessage'
import { angka, isoDate, jam, rp, tgl, tglPendek, today } from '@/lib/format'
import { Button, cx, Face } from '@/ui'
import { mediaBody } from './Media'
import { shots, View, Viewer } from './Viewer'

export const WHO: Record<string, string> = { ai: 'AI', admin: 'Admin', crm: 'Pesan otomatis', system: 'Balasan bawaan toko' }
export const LABEL: Record<string, string> = { ai: 'AI ChatGerCep', admin: 'Admin', crm: 'Pesan otomatis dari CRM', system: 'Balasan bawaan aplikasi' }

/** Tanda seperti di WhatsApp: satu centang terkirim, dua centang sampai, dua centang biru dibaca. */
const TICK: Record<string, [typeof Check, string, string]> = {
  sent: [Check, 'Terkirim', ''],
  delivered: [CheckCheck, 'Sampai', ''],
  read: [CheckCheck, 'Dibaca', 'text-brand-ink'],
  failed: [CircleAlert, 'Gagal', 'text-bad'],
}
export function Tick({ status, bare }: { status: string | null; bare?: boolean }) {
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

/** Ringkasan pembeli di bawah namanya. */
export const spent = (c: ChatCustomer) => (c.orders_count === 0 ? 'Pernah memesan, belum ada yang jadi' : [`${angka(c.orders_count)} pesanan, ${rp(c.total_spent)}`, c.last_summary && `terakhir ${c.last_summary}`].filter(Boolean).join(', '))

export const when = (at: string) => (isoDate(at) === today() ? jam(at) : tglPendek(isoDate(at)))

/** Satu percakapan di daftar. `chip`: keadaan yang perlu disebut. `waiting`: belum dijawab siapa pun. */
export function ChatRowLink({ search, on, name, at, who, admin, text, waiting, chip, tick }: { search: LinkProps['search']; on: boolean; name: string; at: string; who?: string; admin: boolean; text: string; waiting: boolean; chip?: ReactNode; tick?: ReactNode }) {
  return (
    <li>
      <Link to="/chat" search={search as never} className="row-chat" aria-current={on ? 'true' : undefined}>
        <Face name={name} className="size-11 text-[16px]" />
        <span className="min-w-0 flex-1">
          <span className="flex items-baseline justify-between gap-3">
            <span className={cx('truncate text-[14px]', waiting ? 'font-bold' : 'font-semibold')}>{name}</span>
            <time className={cx('num shrink-0 text-[12px]', waiting ? 'font-semibold text-brand-ink' : 'text-muted')}>{when(at)}</time>
          </span>
          <span className="mt-0.5 flex min-h-5.5 items-center gap-1.5">
            {tick}
            <span className={cx('min-w-0 flex-1 truncate text-[13px]', waiting ? 'text-ink' : 'text-muted')}>
              {who && <span className={cx(admin && 'font-semibold text-brand-ink')}>{who}: </span>}
              {text}
            </span>
            {chip}
            {waiting && (
              <span className="grid size-5 shrink-0 place-items-center" title="Perlu dibalas">
                <i className="size-2.5 rounded-full bg-brand" />
                <span className="sr-only">Perlu dibalas</span>
              </span>
            )}
          </span>
        </span>
      </Link>
    </li>
  )
}
export const ChatRows = ({ more, busy, onMore, children }: { more: boolean; busy: boolean; onMore: () => void; children: ReactNode }) => (
  <ul className="grid grid-cols-[minmax(0,1fr)] gap-0.5 px-2 pb-3">
    {children}
    {more && (
      <li className="p-3 text-center">
        <Button small busy={busy} onClick={onMore}>
          Tampilkan lebih banyak
        </Button>
      </li>
    )}
  </ul>
)
export const ChatRowsLoading = () => (
  <div role="status" aria-label="Memuat" className="grid gap-1 px-2">
    {Array.from({ length: 9 }, (_, i) => (
      <div key={i} className="flex items-center gap-3 px-3 py-2.5">
        <span className="skel size-11 shrink-0 rounded-[34%]!" />
        <span className="grid flex-1 gap-2">
          <span className="skel h-3" style={{ width: `${62 - ((i * 17) % 30)}%` }} />
          <span className="skel h-3" style={{ width: `${94 - ((i * 13) % 26)}%` }} />
        </span>
      </div>
    ))}
  </div>
)

/** Pesan beruntun dari pengirim yang sama dalam 10 menit menjadi satu kelompok: namanya sekali di atas, jamnya sekali di bawah. */
const joined = (a: ChatMessage | undefined, b: ChatMessage | undefined) => !!a && !!b && a.by === b.by && a.template === b.template && isoDate(a.at) === isoDate(b.at) && Math.abs(Date.parse(b.at) - Date.parse(a.at)) < 600_000

export type Line = { m: ChatMessage; body?: ReactNode; /** Pemberitahuan di tengah, bukan pesan siapa pun. */ note?: ReactNode; sending?: boolean }
export function Talk({ name, lines, more, busy, onMore, ai }: { name: string; lines: Line[]; more: boolean; busy: boolean; onMore: () => void; ai?: string }) {
  const box = useRef<HTMLDivElement>(null)
  const [photo, setPhoto] = useState<{ list: ReturnType<typeof shots>; start: number } | null>(null)
  const view = (el: HTMLElement) => {
    const list = box.current ? shots(box.current) : []
    setPhoto({ list, start: list.findIndex((s) => s.el === el) })
  }
  return (
    <View value={view}>
      {/* column-reverse: selalu mulai dari pesan terbaru, dan posisi baca tidak melompat saat pesan lama dimuat. */}
      <div ref={box} className="flex min-h-0 flex-1 flex-col-reverse overflow-y-auto px-4 pt-4 pb-2 sm:px-6" tabIndex={0} role="log" aria-label="Isi percakapan">
        <div className="mx-auto grid w-full max-w-[54rem]">
          {more && (
            <Button small className="mb-3 justify-self-center" busy={busy} onClick={onMore}>
              Pesan sebelumnya
            </Button>
          )}
          {lines.map((l, i) => {
            const [prev, next] = [lines[i - 1], lines[i + 1]]
            const day = isoDate(l.m.at)
            return (
              <Fragment key={`${l.m.by}${l.m.id}`}>
                {(!prev || isoDate(prev.m.at) !== day) && (
                  <p className="my-4 flex items-center gap-3 text-[12px] font-semibold text-muted before:h-px before:flex-1 before:bg-(--line) after:h-px after:flex-1 after:bg-(--line)">{day === today() ? 'Hari ini' : tgl(day)}</p>
                )}
                {l.note ?? <Bubble {...l} name={name} ai={ai} first={!!prev?.note || !joined(prev?.m, l.m)} last={!!next?.note || !joined(l.m, next?.m)} />}
              </Fragment>
            )
          })}
        </div>
      </div>
      {photo && <Viewer {...photo} onClose={() => setPhoto(null)} />}
    </View>
  )
}

/** `ai`: sebutan untuk AI yang menjawab di sini. `first` dan `last`: letaknya di kelompok pesan beruntun. */
function Bubble({ m, name, sending, ai, body, first, last }: Line & { name: string; ai?: string; first: boolean; last: boolean }) {
  const mine = m.by !== 'customer'
  const admin = m.by === 'admin'
  const Icon = admin ? UserRound : m.by === 'ai' && !m.template ? Bot : null
  return (
    <div data-who={mine ? LABEL[m.by] : name} data-at={m.at} className={cx('max-w-[86%] sm:max-w-[74%]', mine ? 'justify-self-end' : 'justify-self-start', first ? 'mt-3' : 'mt-0.5')} title={last ? undefined : jam(m.at)}>
      {mine && first && (
        <p className={cx('mb-1 flex items-center justify-end gap-1 text-[12px] font-semibold', admin ? 'text-brand-ink' : 'text-muted')}>
          {Icon && <Icon size={13} strokeWidth={2.4} aria-hidden />}
          {m.by === 'ai' && m.template ? 'Pesan otomatis' : m.by === 'ai' && ai ? ai : LABEL[m.by]}
        </p>
      )}
      <div data-last={last || undefined} className={cx('bubble', mine ? 'bubble-mine' : 'bubble-buyer', admin ? 'by-admin' : mine && (m.by === 'system' ? 'bubble-system' : 'bubble-ai'), sending && 'opacity-60')}>
        {body ?? (m.media ? mediaBody(m.media, m.text, words) : words(m.text))}
      </div>
      {(last || m.status === 'failed') && (
        <p className={cx('num mt-1 flex items-center gap-2 px-1 text-[11.5px] text-muted', mine && 'justify-end')}>
          {sending ? 'Mengirim…' : jam(m.at)}
          <Tick status={m.status} />
        </p>
      )}
      {m.error && <p className="mt-0.5 text-right text-[12.5px] font-medium text-bad">Tidak terkirim. {m.error}</p>}
    </div>
  )
}
/** Yang dikutip saat pembeli membalas pesan tertentu, dicatat ChatGerCep di baris pertama: ↩ "…". */
const words = (text: string): ReactNode => {
  // Labelnya saja, tanpa berkas: SendWia tidak memberikannya.
  if (text === '[Order]') return mediaBody({ kind: 'order', url: '', name: '' }, '', words)
  if (/^\[(Foto|Video|Audio|Dokumen|Stiker|Lokasi|Kontak|Lampiran media)\]$/.test(text)) return <p className="text-[13.5px] text-muted italic">{plainLabel(text)}, berkasnya tidak tersedia</p>
  const quote = /^↩ "([\s\S]*?)"(?:\n|$)/.exec(text)
  const rest = quote ? text.slice(quote[0].length) : text
  return (
    <>
      {quote && <p className="mb-1.5 line-clamp-3 border-l-2 border-brand pl-2.5 text-[13px] whitespace-pre-line text-muted [overflow-wrap:anywhere]">{plainLabel(quote[1]!)}</p>}
      {rest && <p className="whitespace-pre-line [overflow-wrap:anywhere]">{linked(plainLabel(rest))}</p>}
    </>
  )
}
/** Label media dari ChatGerCep tanpa kurungnya, untuk daftar chat dan media yang berkasnya tidak ada. */
export const plainLabel = (text: string) => text.replace(/^\[Order\]$/, 'Pesanan dari katalog WhatsApp').replace(/\[(Foto|Video|Audio|Dokumen|Stiker|Lokasi|Kontak|Lampiran media)\]/g, '$1').replace(/^\[Edit\]$/, 'Mengedit pesannya').replace(/^\[Reaction\]$/, 'Memberi reaksi').trim()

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

/** Tulisan yang belum dikirim tetap ada saat berpindah chat. */
const drafts = new Map<string, string>()

type Write = { id: string; max: number; busy: boolean; /** Balasan yang disiapkan AI, menunggu persetujuan. */ suggest?: string | null; send: (text: string, failed: () => void) => void; children: ReactNode }
export function WriteBox({ id, max, busy, suggest, send, children }: Write) {
  const [text, setText] = useState(drafts.get(id) ?? '')
  const write = (v: string) => (drafts.set(id, v), setText(v))
  const submit = () => {
    const t = text.trim()
    if (!t || busy) return
    write('')
    // Gagal: tulisannya dikembalikan, kecuali sudah mulai menulis yang baru.
    send(t, () => !drafts.get(id) && write(t))
  }
  return (
    <form
      className="px-3 pt-1 pb-3 sm:px-6 sm:pb-4"
      onSubmit={(e) => {
        e.preventDefault()
        submit()
      }}
    >
      <div className="mx-auto max-w-[54rem]">
        <div className="write">
          {suggest && !text && (
            <div className="border-b px-4.5 py-3">
              <p className="flex items-center gap-1.5 text-[12.5px] font-semibold text-brand-ink">
                <Bot size={15} /> Usulan AI
              </p>
              <p className="mt-1 max-h-32 overflow-y-auto whitespace-pre-line">{suggest}</p>
              <div className="mt-2.5 flex flex-wrap gap-2">
                <Button small tone="main" busy={busy} onClick={() => send(suggest, () => undefined)}>
                  Kirim usulan
                </Button>
                <Button small onClick={() => write(suggest)}>
                  Ubah dulu
                </Button>
              </div>
            </div>
          )}
          <div className="flex items-end">
            <textarea
              aria-label="Tulis balasan"
              placeholder="Tulis balasan"
              rows={1}
              maxLength={max}
              className="field-sizing-content max-h-40 min-h-12 min-w-0 flex-1 resize-none"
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
            <button type="submit" className="send" aria-label="Kirim" title="Kirim" disabled={!text.trim() || busy} aria-busy={busy || undefined}>
              <ArrowUp size={19} strokeWidth={2.5} />
            </button>
          </div>
        </div>
        <p className="mt-2 px-1 text-[12px] leading-snug text-muted">{children}</p>
      </div>
    </form>
  )
}
