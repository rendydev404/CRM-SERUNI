import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useNavigate, useRouterState } from '@tanstack/react-router'
import { X } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { api } from '@/api/client'
import { meQuery, useMe } from '@/api/me'
import type { Me } from '@/api/types/Me'
import { Button, cx, Dialog } from '@/ui'

type Text = { title: string; text: string }
/**
 * `at`: nilai data-tour yang disorot, dicoba berurutan. Yang pertama terlihat di layar yang dipakai.
 * `open`: buka baris pertama di daftar ini dulu, supaya `at` yang pertama terlihat.
 */
type Step = Text & { path: string; at: string[]; open?: string; admin?: boolean; other?: Record<string, Text> }

const STEPS: Step[] = [
  { path: '/', at: ['menu', 'dock'], title: 'Semua fitur ada di menu', text: 'Pindah halaman dari sini. Angka merah menandai yang perlu Anda lihat, misalnya chat yang belum dibalas.', other: { dock: { title: 'Semua fitur ada di menu bawah', text: 'Pindah halaman dari sini, dan sisanya ada di Lainnya. Angka merah menandai yang perlu Anda lihat, misalnya chat yang belum dibalas.' } } },
  { path: '/', at: ['home', 'home-start'], title: 'Ringkasan di Beranda', text: 'Jumlah customer serta pesan yang menunggu, terkirim, dan gagal. Klik angkanya untuk melihat rinciannya.', other: { 'home-start': { title: 'Mulai dari tiga langkah ini', text: 'Setelah data pertama masuk, halaman ini berganti menjadi ringkasan belanja customer dan pesan WhatsApp.' } } },
  { path: '/', at: ['find'], title: 'Cari dari halaman mana pun', text: 'Ketik nama, username Shopee, nomor HP, nomor pesanan, atau resi. Hasilnya langsung muncul, tanpa menekan Enter.' },
  { path: '/impor', at: ['erp', 'import'], title: 'Data customer masuk sendiri', text: 'Pesanan dari ERP disalin tiap menit, jadi customer baru langsung tercatat tanpa diunggah.', other: { import: { title: 'Masukkan data customer', text: 'Unggah nama, nomor WhatsApp, pesanan, dan waktu pesannya dari Excel atau CSV. Berkas contohnya bisa diunduh di atas, dan Anda memeriksa hasilnya sebelum disimpan.' } } },
  { path: '/impor', at: ['import'], title: 'Tambah data dari berkas', text: 'Unggah nama, nomor WhatsApp, pesanan, dan waktu pesannya dari Excel atau CSV. Berkas contohnya bisa diunduh di atas, dan Anda memeriksa hasilnya sebelum disimpan.' },
  { path: '/impor', at: ['import-history'], title: 'Salah unggah bisa dibatalkan', text: 'Setiap impor tercatat di sini. Admin bisa membatalkannya, dan data dari berkas lain tetap aman.' },
  { path: '/customer', at: ['customers'], title: 'Customer dikelompokkan otomatis', text: 'Aktif: beli dalam 30 hari terakhir. Perlu disapa: terakhir beli 31 sampai 90 hari lalu. Lama tidak beli: lebih dari 90 hari.' },
  { path: '/whatsapp', at: ['wa'], title: 'Otomasi WhatsApp dari nomor resmi', text: 'CRM mengirim WhatsApp lewat jalur resmi Meta, bertahap pada jam kirim. Admin menyalakan dan mematikan semuanya di sini.' },
  { path: '/whatsapp', at: ['wa-rules'], title: 'Sistem yang memilih pesannya', text: 'Empat jenis pesan aktif bersamaan. Tiap customer dikirimi yang cocok dengan keadaan pesanannya, dan tiap jenis bisa dimatikan.' },
  { path: '/whatsapp', at: ['wa-list'], title: 'Pantau setiap pesan', text: 'Lihat mana yang masih menunggu, sudah terkirim, dibaca, atau gagal beserta alasannya.' },
  { path: '/chat', at: ['chat-list'], title: 'Balasan customer masuk ke sini', text: 'AI ChatGerCep menjawabnya otomatis. Yang belum dijawab siapa pun dikumpulkan di Perlu dibalas.' },
  { path: '/chat', at: ['chat-thread', 'chat-room', 'chat-list'], open: 'chat-list', title: 'Balas sendiri, atau ambil alih', text: 'Buka satu chat untuk membaca riwayat dan membalas. AI berhenti 1 jam setelah Anda membalas, atau 24 jam bila Anda menekan Ambil alih.' },
  { path: '/template', at: ['template', 'template-empty'], title: 'Template yang disetujui Meta', text: 'Pesan otomatis hanya bisa memakai teks yang sudah disetujui Meta. Admin bisa menambah, mengubah, dan menghapusnya.' },
  { path: '/pengguna', at: ['users'], admin: true, title: 'Tambahkan tim Anda', text: 'CS bisa mengimpor data, melihat customer, dan membalas chat. Admin juga mengatur template, pengiriman, dan akun.' },
  { path: '/', at: ['help', 'more'], title: 'Panduan ini selalu ada di sini', text: 'Tekan tombol ini kapan saja untuk mengulang tur, atau hanya untuk halaman yang sedang dibuka.', other: { more: { title: 'Panduan ini selalu ada di sini', text: 'Tekan Lainnya, lalu Panduan, kapan saja untuk mengulang tur, atau hanya untuk halaman yang sedang dibuka.' } } },
]

