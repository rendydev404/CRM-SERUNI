import { Link } from '@tanstack/react-router'
import { AlertCircle, ChevronLeft, ChevronRight, MessageCircle, MessagesSquare, ShoppingBag, X } from 'lucide-react'
import { type ComponentProps, type CSSProperties, type ReactNode, useEffect, useId, useRef, useState } from 'react'
import { optionsOf, Select } from './Select'
import { shopeeLink, type Tone, tgl, today, WA, waLink } from '@/lib/format'

export { optionsOf, Select }
export const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(' ')

type BtnProps = ComponentProps<'button'> & { tone?: 'main' | 'bad'; small?: boolean; busy?: boolean }
export function Button({ tone, small, busy, className, children, type = 'button', disabled, ...p }: BtnProps) {
  return (
    <button type={type} disabled={disabled || busy} aria-busy={busy || undefined} className={cx('btn', tone === 'main' && 'btn-main', tone === 'bad' && 'btn-bad', small && 'btn-sm', className)} {...p}>
      {children}
    </button>
  )
}

export function Card({ title, note, action, className, children }: { title?: ReactNode; note?: ReactNode; action?: ReactNode; className?: string; children?: ReactNode }) {
  return (
    <section className={cx('card', className)}>
      {title && (
        <header className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-0.5 px-4 pt-4 pb-3 sm:px-5">
          <h2 className="text-[15px]">{title}</h2>
          {action}
          {note && <p className="w-full text-[13px] text-muted">{note}</p>}
        </header>
      )}
      {children}
    </section>
  )
}

const HUES = [348, 12, 40, 72, 120, 325]
/** Huruf awal seseorang. Warnanya tetap untuk nama yang sama, jadi orangnya mudah dikenali di daftar. */
export function Face({ name, className }: { name: string; className: string }) {
  const letter = name.match(/[\p{L}\p{N}]/u)?.[0] ?? '?'
  const hue = HUES[[...name].reduce((n, c) => (n * 31 + c.codePointAt(0)!) >>> 0, 7) % HUES.length]
  return (
    <span aria-hidden className={cx('face', className)} style={{ '--h': hue } as CSSProperties}>
      {letter.toUpperCase()}
    </span>
  )
}

export const Chip = ({ tone = 'plain', children }: { tone?: Tone; children: ReactNode }) => <span className={cx('chip', tone !== 'plain' && `chip-${tone}`)}>{children}</span>
export const WaChip = ({ status }: { status: string | null }) => (status ? <Chip tone={WA[status]?.tone}>{WA[status]?.label ?? status}</Chip> : <span className="text-[13px] text-muted">Belum dijadwalkan</span>)

/** Label + isian + pesan salah. `children` menerima props yang harus dipasang ke isiannya. */
export function Field({ label, hint, error, className, children }: { label: ReactNode; hint?: ReactNode; error?: string; className?: string; children: (p: { id: string; 'aria-invalid': boolean; 'aria-describedby'?: string }) => ReactNode }) {
  const id = useId()
  return (
    <div className={className}>
      <label htmlFor={id} className="mb-1 block text-[13px] font-semibold">
        {label}
      </label>
      {children({ id, 'aria-invalid': !!error, 'aria-describedby': error || hint ? `${id}-k` : undefined })}
      {(error || hint) && (
        <p id={`${id}-k`} className={cx('mt-1 text-[12.5px]', error ? 'font-medium text-bad' : 'text-muted')}>
          {error ?? hint}
        </p>
      )}
    </div>
  )
}

export const Input = ({ className, ...p }: ComponentProps<'input'>) => <input className={cx('input', className)} {...p} />
export const Textarea = ({ className, ...p }: ComponentProps<'textarea'>) => <textarea className={cx('input', className)} {...p} />

/** Sakelar nyala/mati. */
export const Switch = ({ on, label, busy, onChange }: { on: boolean; label: string; busy?: boolean; onChange: (on: boolean) => void }) => (
  <button type="button" role="switch" aria-checked={on} aria-label={label} disabled={busy} onClick={() => onChange(!on)} className={cx('relative h-6 w-11 shrink-0 rounded-full transition-colors disabled:opacity-60', on ? 'bg-brand' : 'bg-(--muted)/40')}>
    <span className={cx('absolute top-0.5 left-0.5 size-5 rounded-full bg-white shadow transition-transform', on && 'translate-x-5')} />
  </button>
)

