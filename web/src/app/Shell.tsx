import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, Outlet, useRouterState } from '@tanstack/react-router'
import { CircleQuestionMark, LogOut, Moon, Sun } from 'lucide-react'
import { lazy, type ReactNode, Suspense, useState } from 'react'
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

export function Shell() {
  const me = useMe()
  const client = useQueryClient()
  const [dark, toggle] = useTheme()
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
  // Percakapan yang terbuka memakai layar penuh di HP, seperti di WhatsApp. Kembali lewat panah di atasnya.
  const reading = useRouterState({ select: (x) => x.location.pathname === '/chat' && !!(x.location.search as { id?: number }).id })
  const status = !n ? '' : n.wa_paused ? 'Pengiriman berhenti' : n.wa_enabled ? 'Pengiriman menyala' : 'Pengiriman mati'
  const sending = n && (
    <Link to="/whatsapp" className="block rounded-xl bg-linear-to-br from-(--bar-from) to-(--bar-to) p-4 text-white">
      <span className="flex items-center gap-2 font-semibold">
        <i className={cx('size-2 rounded-full', n.wa_enabled ? 'bg-[#8df0b8]' : 'bg-white/50')} />
        {status}
      </span>
      <span className="num mt-0.5 block text-[13px] text-white/90">
        {angka(n.wa.today)} terkirim hari ini, {angka(n.wa.scheduled)} menunggu
      </span>
    </Link>
  )
  return (
    <div className={cx('min-h-dvh', !reading && 'with-dock')}>
      <aside className="fixed inset-y-0 left-0 z-50 hidden w-62 flex-col border-r bg-card lg:flex">
        <Link to="/" className="flex h-[68px] shrink-0 items-center gap-2 px-5" aria-label="CRM Seruni, ke beranda">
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
        <div className="flex items-center gap-1 border-t p-3">
          <Link to="/profil" className="flex min-w-0 flex-1 items-center gap-2.5 rounded-lg p-1.5 hover:bg-(--softer)" activeProps={{ className: 'bg-soft' }}>
            <span className="grid size-8 shrink-0 place-items-center rounded-full bg-soft text-[13px] font-bold text-brand-ink">{me.name.slice(0, 1).toUpperCase()}</span>
            <span className="truncate text-[13.5px] font-semibold">{me.name}</span>
          </Link>
          <button type="button" disabled={logout.isPending} onClick={() => logout.mutate()} aria-label="Keluar" title="Keluar" className="grid size-10 place-items-center rounded-lg text-muted hover:bg-(--softer) hover:text-ink">
            <LogOut size={18} />
          </button>
        </div>
      </aside>

      <div className="lg:pl-62">
        <header className="sticky top-0 z-30 flex h-[68px] items-center gap-2 border-b bg-card px-3 sm:gap-3 sm:px-6">
          <Link to="/" aria-label="CRM Seruni, ke beranda" className="mr-1 shrink-0 lg:hidden">
            <Logo className="h-5 w-auto text-(--logo)" />
          </Link>
          <div className="flex min-w-0 max-w-2xl flex-1" data-tour="find">
            <Find />
          </div>
          <button type="button" onClick={() => setTour('help')} aria-label="Panduan" title="Panduan" data-tour="help" className="hidden size-10 shrink-0 place-items-center rounded-lg text-muted hover:bg-soft hover:text-ink sm:ml-auto sm:grid">
            <CircleQuestionMark size={20} />
          </button>
          <button type="button" onClick={toggle} aria-label={dark ? 'Pakai tampilan terang' : 'Pakai tampilan gelap'} className="-ml-2 hidden size-10 shrink-0 place-items-center rounded-lg text-muted hover:bg-soft hover:text-ink sm:grid">
            {dark ? <Sun size={20} /> : <Moon size={20} />}
          </button>
          <Link to="/impor" className="btn btn-main h-11 px-5 max-md:hidden">
            Impor data customer
          </Link>
        </header>
        <main className="mx-auto max-w-[1360px] p-4 pb-[calc(1rem+var(--dock))] sm:p-6 sm:pb-[calc(1.5rem+var(--dock))]">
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
