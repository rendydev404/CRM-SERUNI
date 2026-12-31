import { ChevronLeft, ChevronRight, ImageOff, X, ZoomIn, ZoomOut } from 'lucide-react'
import { createContext, type MouseEvent, type PointerEvent, useEffect, useRef, useState } from 'react'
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

const SCALE = 2.5
const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches
/** Dari letak foto kecilnya ke tengah layar, atau sebaliknya. */
function fly(img: HTMLElement | null, el: HTMLElement, back: boolean) {
  const [a, b] = [el.getBoundingClientRect(), img?.getBoundingClientRect()]
  if (!img || !b?.width || !a.width || a.bottom < 0 || a.top > innerHeight || calm()) return
  const small = { transform: `translate(${a.x + a.width / 2 - b.x - b.width / 2}px, ${a.y + a.height / 2 - b.y - b.height / 2}px) scale(${a.width / b.width})` }
  img.animate(back ? [{ transform: 'none' }, small] : [small, { transform: 'none' }], { duration: back ? 180 : 240, easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)', fill: back ? 'forwards' : 'none' })
}

/** Foto memenuhi layar seperti di WhatsApp, tanpa meninggalkan chat. */
export function Viewer({ list, start, onClose }: { list: Shot[]; start: number; onClose: () => void }) {
  const box = useRef<HTMLDialogElement>(null)
  const img = useRef<HTMLImageElement>(null)
  const hold = useRef<{ x: number; y: number; moved: boolean; touch: boolean } | null>(null)
  /** Letak foto sebelum diperbesar, dan titik yang sedang dilihat dalam persen. */
  const look = useRef({ x: 0, y: 0, w: 1, h: 1, px: 50, py: 50 })
  const leaving = useRef(false)
  const [i, setI] = useState(start)
  const [zoom, setZoom] = useState(false)
  const [lost, setLost] = useState(false)
  const shot = list[i]!

  useEffect(() => {
    const d = box.current
    if (!d || d.open) return
    d.showModal()
    fly(img.current, list[start]!.el, false)
  }, [list, start])

  const go = (step: number) => {
    if (!list[i + step]) return
    setI(i + step)
    setZoom(false)
    setLost(false)
  }
  const close = () => {
    const d = box.current
    if (!d || leaving.current) return
    leaving.current = true
    // Ditutup lebih dulu supaya fokus kembali ke fotonya di chat.
    const end = () => (d.close(), onClose())
    if (calm()) return end()
    if (!zoom) fly(img.current, shot.el, true)
    d.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 180, easing: 'ease-in', fill: 'forwards' }).onfinish = end
  }

  const aim = (px: number, py: number) => {
    const l = look.current
    l.px = Math.min(100, Math.max(0, px))
    l.py = Math.min(100, Math.max(0, py))
    if (img.current) img.current.style.transformOrigin = `${l.px}% ${l.py}%`
  }
  const aimAt = (x: number, y: number) => {
    const l = look.current
    aim(((x - l.x) / l.w) * 100, ((y - l.y) / l.h) * 100)
  }
  const enlarge = (at?: { x: number; y: number }) => {
    const r = img.current?.getBoundingClientRect()
    if (!zoom && r) {
      look.current = { x: r.x, y: r.y, w: r.width, h: r.height, px: 50, py: 50 }
      aimAt(at?.x ?? r.x + r.width / 2, at?.y ?? r.y + r.height / 2)
    }
    setZoom(!zoom)
  }

  const move = (e: PointerEvent) => {
    const h = hold.current
    if (e.pointerType === 'mouse') return void (zoom && aimAt(e.clientX, e.clientY))
    if (!h) return
    const [dx, dy] = [e.clientX - h.x, e.clientY - h.y]
    if (!h.moved && Math.hypot(dx, dy) < 8) return
    h.moved = true
    if (zoom) {
      const l = look.current
      aim(l.px - (dx / (l.w * (SCALE - 1))) * 100, l.py - (dy / (l.h * (SCALE - 1))) * 100)
      h.x = e.clientX
      h.y = e.clientY
    } else if (h.moved && img.current) img.current.style.translate = Math.abs(dx) > Math.abs(dy) ? `${dx}px` : `0 ${Math.max(0, dy)}px`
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
      className={cx('viewer', zoom && 'viewer-zoom')}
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
          <button type="button" className="viewer-btn" aria-label={zoom ? 'Perkecil foto' : 'Perbesar foto'} aria-pressed={zoom} onClick={() => enlarge()}>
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
        onPointerCancel={() => img.current && (img.current.style.translate = '')}
        onClick={(e) => !hold.current?.touch && press(e)}
      >
        {lost ? (
          <p className="absolute inset-0 m-auto grid h-fit w-fit justify-items-center gap-2 text-[14px] opacity-80">
            <ImageOff size={28} aria-hidden /> Foto tidak bisa dibuka lagi
          </p>
        ) : (
          <img key={shot.src + i} ref={img} src={shot.src} alt={shot.caption || `Foto dari ${shot.who}`} referrerPolicy="no-referrer" draggable={false} onError={() => setLost(true)} className={cx('viewer-img', zoom ? 'cursor-zoom-out' : 'cursor-zoom-in')} style={{ scale: zoom ? SCALE : 1 }} />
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
