import { ChevronLeft, ChevronRight, ImageOff, X, ZoomIn, ZoomOut } from 'lucide-react'
import { createContext, type MouseEvent, type PointerEvent, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { isoDate, jam, tgl, today } from '@/lib/format'
import { cx, Face } from '@/ui'

/** Membuka foto yang ditekan. Diisi oleh percakapan yang memuatnya. */
export const View = createContext<(photo: HTMLElement) => void>(() => undefined)

type Shot = { el: HTMLElement; src: string; caption: string; who: string; at: string }
/** Semua foto di percakapan, menurut urutannya di layar. Pengirim dan jamnya ada di gelembungnya. */
export const shots = (talk: HTMLElement): Shot[] =>
  [...talk.querySelectorAll<HTMLElement>('[data-photo]')].map((el) => {
    const from = el.closest<HTMLElement>('[data-who]')?.dataset
    return { el, src: el.dataset.photo ?? '', caption: el.dataset.caption ?? '', who: from?.who ?? '', at: from?.at ?? '' }
  })

const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches
/** Foto bergerak dari letak `from` ke letaknya sekarang, atau sebaliknya. Letaknya sendiri diatur lewat `translate`, jadi keduanya tidak bertabrakan. */
function glide(img: HTMLElement | null, from: DOMRect, back = false) {
  const to = img?.getBoundingClientRect()
  if (!img || !to?.width || !from.width || calm()) return
  const there = { transform: `translate(${from.x + from.width / 2 - to.x - to.width / 2}px, ${from.y + from.height / 2 - to.y - to.height / 2}px) scale(${from.width / to.width})` }
  const here = { transform: 'translate(0px, 0px) scale(1)' }
  img.animate(back ? [here, there] : [there, here], { duration: back ? 180 : 240, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)', fill: back ? 'forwards' : 'none' })
}
/** Letak foto kecilnya di chat, bila masih terlihat. */
const seen = (el: HTMLElement) => {
  const r = el.getBoundingClientRect()
  return r.bottom > 0 && r.top < innerHeight ? r : new DOMRect()
}
const clamp = (n: number, max: number) => Math.min(max, Math.max(-max, n))

/** Ukuran dan letak foto yang diperbesar, dalam piksel utuh. `x` dan `y`: sejauh apa bisa digeser dari tengah. */
type Zoom = { width: number; height: number; left: number; top: number; x: number; y: number }

/** Foto memenuhi layar seperti di WhatsApp, tanpa meninggalkan chat. */
export function Viewer({ list, start, onClose }: { list: Shot[]; start: number; onClose: () => void }) {
  const box = useRef<HTMLDialogElement>(null)
  const img = useRef<HTMLImageElement>(null)
  const hold = useRef<{ x: number; y: number; moved: boolean; touch: boolean } | null>(null)
  /** Geseran foto dari tengah, letak tetikus terakhir, dan letak foto sebelum ukurannya berubah. */
  const pan = useRef({ x: 0, y: 0 })
  const mouse = useRef<{ x: number; y: number } | null>(null)
  const before = useRef<DOMRect | null>(null)
  const leaving = useRef(false)
  const [i, setI] = useState(start)
  const [zoom, setZoom] = useState<Zoom | null>(null)
  const [lost, setLost] = useState(false)
  const shot = list[i]!

  useEffect(() => {
    const d = box.current
    if (!d || d.open) return
    d.showModal()
    glide(img.current, seen(list[start]!.el))
  }, [list, start])
  useLayoutEffect(() => {
    const el = img.current
    if (!el) return
    if (!zoom) {
      // Kembali ke tengah seketika; yang terlihat bergerak hanya `glide`.
      el.style.transition = 'none'
      el.style.translate = ''
    }
    glide(el, before.current ?? el.getBoundingClientRect())
    before.current = null
    if (!zoom) el.style.transition = ''
  }, [zoom])
  useEffect(() => {
    const reset = () => setZoom(null)
    addEventListener('resize', reset)
    return () => removeEventListener('resize', reset)
  }, [])

  const go = (step: number) => {
    if (!list[i + step]) return
    setI(i + step)
    setZoom(null)
    setLost(false)
  }
  const close = () => {
    const d = box.current
    if (!d || leaving.current) return
    leaving.current = true
    // Ditutup lebih dulu supaya fokus kembali ke fotonya di chat.
    const end = () => (d.close(), onClose())
    if (calm()) return end()
    if (!zoom) glide(img.current, seen(shot.el), true)
    d.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 180, easing: 'ease-in', fill: 'forwards' }).onfinish = end
  }

  /** Menggeser foto yang diperbesar, berhenti di tepinya. Hanya memindahkan lapisannya, tidak digambar ulang. */
  const slide = (x: number, y: number, z: Zoom, smooth = false) => {
    const el = img.current
    if (!el) return
    pan.current = { x: clamp(x, z.x), y: clamp(y, z.y) }
    el.style.transition = smooth ? 'translate 0.16s ease-out' : 'none'
    el.style.translate = `${Math.round(pan.current.x)}px ${Math.round(pan.current.y)}px`
  }
  const enlarge = (at?: { x: number; y: number }) => {
    const el = img.current
    const [r, room] = [el?.getBoundingClientRect(), el?.parentElement?.getBoundingClientRect()]
    if (!el || !r?.width || !room) return
    before.current = r
    if (zoom) return setZoom(null)
    // Sampai ukuran aslinya supaya tetap tajam, tetapi selalu terasa membesar.
    const scale = Math.min(3, Math.max(2, el.naturalWidth / r.width))
    const [width, height] = [Math.round(r.width * scale), Math.round(r.height * scale)]
    const z = { width, height, left: Math.round((room.width - width) / 2), top: Math.round((room.height - height) / 2), x: Math.max(0, (width - room.width) / 2), y: Math.max(0, (height - room.height) / 2) }
    // Titik yang ditekan tetap di bawah telunjuk.
    slide(at ? (1 - scale) * (at.x - r.x - r.width / 2) : 0, at ? (1 - scale) * (at.y - r.y - r.height / 2) : 0, z)
    mouse.current = at ?? null
    setZoom(z)
  }

  const move = (e: PointerEvent) => {
    const h = hold.current
    const last = mouse.current
    mouse.current = { x: e.clientX, y: e.clientY }
    const drag = h && (h.touch || e.buttons & 1)
    if (!drag) {
      // Tetikus tanpa ditekan: foto mengikuti ke arah yang dituju, sampai ke tepinya.
      if (!zoom || !last || e.pointerType !== 'mouse') return
      const by = (d: number, max: number, room: number) => (d * 2.5 * max) / room
      return slide(pan.current.x - by(e.clientX - last.x, zoom.x, innerWidth), pan.current.y - by(e.clientY - last.y, zoom.y, innerHeight), zoom)
    }
    const [dx, dy] = [e.clientX - h.x, e.clientY - h.y]
    if (!h.moved && Math.hypot(dx, dy) < 8) return
    h.moved = true
    if (zoom) {
      slide(pan.current.x + dx, pan.current.y + dy, zoom)
      h.x = e.clientX
      h.y = e.clientY
    } else if (h.touch && img.current) img.current.style.translate = Math.abs(dx) > Math.abs(dy) ? `${dx}px` : `0 ${Math.max(0, dy)}px`
  }
  const press = (e: MouseEvent) => {
    if (zoom || e.target === img.current) enlarge({ x: e.clientX, y: e.clientY })
    else close()
  }
  const release = (e: PointerEvent) => {
    const h = hold.current
    if (!h?.touch) return
    // Ketukan dibaca di sini: tepat setelah usapan, browser HP kadang tidak mengirim klik.
    if (!h.moved) return press(e)
    if (zoom) return
    const [dx, dy] = [e.clientX - h.x, e.clientY - h.y]
    if (Math.abs(dx) > Math.abs(dy) && Math.abs(dx) > 60 && list[i + (dx < 0 ? 1 : -1)]) return go(dx < 0 ? 1 : -1)
    if (dy > Math.abs(dx) && dy > 90) return close()
    if (img.current) img.current.style.translate = ''
  }

  const day = shot.at && isoDate(shot.at)
  return (
    <dialog
      ref={box}
      className={cx('viewer', !!zoom && 'viewer-zoom')}
      aria-label={`Foto dari ${shot.who}`}
      onCancel={(e) => (e.preventDefault(), close())}
      onClick={(e) => e.target === box.current && close()}
      onKeyDown={(e) => {
        if (e.key === 'ArrowLeft') go(-1)
        if (e.key === 'ArrowRight') go(1)
      }}
    >
      <header className="viewer-top relative z-1 flex items-center gap-3 px-3 py-2.5 sm:px-5">
        <Face name={shot.who} className="size-10 text-[15px]" />
        <div className="min-w-0 flex-1">
          <p className="truncate text-[14.5px] font-semibold">{shot.who}</p>
          {day && (
            <p className="num text-[12.5px] opacity-75">
              {day === today() ? 'Hari ini' : tgl(day)} pukul {jam(shot.at)}
            </p>
          )}
        </div>
        {list.length > 1 && (
          <p className="num px-1 text-[13px] opacity-75" aria-live="polite">
            {i + 1} dari {list.length}
          </p>
        )}
        {!lost && (
          <button type="button" className="viewer-btn" aria-label={zoom ? 'Perkecil foto' : 'Perbesar foto'} aria-pressed={!!zoom} onClick={() => enlarge()}>
            {zoom ? <ZoomOut size={20} /> : <ZoomIn size={20} />}
          </button>
        )}
        <button type="button" className="viewer-btn" aria-label="Tutup foto" onClick={close}>
          <X size={22} />
        </button>
      </header>

      {/* Papan tik memakai tombol di atas dan panah; yang di sini untuk tetikus dan sentuhan. */}
      <div
        className="relative mx-3 min-h-0 flex-1 sm:mx-20"
        role="presentation"
        style={{ touchAction: zoom ? 'none' : 'pinch-zoom' }}
        onPointerDown={(e) => (hold.current = { x: e.clientX, y: e.clientY, moved: false, touch: e.pointerType !== 'mouse' })}
        onPointerMove={move}
        onPointerUp={release}
        onPointerCancel={() => !zoom && img.current && (img.current.style.translate = '')}
        onWheel={(e) => zoom && slide(pan.current.x - e.deltaX, pan.current.y - e.deltaY, zoom, true)}
        onClick={(e) => !hold.current?.touch && !hold.current?.moved && press(e)}
      >
        {lost ? (
          <p className="absolute inset-0 m-auto grid h-fit w-fit justify-items-center gap-2 text-[14px] opacity-80">
            <ImageOff size={28} aria-hidden /> Foto tidak bisa dibuka lagi
          </p>
        ) : (
          <img key={shot.src + i} ref={img} src={shot.src} alt={shot.caption || `Foto dari ${shot.who}`} referrerPolicy="no-referrer" draggable={false} onError={() => setLost(true)} className={cx('viewer-img', zoom ? 'cursor-zoom-out active:cursor-grabbing' : 'cursor-zoom-in')} style={zoom ? { width: zoom.width, height: zoom.height, left: zoom.left, top: zoom.top } : undefined} />
        )}
      </div>
      {list.length > 1 && (
        <>
          <button type="button" className="viewer-btn viewer-side left-4" aria-label="Foto sebelumnya" disabled={i === 0} onClick={() => go(-1)}>
            <ChevronLeft size={24} />
          </button>
          <button type="button" className="viewer-btn viewer-side right-4" aria-label="Foto berikutnya" disabled={i === list.length - 1} onClick={() => go(1)}>
            <ChevronRight size={24} />
          </button>
        </>
      )}

      <p className="viewer-text relative z-1 mx-auto max-h-28 min-h-6 max-w-3xl overflow-y-auto px-5 py-4 text-center text-[14px] whitespace-pre-line [overflow-wrap:anywhere]">{shot.caption}</p>
    </dialog>
  )
}