export function Empty({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="border-t px-5 py-8 text-[13.5px] text-muted">
      <p className="text-[15px] font-semibold text-ink">{title}</p>
      {children}
    </div>
  )
}

export function ErrorBox({ error, retry }: { error: unknown; retry?: () => void }) {
  return (
    <div role="alert" className="card flex flex-wrap items-center gap-3 p-4 text-[13.5px]">
      <AlertCircle size={18} className="text-bad" />
      <span className="min-w-0 flex-1">{error instanceof Error ? error.message : 'Data tidak bisa dimuat.'}</span>
      {retry && (
        <Button small onClick={retry}>
          Coba lagi
        </Button>
      )}
    </div>
  )
}

export function Skeleton({ rows = 6, className }: { rows?: number; className?: string }) {
  return (
    <div className={cx('grid gap-3 p-5', className)} role="status" aria-label="Memuat">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="skel h-9" style={{ width: `${100 - ((i * 13) % 30)}%` }} />
      ))}
    </div>
  )
}

export function Pager({ page, perPage, total, onPage }: { page: number; perPage: number; total: number; onPage: (p: number) => void }) {
  const last = Math.max(1, Math.ceil(total / perPage))
  if (total === 0) return null
  return (
    <nav aria-label="Halaman" className="flex items-center justify-between gap-3 border-t px-4 py-3 text-[13px] text-muted sm:px-5">
      <span className="num">
        {(page - 1) * perPage + 1} sampai {Math.min(total, page * perPage)} dari {total.toLocaleString('id-ID')}
      </span>
      {last > 1 && (
        <span className="flex items-center gap-2">
          <Button small disabled={page <= 1} onClick={() => onPage(page - 1)} aria-label="Halaman sebelumnya">
            <ChevronLeft size={16} />
          </Button>
          <Button small disabled={page >= last} onClick={() => onPage(page + 1)} aria-label="Halaman berikutnya">
            <ChevronRight size={16} />
          </Button>
        </span>
      )}
    </nav>
  )
}

/** Dialog bawaan browser: fokus terkurung, Esc menutup. */
export function Dialog({ title, onClose, wide, children }: { title: string; onClose: () => void; wide?: boolean; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null)
  const id = useId()
  useEffect(() => {
    const d = ref.current
    if (d && !d.open) d.showModal()
  }, [])
  return (
    <dialog ref={ref} aria-labelledby={id} onCancel={(e) => (e.preventDefault(), onClose())} onMouseDown={(e) => e.target === ref.current && onClose()} className={cx('m-auto w-[calc(100vw-2rem)] rounded-xl bg-card p-0 text-ink shadow-2xl', wide ? 'max-w-2xl' : 'max-w-md')}>
      <div className="p-5">
        <div className="mb-3 flex items-start justify-between gap-4">
          <h2 id={id} className="text-[17px]">
            {title}
          </h2>
          <button type="button" onClick={onClose} aria-label="Tutup" className="-m-2 grid size-10 place-items-center rounded-lg text-muted hover:bg-soft">
            <X size={18} />
          </button>
        </div>
        {children}
      </div>
    </dialog>
  )
}

export function Confirm({ title, children, ok, bad, busy, onOk, onClose }: { title: string; children?: ReactNode; ok: string; bad?: boolean; busy?: boolean; onOk: () => void; onClose: () => void }) {
  return (
    <Dialog title={title} onClose={onClose}>
      <div className="text-[14px] text-muted">{children}</div>
      <div className="mt-5 flex flex-wrap justify-end gap-2">
        <Button onClick={onClose}>Kembali</Button>
        <Button tone={bad ? 'bad' : 'main'} busy={busy} onClick={onOk}>
          {ok}
        </Button>
      </div>
    </Dialog>
  )
}

