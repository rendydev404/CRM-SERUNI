import { Link, useRouterState } from '@tanstack/react-router'
import { ChevronRight, CircleQuestionMark, Ellipsis, LogOut, Moon, Sun } from 'lucide-react'
import { type ReactNode, useEffect, useRef, useState } from 'react'
import { useMe } from '@/api/me'
import { angka } from '@/lib/format'
import { cx } from '@/ui'
import { type Badges, MENU } from './menu'

const page = (to: string) => MENU.find((m) => m.to === to)!
const LEFT = [page('/'), page('/customer')]
const CHAT = page('/chat')
const AUTO = page('/whatsapp')
const MORE = [page('/impor'), page('/template'), page('/pengguna')]

type Props = { badge: Badges; status: ReactNode; dark: boolean; toggleTheme: () => void; help: () => void; logout: () => void }

/** Menu bawah di HP dan tablet. Yang jarang dipakai ada di "Lainnya". */
export function Dock(p: Props) {
  const path = useRouterState({ select: (s) => s.location.pathname })
  const [more, setMore] = useState(false)
  const inMore = path === '/profil' || MORE.some((m) => path.startsWith(m.to))
  return (
    <>
      <nav aria-label="Menu utama" className="fixed inset-x-0 bottom-0 z-30 rounded-t-[22px] bg-card pb-[env(safe-area-inset-bottom)] shadow-[0_-6px_28px_rgb(90_30_55/0.13)] lg:hidden dark:shadow-[0_-1px_0_var(--line)] print:hidden">
        {/* Yang disorot tur panduan, termasuk tombol Chat yang menonjol ke atas. */}
        <span aria-hidden data-tour="dock" className="pointer-events-none absolute inset-x-0 -top-6 bottom-0" />
        <div className="mx-auto grid h-[68px] max-w-xl grid-cols-5 items-stretch px-1.5">
          {LEFT.map((m) => (
            <Tab key={m.to} item={m} badge={p.badge[m.to]} />
          ))}
          {/* Chat paling sering dibuka, jadi tombolnya menonjol di tengah. */}
          <Link to={CHAT.to} activeOptions={{ includeSearch: false }} className="group flex flex-col items-center justify-end gap-1 pb-[0.65rem] text-[11.5px] font-semibold text-muted">
            <span className="relative -mt-6 grid size-14 place-items-center rounded-full bg-linear-to-br from-(--bar-from) to-(--bar-to) text-white shadow-[0_6px_16px_rgb(123_48_81/0.38)] ring-4 ring-(--card) transition-transform duration-150 group-active:scale-92">
              <CHAT.icon size={24} strokeWidth={2} />
              <Count badge={p.badge[CHAT.to]} className="-top-0.5 -right-1" />
            </span>
            <span className="group-[.active]:font-bold group-[.active]:text-brand-ink">{CHAT.short}</span>
          </Link>
          <Tab item={AUTO} badge={p.badge[AUTO.to]} />
          <button type="button" data-tour="more" aria-haspopup="dialog" aria-expanded={more} onClick={() => setMore(true)} className={cx('dock-tab group', inMore && 'active')}>
            <Pill>
              <Ellipsis size={22} strokeWidth={2} />
            </Pill>
            Lainnya
          </button>
        </div>
      </nav>
      {more && <More {...p} onClose={() => setMore(false)} />}
    </>
  )
}

const Pill = ({ children }: { children: ReactNode }) => <span className="relative grid h-8 w-14 place-items-center rounded-full transition-[background-color,scale] duration-150 group-active:scale-92 group-[.active]:bg-soft">{children}</span>

const Tab = ({ item, badge }: { item: (typeof MENU)[number]; badge: Badges[string] }) => (
  <Link to={item.to} activeOptions={{ exact: item.to === '/', includeSearch: false }} className="dock-tab group">
    <Pill>
      <item.icon size={21} strokeWidth={2} />
      <Count badge={badge} className="-top-1 right-1.5" />
    </Pill>
    {item.short}
  </Link>
)

function Count({ badge, className }: { badge: Badges[string]; className: string }) {
  if (!badge?.[0]) return null
  return (
    <span className={cx('num absolute min-w-5 rounded-full bg-(--bad) px-1 text-center text-[11px] leading-5 font-bold text-(--card) ring-2 ring-(--card)', className)}>
      {badge[0] > 99 ? '99+' : angka(badge[0])}
      <span className="sr-only"> {badge[1]}</span>
    </span>
  )
}

/** Lembar dari bawah berisi halaman lain, akun, dan tampilan. */
function More({ status, dark, toggleTheme, help, logout, onClose }: Props & { onClose: () => void }) {
  const me = useMe()
  const ref = useRef<HTMLDialogElement>(null)
  const href = useRouterState({ select: (s) => s.location.href })
  const first = useRef(href)
  useEffect(() => ref.current?.showModal(), [])
  useEffect(() => {
    if (href !== first.current) onClose()
  }, [href, onClose])
  const act = (f: () => void) => () => {
    onClose()
    f()
  }
  return (
    <dialog
      ref={ref}
      aria-label="Menu lainnya"
      onCancel={(e) => (e.preventDefault(), onClose())}
      onClick={(e) => e.target === ref.current && onClose()}
      className="sheet mx-auto mt-auto mb-0 w-full max-w-xl rounded-t-[22px] bg-card text-ink lg:hidden"
    >
      <div className="px-4 pt-2.5 pb-[calc(1.25rem+env(safe-area-inset-bottom))]">
        <button type="button" aria-label="Tutup" onClick={onClose} className="mx-auto mb-2 grid h-6 w-16 place-items-center">
          <span className="h-1 w-10 rounded-full bg-(--field)" />
        </button>
        <Link to="/profil" onClick={onClose} className="flex items-center gap-3 rounded-xl p-2 active:bg-soft">
          <span className="grid size-11 shrink-0 place-items-center rounded-full bg-soft text-[16px] font-bold text-brand-ink">{me.name.slice(0, 1).toUpperCase()}</span>
          <span className="min-w-0 flex-1">
            <span className="block truncate text-[15px] font-semibold">{me.name}</span>
            <span className="block truncate text-[13px] text-muted">{me.email}</span>
          </span>
          <ChevronRight size={18} className="shrink-0 text-muted" />
        </Link>
        <div className="mt-2" onClick={onClose}>
          {status}
        </div>
        <ul className="mt-4 grid grid-cols-3 gap-y-3">
          {MORE.filter((m) => !m.admin || me.role === 'admin').map((m) => (
            <li key={m.to}>
              <Link to={m.to} onClick={onClose} className="sheet-item">
                <span className="tile">
                  <m.icon size={21} strokeWidth={1.9} />
                </span>
                {m.short}
              </Link>
            </li>
          ))}
          <Act icon={<CircleQuestionMark size={21} strokeWidth={1.9} />} label="Panduan" onClick={act(help)} />
          <Act icon={dark ? <Sun size={21} strokeWidth={1.9} /> : <Moon size={21} strokeWidth={1.9} />} label={dark ? 'Mode terang' : 'Mode gelap'} onClick={toggleTheme} />
          <Act icon={<LogOut size={20} strokeWidth={1.9} />} label="Keluar" onClick={act(logout)} />
        </ul>
      </div>
    </dialog>
  )
}
const Act = ({ icon, label, onClick }: { icon: ReactNode; label: string; onClick: () => void }) => (
  <li>
    <button type="button" onClick={onClick} className="sheet-item">
      <span className="tile">{icon}</span>
      {label}
    </button>
  </li>
)
