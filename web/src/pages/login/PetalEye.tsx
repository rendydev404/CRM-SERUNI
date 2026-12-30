import { useEffect, useRef } from 'react'
import { CALM, clamp, lerp, onFrame, pointer, Spring } from './motion'

const petals = (count: number, turn: number, length: number, width: number) =>
  Array.from({ length: count }, (_, i) => (
    <path key={i} d={`M0 0C${-width} ${-length * 0.5} ${-width} ${-length * 0.92} 0 ${-length}C${width} ${-length * 0.92} ${width} ${-length * 0.5} 0 0Z`} transform={`rotate(${(i * 360) / count + turn})`} />
  ))
const LASHES = [[-11.5, 5.2, 62], [-6.3, 6.9, 32], [0, 7.6, 0], [6.3, 6.9, -32], [11.5, 5.2, -62]] as const

/** Tombol mata dengan iris bunga seruni: terpejam saat kata sandi disembunyikan, terbuka dan melirik kursor saat ditampilkan. */
export function PetalEye({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  const button = useRef<HTMLButtonElement>(null)
  const state = useRef({ open, hover: false })
  useEffect(() => {
    state.current.open = open
  }, [open])
  useEffect(() => {
    const el = button.current!
    const [lid, slit, iris, lashes] = ['[data-lid]', 'clipPath path', '[data-iris]', '[data-lashes]'].map((s) => el.querySelector<SVGElement>(s)!) as [SVGElement, SVGElement, SVGElement, SVGElement]
    const [k, gx, gy] = [new Spring(0, 150, 15), new Spring(0, 120, 16), new Spring(0, 120, 16)]
    let blink = 0
    return onFrame((dt, t) => {
      const s = state.current
      if (!s.open) blink = 0
      else if (!CALM && t > blink) {
        if (blink) k.v = -9
        blink = t + 3 + Math.random() * 3
      }
      k.t = s.open ? 1 : s.hover ? 0.34 : 0
      const q = clamp(k.step(dt), 0, 1.15)
      const box = el.getBoundingClientRect()
      const [dx, dy] = [pointer.x - box.left - box.width / 2, pointer.y - box.top - box.height / 2]
      const far = Math.hypot(dx, dy) || 1
      gx.t = (dx / far) * Math.min(4.2, far / 30)
      gy.t = (dy / far) * Math.min(2.6, far / 40)
      gx.step(dt)
      gy.step(dt)
      const d = `M-17 1Q0 ${lerp(13, -19, q)} 17 1Q0 ${lerp(13, 17, q)} -17 1Z`
      lid.setAttribute('d', d)
      slit.setAttribute('d', d)
      iris.setAttribute('transform', `translate(${gx.x} ${gy.x}) rotate(${q * 120 + (CALM ? 0 : t * 8)}) scale(${0.55 + 0.45 * q})`)
      lashes.setAttribute('opacity', `${clamp(1 - q * 1.6)}`)
      lashes.setAttribute('transform', `translate(0 ${-q * 4}) scale(1 ${1 - q * 0.7})`)
    })
  }, [])
  return (
    <button
      ref={button}
      type="button"
      className="lg-eye"
      aria-label={open ? 'Sembunyikan kata sandi' : 'Tampilkan kata sandi'}
      aria-pressed={open}
      onClick={onToggle}
      onPointerEnter={() => (state.current.hover = true)}
      onPointerLeave={() => (state.current.hover = false)}
    >
      <svg viewBox="-20 -20 40 40" aria-hidden="true">
        <clipPath id="lg-slit">
          <path />
        </clipPath>
        <path data-lid="" className="lg-lid" />
        <g clipPath="url(#lg-slit)">
          <g data-iris="">
            <g className="lg-iris">{petals(12, 0, 9.5, 2.9)}</g>
            <g className="lg-iris-in">{petals(8, 20, 5.8, 2.3)}</g>
            <circle r="1.9" className="lg-pupil" />
          </g>
        </g>
        <g data-lashes="" fill="currentColor">
          {LASHES.map(([x, y, turn]) => (
            <path key={x} d="M0 0C-1.7 2.6 -1.5 5.6 0 6.8C1.5 5.6 1.7 2.6 0 0Z" transform={`translate(${x} ${y}) rotate(${turn})`} />
          ))}
        </g>
      </svg>
    </button>
  )
}
