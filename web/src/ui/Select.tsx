import { Check, ChevronDown } from 'lucide-react'
import { type ComponentProps, type CSSProperties, type KeyboardEvent, useEffect, useId, useRef, useState } from 'react'

export type Option = { value: string; label: string; /** Titik warna di depan pilihannya. */ color?: string }
type Props = Omit<ComponentProps<'button'>, 'value' | 'onChange' | 'type' | 'children'> & { value: string; options: Option[]; onChange: (value: string) => void }

const GAP = 6
const Dot = ({ color }: { color: string }) => <i className="size-2.5 shrink-0 rounded-full" style={{ background: color }} />

/** Pilihan satu dari beberapa. Daftarnya popover, jadi tampil di atas dialog dan tidak terpotong kartu. */
export function Select({ value, options, onChange, className, disabled, id, ...p }: Props) {
  const own = useId()
  const list = `${own}-list`
  const button = useRef<HTMLButtonElement>(null)
  const menu = useRef<HTMLUListElement>(null)
  const typed = useRef({ text: '', at: 0 })
  const [open, setOpen] = useState(false)
  const [active, setActive] = useState(0)
  const [place, setPlace] = useState<CSSProperties>({})
  const current = options.findIndex((o) => o.value === value)
  const chosen = options[current]

  /** Di bawah tombol, atau di atasnya bila ruang di bawah lebih sempit. */
  const measure = () => {
    const r = button.current!.getBoundingClientRect()
    const [below, above] = [innerHeight - r.bottom - GAP - 8, r.top - GAP - 8]
    const row = matchMedia('(pointer: coarse)').matches ? 44 : 38
    const need = options.length * row + 14
    const up = below < Math.min(320, need) && above > below
    const room = Math.min(560, up ? above : below)
    const width = Math.min(Math.max(r.width, 190), innerWidth - 16)
    // Daftar yang tidak muat dipotong di tengah satu pilihan, supaya kelihatan masih ada lanjutannya.
    const height = need <= room ? need : (Math.floor((room - 7) / row - 0.5) + 0.5) * row + 7
    // Rata kiri dengan tombolnya, atau rata kanan bila akan keluar layar.
    const left = r.left + width > innerWidth - 16 ? r.right - width : r.left
    setPlace({ left: Math.max(8, left), width, maxHeight: height, ...(up ? { bottom: innerHeight - r.top + GAP } : { top: r.bottom + GAP }) })
  }
  const show = (on: boolean) => {
    if (on !== menu.current?.matches(':popover-open')) menu.current?.togglePopover(on)
  }
  useEffect(() => {
    if (!open) return
    // Halaman yang digulir memindahkan tombolnya, jadi daftarnya ditutup. Menggulir daftarnya sendiri tidak.
    const away = (e: Event) => !menu.current?.contains(e.target as Node) && show(false)
    const resized = () => show(false)
    addEventListener('scroll', away, true)
    addEventListener('resize', resized)
    return () => {
      removeEventListener('scroll', away, true)
      removeEventListener('resize', resized)
    }
  }, [open])
  useEffect(() => {
    if (open) menu.current?.children[active]?.scrollIntoView({ block: 'nearest' })
  }, [open, active])

  const pick = (i: number) => {
    show(false)
    const o = options[i]
    if (o && o.value !== value) onChange(o.value)
  }
  const keys = (e: KeyboardEvent) => {
    const last = options.length - 1
    const move: Record<string, number> = { ArrowDown: Math.min(last, active + 1), ArrowUp: Math.max(0, active - 1), Home: 0, End: last }
    if (e.key in move) {
      e.preventDefault()
      if (open) setActive(move[e.key]!)
      else show(true)
    } else if ((e.key === 'Enter' || e.key === ' ') && open && !(e.key === ' ' && typed.current.text && Date.now() - typed.current.at < 700)) {
      e.preventDefault()
      pick(active)
    } else if (e.key === 'Tab') show(false)
    else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key !== ' ' || open)) {
      // Mengetik huruf melompat ke pilihan yang diawali teks itu.
      e.preventDefault()
      const t = typed.current
      const text = (Date.now() - t.at < 700 ? t.text : '') + e.key.toLowerCase()
      typed.current = { text, at: Date.now() }
      const found = options.findIndex((o) => o.label.toLowerCase().startsWith(text))
      if (found >= 0) setActive(found)
      show(true)
    }
  }
  return (
    <>
      <button
        ref={button}
        id={id ?? own}
        type="button"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={list}
        aria-activedescendant={open ? `${list}-${active}` : undefined}
        disabled={disabled}
        popoverTarget={list}
        onKeyDown={keys}
        className={`input select ${className ?? ''}`}
        {...p}
      >
        {chosen?.color && <Dot color={chosen.color} />}
        <span className="min-w-0 flex-1 truncate text-left">{chosen?.label ?? 'Pilih'}</span>
        <ChevronDown size={16} className="shrink-0 text-muted transition-transform in-aria-expanded:rotate-180" />
      </button>
      <ul
        ref={menu}
        id={list}
        role="listbox"
        aria-label={p['aria-label']}
        popover="auto"
        style={place}
        className="menu"
        onBeforeToggle={(e) => {
          if (e.newState !== 'open') return
          measure()
          setActive((a) => (Date.now() - typed.current.at < 100 ? a : Math.max(0, current)))
        }}
        onToggle={(e) => setOpen(e.newState === 'open')}
        // Fokus tetap di tombolnya, supaya papan ketik terus bekerja.
        onMouseDown={(e) => e.preventDefault()}
      >
        {options.map((o, i) => (
          <li key={o.value} id={`${list}-${i}`} role="option" aria-selected={i === current} data-active={i === active || undefined} onPointerMove={() => i !== active && setActive(i)} onClick={() => pick(i)}>
            {o.color && <Dot color={o.color} />}
            <span className="min-w-0 flex-1 [overflow-wrap:anywhere]">{o.label}</span>
            <Check size={16} className={i === current ? 'shrink-0' : 'invisible shrink-0'} />
          </li>
        ))}
      </ul>
    </>
  )
}
/** {kunci: label} menjadi pilihan. */
export const optionsOf = (labels: Record<string, string>, color?: (key: string) => string): Option[] => Object.entries(labels).map(([value, label]) => ({ value, label, color: color?.(value) }))
