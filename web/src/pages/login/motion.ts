// Alat gerak bersama layar masuk: pegas, letak kursor, dan satu putaran bingkai.
export const CALM = matchMedia('(prefers-reduced-motion:reduce)').matches
export const lerp = (a: number, b: number, k: number) => a + (b - a) * k
export const clamp = (x: number, a = 0, b = 1) => Math.min(b, Math.max(a, x))

export class Spring {
  v = 0
  t: number
  constructor(public x = 0, public k = 90, public d = 13) {
    this.t = x
  }
  step(dt: number) {
    if (CALM) return (this.x = this.t)
    this.v += ((this.t - this.x) * this.k - this.v * this.d) * dt
    return (this.x += this.v * dt)
  }
}

export const pointer = { x: innerWidth / 2, y: innerHeight / 2, on: 0, at: -9e9 }
const jobs = new Set<(dt: number, t: number) => void>()
let raf = 0
let last = 0
const track = (e: PointerEvent) => void Object.assign(pointer, { x: e.clientX, y: e.clientY, on: 1, at: performance.now() })
const leave = () => void (pointer.on = 0)
// Layar sentuh tidak punya kursor yang menetap: begitu jari diangkat, bunga kembali ke gerak sendiri.
const lift = (e: PointerEvent) => void (e.pointerType !== 'mouse' && leave())
const run = (now: number) => {
  const dt = Math.min((now - last) / 1000, 0.033)
  last = now
  for (const job of jobs) job(dt, now / 1000)
  raf = requestAnimationFrame(run)
}
/** Menjalankan `job` tiap bingkai; putaran berhenti sendiri saat tidak ada lagi yang memakainya. */
export function onFrame(job: (dt: number, t: number) => void) {
  if (!jobs.size) {
    addEventListener('pointermove', track)
    addEventListener('pointerdown', track)
    addEventListener('pointerup', lift)
    addEventListener('pointercancel', lift)
    document.documentElement.addEventListener('pointerleave', leave)
    last = performance.now()
    raf = requestAnimationFrame(run)
  }
  jobs.add(job)
  return () => {
    jobs.delete(job)
    if (jobs.size) return
    cancelAnimationFrame(raf)
    removeEventListener('pointermove', track)
    removeEventListener('pointerdown', track)
    removeEventListener('pointerup', lift)
    removeEventListener('pointercancel', lift)
    document.documentElement.removeEventListener('pointerleave', leave)
  }
}