export function WaButton({ phone, name, text, label = 'Chat' }: { phone: string; name: string; text?: string; label?: string }) {
  const href = waLink(phone, text)
  return href ? (
    <a href={href} target="_blank" rel="noopener noreferrer" className="btn btn-sm" aria-label={`${label} ${name} di WhatsApp`}>
      <MessageCircle size={15} /> {label}
    </a>
  ) : null
}

/** Cara menghubungi customer: WhatsApp, chat TikTok-nya, atau profil Shopee bila nomornya disensor toko. */
export const ContactButton = ({ c, text, label, full }: { c: { phone: string; username: string | null; shop_chat_id: number | null; name: string }; text?: string; label?: string; full?: boolean }) =>
  !c.phone && c.shop_chat_id ? (
    <Link to="/chat" search={{ ch: 'tiktok', id: c.shop_chat_id }} className="btn btn-sm" aria-label={`Buka chat TikTok ${c.name}`}>
      <MessagesSquare size={15} /> {full ? 'Buka chat TikTok' : 'TikTok'}
    </Link>
  ) : c.phone || !c.username ? (
    <WaButton phone={c.phone} name={c.name} text={text} label={full ? 'Chat di WhatsApp' : label} />
  ) : (
    <a href={shopeeLink(c.username)} target="_blank" rel="noopener noreferrer" className="btn btn-sm" aria-label={`Buka ${c.name} di Shopee`}>
      <ShoppingBag size={15} /> {full ? 'Buka di Shopee' : 'Shopee'}
    </a>
  )

export type PeriodSearch = { period?: string; from?: string; to?: string }
const PERIODS: Record<string, string> = { today: 'Hari ini', '7d': '7 hari terakhir', '30d': '30 hari terakhir', month: 'Bulan ini', last_month: 'Bulan lalu', year: 'Tahun ini', all: 'Semua data', custom: 'Pilih tanggal' }
export const periodText = (p: PeriodSearch) => (p.period === 'custom' && p.from && p.to ? `${tgl(p.from)} sampai ${tgl(p.to)}` : (PERIODS[p.period ?? 'month'] ?? ''))
/** Bagian ?period= di URL yang sah, untuk validateSearch. */
export const periodSearch = (s: Record<string, unknown>): PeriodSearch => {
  const date = (v: unknown) => (typeof v === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(v) ? v : undefined)
  const period = typeof s.period === 'string' && s.period in PERIODS && s.period !== 'month' ? s.period : undefined
  const [from, to] = [date(s.from), date(s.to)]
  return period === 'custom' ? (from && to ? { period, from, to } : {}) : { period }
}

export function PeriodPicker({ value, onChange }: { value: PeriodSearch; onChange: (p: PeriodSearch) => void }) {
  const [custom, setCustom] = useState(false)
  const [from, setFrom] = useState(value.from ?? today())
  const [to, setTo] = useState(value.to ?? today())
  return (
    <>
      <Select
        aria-label="Periode"
        className="w-auto"
        value={value.period ?? 'month'}
        options={optionsOf({ ...PERIODS, custom: value.period === 'custom' ? periodText(value) : PERIODS.custom! })}
        onChange={(v) => (v === 'custom' ? setCustom(true) : onChange({ period: v === 'month' ? undefined : v }))}
      />
      {value.period === 'custom' && (
        <Button small onClick={() => setCustom(true)}>
          Ubah tanggal
        </Button>
      )}
      {custom && (
        <Dialog title="Pilih tanggal" onClose={() => setCustom(false)}>
          <form
            onSubmit={(e) => {
              e.preventDefault()
              setCustom(false)
              onChange({ period: 'custom', from: from < to ? from : to, to: from < to ? to : from })
            }}
          >
            <div className="grid grid-cols-2 gap-3">
              <Field label="Dari">{(p) => <Input type="date" required value={from} max={today()} onChange={(e) => setFrom(e.target.value)} {...p} />}</Field>
              <Field label="Sampai">{(p) => <Input type="date" required value={to} max={today()} onChange={(e) => setTo(e.target.value)} {...p} />}</Field>
            </div>
            <div className="mt-5 flex justify-end">
              <Button type="submit" tone="main">
                Tampilkan
              </Button>
            </div>
          </form>
        </Dialog>
      )}
    </>
  )
}
