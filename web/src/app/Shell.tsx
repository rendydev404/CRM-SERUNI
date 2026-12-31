import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, Outlet, useRouterState } from '@tanstack/react-router'
import { ChevronLeft, CircleQuestionMark, FileUp, LogOut, Moon, Sun } from 'lucide-react'
import { lazy, type ReactNode, Suspense, useEffect, useState } from 'react'
import { api } from '@/api/client'
import { useMe } from '@/api/me'
import type { Now } from '@/api/types/Now'
import { SeruniLogo as Logo } from '@/brand/Logo'
import { angka } from '@/lib/format'
import { cx, Skeleton } from '@/ui'
import { useNews } from '@/lib/live'
import { Dock } from './Dock'
import { Find } from './Find'
import { type Badges, MENU } from './menu'
import type { TourMode } from './Tour'

const Tour = lazy(() => import('./Tour'))

export const nowQuery = { queryKey: ['home', 'now'], queryFn: ({ signal }: { signal: AbortSignal }) => api.get<Now>('/home/now', undefined, signal) }

function useTheme() {
  const [dark, setDark] = useState(() => document.documentElement.classList.contains('dark'))
  return [
    dark,
    () => {
      document.documentElement.classList.toggle('dark', !dark)
      try {
        localStorage.setItem('tema', dark ? 'terang' : 'gelap')
      } catch {}
      setDark(!dark)
    },
  ] as const
}

/** Menu samping bisa disembunyikan. Pilihannya diingat dan dipasang sebelum layar digambar (public/tema.js). */
function useSide() {
  const [open, setOpen] = useState(() => !document.documentElement.classList.contains('side-off'))
  useEffect(() => {
    document.documentElement.classList.toggle('side-off', !open)
    try {
      localStorage.setItem('menu', open ? 'tampil' : 'sembunyi')
    } catch {}
  }, [open])
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'b') {
        e.preventDefault()
        setOpen((o) => !o)
      }
    }
    addEventListener('keydown', key)
    return () => removeEventListener('keydown', key)
  }, [])
  return [open, setOpen] as const
}