export type TourMode = 'hello' | 'help' | 'all' | 'page' | undefined

/** Sambutan saat pertama masuk, pilihan panduan, dan turnya. Dimuat hanya saat dibutuhkan. */
export default function Tour({ mode, setMode }: { mode: TourMode; setMode: (m: TourMode) => void }) {
  const me = useMe()
  const client = useQueryClient()
  const path = useRouterState({ select: (s) => s.location.pathname })
  // Gagal menyimpan bukan masalah bagi pengguna: turnya hanya ditawarkan sekali lagi lain kali.
  const seen = useMutation({ mutationFn: () => api.post('/auth/toured'), meta: { quiet: true }, onSuccess: () => client.setQueryData<Me | null>(meQuery.queryKey, (m) => m && { ...m, toured: true }) })
  const steps = STEPS.filter((s) => !s.admin || me.role === 'admin')
  const here = steps.filter((s) => s.path === path && s.at[0] !== 'help')
  const close = () => {
    if (!me.toured) seen.mutate()
    setMode(undefined)
  }
  if (mode === 'all' || mode === 'page') return <Run key={mode} steps={mode === 'all' ? steps : here} onClose={close} />
  if (mode === 'hello')
    return (
      <Dialog title={`Selamat datang, ${me.name}`} onClose={close}>
        <p className="text-[14.5px] text-muted">CRM ini menyimpan data customer, mengirim pesan WhatsApp otomatis, dan mengumpulkan semua balasannya. Lihat isinya sebentar lewat tur {steps.length} langkah.</p>
        <div className="mt-6 flex flex-wrap justify-end gap-2">
          <Button onClick={close}>Nanti saja</Button>
          <Button tone="main" autoFocus onClick={() => setMode('all')}>
            Mulai tur
          </Button>
        </div>
      </Dialog>
    )
  if (mode === 'help')
    return (
      <Dialog title="Panduan" onClose={() => setMode(undefined)}>
        <div className="grid gap-2.5">
          {here.length > 0 && <Choice title="Halaman ini saja" note={`${here.length} langkah`} onClick={() => setMode('page')} />}
          <Choice title="Tur lengkap" note={`${steps.length} langkah, semua halaman`} onClick={() => setMode('all')} />
        </div>
      </Dialog>
    )
  return null
}

const Choice = ({ title, note, onClick }: { title: string; note: string; onClick: () => void }) => (
  <button type="button" onClick={onClick} className="rounded-xl border border-(--field) px-4 py-3 text-left hover:border-brand hover:bg-(--softer)">
    <span className="block font-semibold">{title}</span>
    <span className="block text-[13px] text-muted">{note}</span>
  </button>
)

type Box = { x: number; y: number; w: number; h: number }
const PAD = 6
const GAP = 14
const EDGE = 12
const HEADER = 68
const find = (name: string) => [...document.querySelectorAll<HTMLElement>(`[data-tour="${name}"]`)].find((e) => e.checkVisibility({ visibilityProperty: true }) && e.getBoundingClientRect().width > 0)
const same = (a: Box | null, b: Box | null) => a === b || (!!a && !!b && a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h)

