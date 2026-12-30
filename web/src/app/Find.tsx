import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import { MessagesSquare, Package, Search, X } from 'lucide-react'
import { type ReactNode, useEffect, useId, useRef, useState } from 'react'
import { api } from '@/api/client'
import type { Found } from '@/api/types/Found'
import { angka, CHANNEL, contact, hariLalu, rp, tgl } from '@/lib/format'
import { Chip, cx } from '@/ui'

type Item = { key: string; go: () => void; view: ReactNode }

/** Kotak cari di header. Hasilnya muncul sambil mengetik; panah untuk memilih, Enter untuk membuka. */
export function Find() {
  const navigate = useNavigate()
  const loc = useRouterState({ select: (s) => s.location })
  const q = loc.pathname === '/customer' ? ((loc.search as { q?: string }).q ?? '') : ''
  const [text, setText] = useState(q)
  const [term, setTerm] = useState('')
  const [open, setOpen] = useState(false)
  const [at, setAt] = useState(-1)
  const box = useRef<HTMLFormElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const id = useId()
  useEffect(() => setText(q), [q])
  // Ditunda sebentar supaya tidak setiap huruf menjadi satu permintaan.
  useEffect(() => {
    const t = setTimeout(() => setTerm(text.trim()), 140)
    return () => clearTimeout(t)
  }, [text])
  useEffect(() => setOpen(false), [loc.href])
  useEffect(() => {
    const down = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false)
    // Ctrl+K dari halaman mana pun.
    const key = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        input.current?.focus()
        input.current?.select()
      }
    }
    document.addEventListener('pointerdown', down)
    document.addEventListener('keydown', key)
    return () => {
      document.removeEventListener('pointerdown', down)
      document.removeEventListener('keydown', key)
    }
  }, [])

  const ready = term.length >= 2
  const found = useQuery({ queryKey: ['search', term], queryFn: ({ signal }) => api.get<Found>('/search', { q: term }, signal), enabled: ready && open, placeholderData: keepPreviousData, staleTime: 30_000 })
  const d = ready ? found.data : undefined
  const show = open && text.trim().length >= 2
  // 0812 9018, +62 812 9018, dan 8129018 menunjuk angka yang sama di nomor HP.
  const digits = /^[\d\s+()-]+$/.test(term) ? term.replace(/\D/g, '').replace(/^(62|0)/, '') : ''

  const customers: Item[] = (d?.customers ?? []).map((c) => ({
    key: `c${c.id}`,
    go: () => navigate({ to: '/customer/$id', params: { id: c.id } }),
    view: (
      <>
        <span className="grid size-9 shrink-0 place-items-center rounded-full bg-soft text-[14px] font-bold text-brand-ink">{c.name.slice(0, 1).toUpperCase()}</span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-2">
            <span className="truncate font-semibold">
              <Mark text={c.name} find={term} />
            </span>
            {c.opted_out && <Chip tone="bad">Jangan dihubungi</Chip>}
          </span>
          <span className="block truncate text-[13px] text-muted">
            {c.phone ? <Mark text={c.phone} find={digits} /> : <Mark text={contact(c)} find={term} />}
            {[c.city, CHANNEL[c.channel] ?? c.channel].filter(Boolean).map((v) => `, ${v}`)}
          </span>
          {c.last_summary && <span className="block truncate text-[13px] text-muted">Terakhir beli {c.last_summary}</span>}
        </span>
        <span className="num shrink-0 text-right">
          <span className="block font-semibold">{rp(c.total_spent)}</span>
          <span className="block text-[12.5px] text-muted">{c.orders_count > 0 ? `${angka(c.orders_count)} pesanan` : 'Belum belanja'}</span>
          {c.days !== null && <span className="block text-[12.5px] text-muted">{hariLalu(c.days)}</span>}
        </span>
      </>
    ),
  }))
  const orders: Item[] = (d?.orders ?? []).map((o) => ({
    key: `o${o.id}`,
    go: () => navigate({ to: '/customer/$id', params: { id: o.customer_id } }),
    view: (
      <>
        <Icon as={Package} />
        <span className="min-w-0 flex-1">
          <span className="block truncate font-semibold">
            <Mark text={o.order_no} find={term} />
            {o.tracking && (
              <span className="font-normal text-muted">
                , resi <Mark text={o.tracking} find={term} />
              </span>
            )}
          </span>
          <span className="block truncate text-[13px] text-muted">{[o.customer, o.summary].filter(Boolean).join(', ')}</span>
        </span>
        <span className="num shrink-0 text-right">
          <span className="block font-semibold">{rp(o.total)}</span>
          <span className="block text-[12.5px] text-muted">{tgl(o.ordered_at)}</span>
        </span>
      </>
    ),
  }))
  const chats: Item[] = (d?.chats ?? []).map((c) => ({
    key: `h${c.id}`,
    go: () => navigate({ to: '/chat', search: { id: c.id } }),
    view: (
      <>
        <Icon as={MessagesSquare} />
        <span className="min-w-0 flex-1">
          <span className="block truncate font-semibold">
            <Mark text={c.name} find={term} />
          </span>
          <span className="block truncate text-[13px] text-muted">{c.snippet}</span>
        </span>
        <span className="num shrink-0 text-[12.5px] text-muted">{tgl(c.last_at)}</span>
      </>
    ),
  }))
  const groups = ([['Customer', customers], ['Pesanan', orders], ['Chat di luar data customer', chats]] as const).filter((g) => g[1].length > 0)
  const items = groups.flatMap((g) => g[1])
  // Hasilnya berganti: pilihan lama tidak lagi menunjuk orang yang sama.
  useEffect(() => setAt(-1), [term])

  const all = () => navigate({ to: '/customer', search: { q: text.trim() || undefined } })
  const close = () => {
    setOpen(false)
    input.current?.blur()
  }
  const pick = (i: Item) => {
    i.go()
    close()
  }
  return (
    <form
      ref={box}
      role="search"
      className="relative flex h-11 min-w-0 flex-1 rounded-lg border border-(--field) bg-card focus-within:border-brand"
      onSubmit={(e) => {
        e.preventDefault()
        const chosen = show ? items[at] : undefined
        if (chosen) pick(chosen)
        else {
          all()
          close()
        }
      }}
    >
      <Search size={18} className="my-auto ml-3.5 shrink-0 text-muted" />
      <input
        ref={input}
        type="text"
        role="combobox"
        aria-label="Cari customer, pesanan, atau chat"
        aria-expanded={show}
        aria-controls={`${id}-hasil`}
        aria-autocomplete="list"
        aria-activedescendant={show && items[at] ? `${id}-${items[at].key}` : undefined}
        placeholder="Cari nama, username, nomor HP, atau pesanan"
        autoComplete="off"
        spellCheck={false}
        enterKeyHint="search"
        className="min-w-0 flex-1 bg-transparent px-3 text-ellipsis outline-none placeholder:text-muted"
        value={text}
        onFocus={() => setOpen(true)}
        onChange={(e) => {
          setText(e.target.value)
          setOpen(true)
        }}
        onKeyDown={(e) => {
          if (e.key === 'Escape') close()
          else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && items.length > 0) {
            e.preventDefault()
            setOpen(true)
            const next = e.key === 'ArrowDown' ? (at + 1) % items.length : (at <= 0 ? items.length : at) - 1
            setAt(next)
            document.getElementById(`${id}-${items[next]!.key}`)?.scrollIntoView({ block: 'nearest' })
          }
        }}
      />
      {text && (
        <button
          type="button"
          aria-label="Hapus pencarian"
          className="grid w-9 shrink-0 place-items-center text-muted hover:text-ink"
          onClick={() => {
            setText('')
            input.current?.focus()
          }}
        >
          <X size={16} />
        </button>
      )}
      {!text && <kbd className="my-auto mr-2.5 shrink-0 rounded border px-1.5 py-0.5 font-sans text-[11.5px] text-muted max-lg:hidden">Ctrl K</kbd>}
      <button type="submit" className="-my-px -mr-px rounded-r-lg bg-brand px-5 font-semibold text-(--on-brand) hover:bg-(--brand-hover) max-sm:hidden sm:px-7">
        Cari
      </button>

      {show && (
        <div className="absolute inset-x-0 top-[calc(100%+8px)] z-40 max-h-[min(34rem,calc(100dvh-90px))] overflow-y-auto rounded-xl border bg-card shadow-xl max-sm:fixed max-sm:inset-x-3 max-sm:top-[68px]">
          <div id={`${id}-hasil`} role="listbox" aria-label="Hasil pencarian" aria-busy={found.isFetching}>
            {found.isError ? (
              <p className="p-5 text-[13.5px] text-bad">{found.error.message}</p>
            ) : !d ? (
              <div className="grid gap-3 p-4" role="status" aria-label="Mencari">
                <div className="skel h-10" />
                <div className="skel h-10 w-4/5" />
              </div>
            ) : items.length === 0 ? (
              <p className="p-5 text-[14px] text-muted">
                Tidak ada yang cocok dengan <strong className="text-ink">{term}</strong>. Coba sebagian nama atau beberapa angka nomor HP.
              </p>
            ) : (
              groups.map(([title, list]) => (
                <div key={title} role="group" aria-label={title} className="border-b py-1.5 last:border-b-0">
                  <p className="px-4 pt-1.5 pb-1 text-[12.5px] font-semibold text-muted">{title}</p>
                  {list.map((i) => {
                    const n = items.indexOf(i)
                    return (
                      <div
                        key={i.key}
                        id={`${id}-${i.key}`}
                        role="option"
                        aria-selected={n === at}
                        className={cx('flex cursor-pointer items-center gap-3 px-4 py-2.5', n === at && 'bg-soft')}
                        onPointerMove={() => n !== at && setAt(n)}
                        onClick={() => pick(i)}
                      >
                        {i.view}
                      </div>
                    )
                  })}
                </div>
              ))
            )}
          </div>
          {d && d.customers.length > 0 && (
            <button
              type="button"
              className="link sticky bottom-0 block w-full border-t bg-card px-4 py-3 text-left text-[13.5px]"
              onClick={() => {
                all()
                close()
              }}
            >
              {d.more ? 'Lihat semua customer yang cocok' : 'Buka di daftar customer'}
            </button>
          )}
        </div>
      )}
    </form>
  )
}

const Icon = ({ as: As }: { as: typeof Package }) => (
  <span className="grid size-9 shrink-0 place-items-center rounded-full bg-(--plain-soft) text-muted">
    <As size={17} />
  </span>
)

/** Bagian yang cocok dengan ketikan ditebalkan warnanya. */
function Mark({ text, find }: { text: string; find: string }) {
  const i = find ? text.toLowerCase().indexOf(find.toLowerCase()) : -1
  if (i < 0) return text
  return (
    <>
      {text.slice(0, i)}
      <mark className="rounded-xs bg-transparent text-brand-ink underline decoration-2 underline-offset-2">{text.slice(i, i + find.length)}</mark>
      {text.slice(i + find.length)}
    </>
  )
}