export function Shell() {
  const me = useMe()
  const client = useQueryClient()
  const [dark, toggle] = useTheme()
  const [side, setSide] = useSide()
  useNews()
  const n = useQuery({ ...nowQuery, refetchInterval: 60_000 }).data
  const logout = useMutation({
    mutationFn: () => api.post('/auth/logout'),
    meta: { quiet: true },
    // ['me'] tidak dibuang: Gate sedang mengamatinya, dan layar masuk harus tetap bereaksi setelah ini.
    onSuccess: () => {
      client.setQueryData(['me'], null)
      client.removeQueries({ predicate: (q) => q.queryKey[0] !== 'me' })
    },
  })
  const badge: Badges = { '/whatsapp': [n?.wa.failed ?? 0, 'pesan gagal'], '/chat': [n?.chat_waiting ?? 0, 'chat perlu dibalas'] }
  const [tour, setTour] = useState<TourMode>(me.toured ? undefined : 'hello')
  // Turnya menunjuk menu samping, jadi menunya harus terlihat.
  useEffect(() => {
    if (tour === 'all' || tour === 'page') setSide(true)
  }, [tour, setSide])
  // Percakapan yang terbuka memakai layar penuh di HP, seperti di WhatsApp. Kembali lewat panah di atasnya.
  const inbox = useRouterState({ select: (x) => x.location.pathname === '/chat' })
  const reading = useRouterState({ select: (x) => x.location.pathname === '/chat' && !!(x.location.search as { id?: number }).id })
  const status = !n ? '' : n.wa_paused ? 'Pengiriman berhenti' : n.wa_enabled ? 'Pengiriman menyala' : 'Pengiriman mati'
  const sending = n && (
    <Link to="/whatsapp" className="block rounded-xl px-3 py-2.5 hover:bg-card/55">
      <span className="flex items-center gap-2 text-[13px] font-semibold">
        <i className={cx('size-2 rounded-full', n.wa_enabled ? 'bg-(--ok)' : 'bg-(--muted)/50')} />
        {status}
      </span>
      <span className="num mt-0.5 block text-[12.5px] text-muted">
        {angka(n.wa.today)} terkirim hari ini, {angka(n.wa.scheduled)} menunggu
      </span>
    </Link>
  )
  return (
    <div className={cx('min-h-dvh', !reading && 'with-dock')}>
      <aside id="menu-samping" className="shell-side fixed inset-y-0 left-0 z-50 hidden flex-col lg:flex">
        <Link to="/" className="flex h-(--head) shrink-0 items-center gap-2 px-5" aria-label="CRM Seruni, ke beranda">
          <Logo className="h-6 w-auto text-(--logo)" />
          <span className="rounded bg-soft px-1.5 py-0.5 text-[11.5px] font-bold text-brand-ink">CRM</span>
        </Link>
        <nav aria-label="Menu utama" data-tour="menu" className="grid flex-1 content-start gap-1 overflow-y-auto px-3 py-2">
          {MENU.filter((m) => !m.admin || me.role === 'admin').map((m) => (
            <Link key={m.to} to={m.to} className="side-link" activeOptions={{ exact: m.to === '/', includeSearch: false }}>
              <m.icon size={19} strokeWidth={1.9} />
              {m.label}
              {!!badge[m.to]?.[0] && (
                <span className="num ml-auto rounded-full bg-(--bad) px-1.5 text-[11.5px] font-bold text-(--card)" title={`${angka(badge[m.to]![0])} ${badge[m.to]![1]}`}>
                  {angka(badge[m.to]![0])}
                </span>
              )}
            </Link>
          ))}
        </nav>
        {sending && <div className="mx-3 mb-3">{sending}</div>}
        <div className="flex items-center gap-1 px-3 pt-1 pb-4">
          <Link to="/profil" className="flex min-w-0 flex-1 items-center gap-2.5 rounded-xl p-1.5 hover:bg-card/55" activeProps={{ className: 'bg-card' }}>
            <span className="face size-8 text-[13px]">{me.name.slice(0, 1).toUpperCase()}</span>
            <span className="truncate text-[13.5px] font-semibold">{me.name}</span>
          </Link>
          <button type="button" disabled={logout.isPending} onClick={() => logout.mutate()} aria-label="Keluar" title="Keluar" className="icon-btn">
            <LogOut size={18} />
          </button>
        </div>
      </aside>
      <button type="button" className="side-grip hidden lg:grid" aria-controls="menu-samping" aria-expanded={side} aria-label={side ? 'Sembunyikan menu' : 'Tampilkan menu'} title={`${side ? 'Sembunyikan' : 'Tampilkan'} menu (Ctrl B)`} onClick={() => setSide(!side)}>
        <ChevronLeft size={15} strokeWidth={2.4} />
      </button>

      <div className="shell-body">
        <header className="sticky top-0 z-30 flex h-(--head) items-center gap-2 bg-bg px-3 sm:px-6">
          <Link to="/" aria-label="CRM Seruni, ke beranda" tabIndex={side ? -1 : undefined} className="max-lg:hidden">
            <span className="head-logo mr-3 items-center">
              <Logo className="h-5.5 w-auto text-(--logo)" />
            </span>
          </Link>
          <Link to="/" aria-label="CRM Seruni, ke beranda" className="mr-1 shrink-0 lg:hidden">
            <Logo className="h-5 w-auto text-(--logo)" />
          </Link>
          <div className="flex min-w-0 max-w-2xl flex-1" data-tour="find">
            <Find />
          </div>
          <button type="button" onClick={() => setTour('help')} aria-label="Panduan" title="Panduan" data-tour="help" className="icon-btn max-sm:hidden sm:ml-auto">
            <CircleQuestionMark size={20} />
          </button>
          <button type="button" onClick={toggle} aria-label={dark ? 'Pakai tampilan terang' : 'Pakai tampilan gelap'} className="icon-btn -ml-1 max-sm:hidden">
            {dark ? <Sun size={20} /> : <Moon size={20} />}
          </button>
          <Link to="/impor" className="btn ml-1 max-md:hidden">
            <FileUp size={16} /> Impor data
          </Link>
        </header>
        <main className={inbox ? 'lg:pr-3' : 'mx-auto max-w-[1360px] p-4 pb-[calc(1rem+var(--dock))] sm:px-6 sm:pt-3 sm:pb-[calc(1.5rem+var(--dock))]'}>
          <Suspense fallback={<Skeleton />}>
            <Outlet />
          </Suspense>
        </main>
      </div>
      {!reading && <Dock badge={badge} status={sending} dark={dark} toggleTheme={toggle} help={() => setTour('help')} logout={() => logout.mutate()} />}
      {tour && (
        <Suspense>
          <Tour mode={tour} setMode={setTour} />
        </Suspense>
      )}
    </div>
  )
}

/** Judul halaman + tombol di kanannya. */
export const PageTitle = ({ title, note, children }: { title: ReactNode; note?: ReactNode; children?: ReactNode }) => (
  <div className="mb-4 flex flex-wrap items-center justify-between gap-3 sm:mb-5 print:hidden">
    <div className="min-w-0">
      <h1 className="text-[22px]">{title}</h1>
      {note && <p className="text-[13.5px] text-muted">{note}</p>}
    </div>
    {children && <div className="flex flex-wrap items-center gap-2">{children}</div>}
  </div>
)