function Run({ steps, onClose }: { steps: Step[]; onClose: () => void }) {
  const navigate = useNavigate()
  const here = useRouterState({ select: (s) => s.location })
  const [want, setWant] = useState(0)
  // Yang tampil baru berganti setelah bagian berikutnya siap, jadi tidak ada kedipan saat pindah halaman.
  const [show, setShow] = useState<{ i: number; at?: string }>()
  const [box, setBox] = useState<Box | null>(null)
  const [size, setSize] = useState({ w: innerWidth, h: innerHeight })
  const [card, setCard] = useState({ w: 360, h: 200 })
  const ref = useRef<HTMLDivElement>(null)
  const phone = size.w < 640

  // Halaman di belakang tidak bisa diklik atau difokus selama tur. Fokus kembali ke tempat semula sesudahnya.
  useEffect(() => {
    const root = document.getElementById('root')!
    const before = document.activeElement
    root.inert = true
    return () => {
      root.inert = false
      if (before instanceof HTMLElement && before.isConnected) before.focus()
    }
  }, [])

  useEffect(() => {
    const step = steps[want]!
    if (here.pathname !== step.path || here.searchStr) void navigate({ to: step.path, search: {} })
    let frame = 0
    let opened = !step.open
    let opening = !!step.open
    const start = performance.now()
    const wait = () => {
      const arrived = location.pathname === step.path && (opened || !location.search)
      const list = arrived && step.open ? find(step.open) : undefined
      if (!opened && list && !list.querySelector('[role=status]')) {
        const row = list.querySelector('li a[href]')?.getAttribute('href')
        if (row) void navigate({ href: row })
        opened = true
        // Daftarnya kosong: tidak ada yang dibuka, jadi pakai bagian berikutnya di `at`.
        if (!row) opening = false
      }
      const ready = arrived && opened ? (opening ? step.at.slice(0, 1) : step.at) : []
      const at = ready.find((n) => find(n)) ?? (performance.now() - start > 3000 ? step.at.find((n) => find(n)) : undefined)
      // Bagiannya tidak ada, misalnya gagal dimuat: penjelasannya tetap tampil di tengah.
      if (!at && performance.now() - start < 4000) {
        frame = requestAnimationFrame(wait)
        return
      }
      const el = at && find(at)
      if (el) {
        const room = innerHeight - HEADER
        el.style.scrollMarginTop = `${HEADER + 16}px`
        el.scrollIntoView({ block: innerWidth < 640 || el.offsetHeight > room * 0.6 ? 'start' : 'center' })
      }
      setShow({ i: want, at })
    }
    wait()
    return () => cancelAnimationFrame(frame)
  }, [want])

  // Mengikuti bagian yang disorot saat halaman digulir, dimuat, atau diubah ukurannya.
  const at = show?.at
  useEffect(() => {
    let frame = 0
    const follow = () => {
      const r = at ? find(at)?.getBoundingClientRect() : undefined
      let next: Box | null = null
      if (r) {
        const x = Math.max(EDGE / 2, Math.round(r.left) - PAD)
        const y = Math.max(EDGE / 2, Math.round(r.top) - PAD)
        // Bagian yang sangat tinggi disorot atasnya saja, supaya kartunya tetap muat.
        const w = Math.min(Math.round(r.right) + PAD, innerWidth - EDGE / 2) - x
        const { offsetWidth: cw, offsetHeight: ch } = ref.current ?? { offsetWidth: 360, offsetHeight: 210 }
        const beside = Math.max(x, innerWidth - x - w) >= cw + GAP + EDGE || y >= ch + GAP + EDGE
        const h = Math.min(Math.round(r.bottom) + PAD - y, innerWidth < 640 ? innerHeight * 0.42 : innerHeight - y - (beside ? EDGE / 2 : ch + GAP + EDGE))
        next = { x, y, w, h }
      }
      setBox((b) => (same(b, next) ? b : next))
      setSize((s) => (s.w === innerWidth && s.h === innerHeight ? s : { w: innerWidth, h: innerHeight }))
      frame = requestAnimationFrame(follow)
    }
    follow()
    return () => cancelAnimationFrame(frame)
  }, [at])

  useLayoutEffect(() => {
    const e = ref.current
    if (e) setCard((c) => (c.w === e.offsetWidth && c.h === e.offsetHeight ? c : { w: e.offsetWidth, h: e.offsetHeight }))
  }, [show, size])
  useEffect(() => ref.current?.querySelector<HTMLElement>('[data-next]')?.focus({ preventScroll: true }), [show])

  const busy = show?.i !== want
  const last = want === steps.length - 1
  const move = (d: number) => {
    if (busy) return
    if (want + d >= steps.length) onClose()
    else if (want + d >= 0) setWant(want + d)
  }
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose()
      else if (e.key === 'ArrowRight') move(1)
      else if (e.key === 'ArrowLeft') move(-1)
      else if (e.key === 'Tab') {
        const all = [...(ref.current?.querySelectorAll<HTMLElement>('button:not(:disabled)') ?? [])]
        const edge = e.shiftKey ? all[0] : all.at(-1)
        if (document.activeElement !== edge && ref.current?.contains(document.activeElement)) return
        ;(e.shiftKey ? all.at(-1) : all[0])?.focus()
      } else return
      e.preventDefault()
    }
    document.addEventListener('keydown', key)
    return () => document.removeEventListener('keydown', key)
  })

  if (!show) return createPortal(<div className="fixed inset-0 z-[60] bg-[#2a1c24]/60" />, document.body)
  const step = steps[show.i]!
  const { title, text } = step.other?.[show.at ?? ''] ?? step
  const place = phone ? null : placed(box, card, size)
  // Di HP kartunya di bawah, kecuali yang disorot juga di bawah dan halamannya terlalu pendek untuk digulir.
  const above = phone && !!box && box.y + box.h > size.h - card.h - GAP - EDGE && box.y >= card.h + GAP + EDGE
  return createPortal(
    <div className="fixed inset-0 z-[60]">
      {box ? (
        <div className="pointer-events-none absolute rounded-xl ring-2 ring-[#e987a9] transition-[left,top,width,height] duration-300 ease-out" style={{ left: box.x, top: box.y, width: box.w, height: box.h, boxShadow: '0 0 0 2px #e987a9, 0 0 0 6px rgb(233 135 169 / 0.28), 0 0 0 200vmax rgb(42 28 36 / 0.6)' }} />
      ) : (
        <div className="absolute inset-0 bg-[#2a1c24]/60" />
      )}
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-labelledby="tur-judul"
        aria-describedby="tur-isi"
        className={cx('absolute rounded-xl bg-card text-ink shadow-2xl dark:ring-1 dark:ring-[#6b4657]', phone ? cx('inset-x-3', above ? 'top-3' : 'bottom-3') : 'w-[22.5rem] transition-[left,top] duration-300 ease-out')}
        style={place ? { left: place.x, top: place.y } : undefined}
      >
        {place?.arrow && <span aria-hidden className="absolute size-3 rotate-45 bg-card" style={place.arrow} />}
        <div className="relative p-5">
          <div className="flex items-start justify-between gap-4">
            <h2 id="tur-judul" className="text-[16.5px] leading-snug" aria-live="polite">
              {title}
            </h2>
            <button type="button" onClick={onClose} aria-label="Tutup tur" className="-mt-2 -mr-2 grid size-9 shrink-0 place-items-center rounded-lg text-muted hover:bg-soft">
              <X size={17} />
            </button>
          </div>
          <p id="tur-isi" className="mt-1.5 text-[14px] text-muted">
            {text}
          </p>
          {steps.length > 1 && (
            <div className="mt-4 h-1 overflow-hidden rounded-full bg-(--plain-soft)" aria-hidden>
              <div className="h-full rounded-full bg-brand transition-[width] duration-300" style={{ width: `${((show.i + 1) / steps.length) * 100}%` }} />
            </div>
          )}
          <div className="mt-4 flex items-center gap-2">
            <span className="num mr-auto text-[13px] text-muted">
              {show.i + 1} dari {steps.length}
            </span>
            {want > 0 && (
              <Button small onClick={() => move(-1)}>
                Kembali
              </Button>
            )}
            <Button small tone="main" data-next aria-busy={busy || undefined} onClick={() => move(1)}>
              {last ? 'Selesai' : 'Lanjut'}
            </Button>
          </div>
        </div>
      </div>
    </div>,
    document.body,
  )
}

