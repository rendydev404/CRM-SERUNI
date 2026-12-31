import { Bot, Check, CheckCheck, CircleAlert, SendHorizontal, UserRound } from 'lucide-react'
import { type ReactNode, useState } from 'react'
import type { ChatMessage } from '@/api/types/ChatMessage'
import { isoDate, jam, tglPendek, today } from '@/lib/format'
import { Button, cx, Textarea } from '@/ui'

export const WHO: Record<string, string> = { ai: 'AI', admin: 'Admin', crm: 'Pesan otomatis', system: 'Balasan bawaan toko' }
export const LABEL: Record<string, string> = { ai: 'AI ChatGerCep', admin: 'Admin', crm: 'Pesan otomatis dari CRM', system: 'Balasan otomatis bawaan aplikasi' }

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

export const when = (at: string) => (isoDate(at) === today() ? jam(at) : tglPendek(isoDate(at)))

/** `ai`: sebutan untuk AI yang menjawab di sini. */
export function Bubble({ m, sending, ai, body }: { m: ChatMessage; sending?: boolean; ai?: string; /** Isi pesan khusus, menggantikan tulisannya. */ body?: ReactNode }) {
  const mine = m.by !== 'customer'
  const admin = m.by === 'admin'
  return (
    <div className={cx('max-w-[85%] sm:max-w-[72%]', mine ? 'justify-self-end' : 'justify-self-start')}>
      {admin ? (
        <p className="by-admin mb-1 ml-auto flex w-fit items-center gap-1 rounded-full px-2.5 py-0.5 text-[12px] font-bold">
          <UserRound size={13} strokeWidth={2.6} aria-hidden /> {LABEL.admin}
        </p>
      ) : (
        mine && <p className="mb-0.5 text-right text-[12px] font-semibold text-muted">{m.by === 'ai' && m.template ? 'Pesan otomatis' : m.by === 'ai' && ai ? ai : LABEL[m.by]}</p>
      )}
      <div className={cx('rounded-xl px-3.5 py-2', mine ? 'rounded-br-sm' : 'rounded-bl-sm', admin ? 'by-admin' : mine ? 'bg-soft' : 'bg-card', sending && 'opacity-60')}>
        {body ?? <p className="whitespace-pre-line [overflow-wrap:anywhere]">{linked(m.text)}</p>}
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
      className="border-t p-3 sm:px-5"
      onSubmit={(e) => {
        e.preventDefault()
        submit()
      }}
    >
      {suggest && !text && (
        <div className="mb-3 rounded-xl border border-dashed p-3">
          <p className="flex items-center gap-1.5 text-[12.5px] font-semibold text-brand-ink">
            <Bot size={15} /> Usulan AI
          </p>
          <p className="mt-1 max-h-32 overflow-y-auto whitespace-pre-line text-[13.5px]">{suggest}</p>
          <div className="mt-2.5 flex flex-wrap gap-2">
            <Button small tone="main" busy={busy} onClick={() => send(suggest, () => undefined)}>
              <SendHorizontal size={15} /> Kirim usulan
            </Button>
            <Button small onClick={() => write(suggest)}>
              Ubah dulu
            </Button>
          </div>
        </div>
      )}
      <div className="flex items-end gap-2">
        <Textarea
          aria-label="Tulis balasan"
          placeholder="Tulis balasan"
          rows={1}
          maxLength={max}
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
      <p className="mt-1.5 text-[12.5px] text-muted">{children}</p>
    </form>
  )
}