/** Kartu di sisi yang muat: kanan, kiri, bawah, lalu atas. Bila tidak ada yang muat, di dalam sorotan bagian bawah. */
function placed(b: Box | null, c: { w: number; h: number }, v: { w: number; h: number }): { x: number; y: number; arrow?: Record<string, number> } {
  const cx = (x: number) => Math.max(EDGE, Math.min(x, v.w - c.w - EDGE))
  const cy = (y: number) => Math.max(EDGE, Math.min(y, v.h - c.h - EDGE))
  if (!b) return { x: (v.w - c.w) / 2, y: (v.h - c.h) / 2 }
  const room = c.w + GAP + EDGE
  const mid = { x: b.x + b.w / 2, y: b.y + Math.min(b.h, v.h) / 2 }
  if (v.w - b.x - b.w >= room || b.x >= room) {
    const right = v.w - b.x - b.w >= room
    const y = cy(mid.y - c.h / 2)
    const top = Math.max(16, Math.min(mid.y - y - 6, c.h - 28))
    return right ? { x: b.x + b.w + GAP, y, arrow: { left: -6, top } } : { x: b.x - c.w - GAP, y, arrow: { right: -6, top } }
  }
  const x = cx(mid.x - c.w / 2)
  const left = Math.max(16, Math.min(mid.x - x - 6, c.w - 28))
  if (v.h - b.y - b.h >= c.h + GAP + EDGE) return { x, y: b.y + b.h + GAP, arrow: { left, top: -6 } }
  if (b.y >= c.h + GAP + EDGE) return { x, y: b.y - c.h - GAP, arrow: { left, bottom: -6 } }
  return { x: cx(b.x + b.w - c.w - 20), y: cy(b.y + b.h - c.h - 20) }
}
