// Pemandangan layar masuk. Dua tampilan memakai bunga yang sama: bunga besar "Mekar" mengecil, berganti warna,
// dan hinggap di ujung tangkai saat berpindah ke "Tangkai", jadi peralihannya tidak pernah terputus.
import { Bloom, createGarden, palette } from './bloom'
import { CALM, clamp, lerp, onFrame, pointer, Spring } from './motion'

export type Look = 'mekar' | 'tangkai'
type Curve = [number, number, number, number, number, number, number, number]
/** Tangkai: titik kendali terhadap jangkarnya, ukuran bunga, daun [letak, sudut, besar]. */
type Stem = { p: Curve; r: number; leaves: [number, number, number][] }

const DARK = palette(['#6d3049', '#8c3d5f', '#b04f76', '#d0708f', '#eaa0b5', '#ffd3dd'])
const GARDEN = [
  ['#8e3459', '#a5426a', '#c4688a', '#e29db4', '#f3c6d3', '#ffe9ef'],
  ['#d9779b', '#e58ba6', '#efa9bd', '#f8cbd7', '#c4688a', '#8e3459'],
  ['#5d2440', '#7b3051', '#98406a', '#c06b8e', '#e29db4', '#f9d5df'],
].map(palette)
const SHOWER = ['#d0708f', '#eaa0b5', '#a5426a']
// Jangkar di layar lebar: ujung kanan garis email, garis kata sandi, dan tombol. Di HP: ujung kanan garis email saja.
const WIDE: Stem[] = [
  { p: [0, 0, 190, 0, 300, -26, 372, -216], r: 205, leaves: [[0.42, -48, 1.15], [0.62, 42, 0.95]] },
  { p: [0, 0, 260, 0, 470, 37, 716, -142], r: 172, leaves: [[0.5, 34, 1.15], [0.74, -52, 1.2]] },
  { p: [0, 0, 120, 2, 250, 22, 340, 127], r: 118, leaves: [[0.5, 40, 0.95]] },
]
const PHONE: Stem[] = [
  { p: [14, 34, 18, -66, -20, -186, -78, -392], r: 138, leaves: [[0.42, -150, 0.8]] },
  { p: [-20, -170, -130, -290, -262, -265, -262, -330], r: 60, leaves: [] },
]
const SHORT: Stem[] = [{ p: [14, 34, 18, -66, 6, -150, -44, -226], r: 56, leaves: [[0.42, -150, 0.7]] }]
const LEAF = 'M0 0C14 -26 52 -34 84 -12C58 14 22 18 0 0Z'

const point = (p: Curve, t: number) => {
  const u = 1 - t
  const mix = (i: 0 | 1) => u * u * u * p[i] + 3 * u * u * t * p[(i + 2) as 2 | 3] + 3 * u * t * t * p[(i + 4) as 4 | 5] + t * t * t * p[(i + 6) as 6 | 7]
  const slope = (i: 0 | 1) => u * u * (p[(i + 2) as 2 | 3] - p[i]) + 2 * u * t * (p[(i + 4) as 4 | 5] - p[(i + 2) as 2 | 3]) + t * t * (p[(i + 6) as 6 | 7] - p[(i + 4) as 4 | 5])
  return { x: mix(0), y: mix(1), turn: Math.atan2(slope(1), slope(0)) * 57.3 }
}
const smooth = (x: number) => x * x * (3 - 2 * x)

export type Scene = ReturnType<typeof createScene> & object

/** `root` berisi kanvas, svg tangkai, kupu-kupu, dan formulir. Mengembalikan `null` bila WebGL2 tidak ada. */
export function createScene(root: HTMLElement, start: Look, onFail: () => void) {
  const find = <T extends Element>(s: string) => root.querySelector<T>(s)!
  const garden = createGarden(find<HTMLCanvasElement>('canvas'), onFail)
  if (!garden) return null
  const [svg, moth, email, password, submit] = [find<SVGSVGElement>('.lg-stems'), find<SVGSVGElement>('.lg-moth'), find<HTMLInputElement>('input[type=email]'), find<HTMLInputElement>('[name=password]'), find<HTMLButtonElement>('[type=submit]')]
  const wings = moth.querySelectorAll('[data-wing]')
  const blooms = [new Bloom(DARK.slice()), new Bloom(GARDEN[1]!), new Bloom(GARDEN[2]!)]
  const main = blooms[0]!
  garden.blooms = blooms
  const sway = blooms.map(() => [new Spring(0, 22, 4), new Spring(0, 22, 4)] as const)
  const [big, droop, mx, my] = [new Spring(1, 16, 7), new Spring(0, 30, 7), new Spring(innerWidth * 0.6, 9, 4.4), new Spring(-60, 9, 4.4)]
  let look = start
  let blend = start === 'tangkai' ? 1 : 0
  let grown = 0
  let push = 0
  let wing = 0
  let state: 'idle' | 'busy' | 'done' = 'idle'
  let shown = false
  let seen = ''
  const timers = new Set<ReturnType<typeof setTimeout>>()
  const later = (f: () => void, ms: number) => void timers.add(setTimeout(f, ms))

  let stems: Stem[] = []
  let drawn: { line: SVGPathElement; leaves: SVGPathElement[]; p: Curve }[] = []
  let tails: SVGPathElement[] = []
  const add = (attrs: Record<string, string>) => {
    const el = document.createElementNS('http://www.w3.org/2000/svg', 'path')
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v)
    svg.append(el)
    return el
  }
  const phone = matchMedia('(max-width:900px)')
  const plant = () => {
    const next = phone.matches ? (innerHeight < 760 ? SHORT : PHONE) : WIDE
    if (next === stems) return
    stems = next
    svg.querySelectorAll(':scope > path').forEach((el) => el.remove())
    const line = () => add({ class: 'lg-stem', pathLength: '1', 'stroke-dasharray': '1 1' })
    tails = phone.matches ? [line(), line()] : []
    drawn = stems.map((s) => ({ line: line(), leaves: s.leaves.map(() => add({ d: LEAF, fill: 'url(#lg-leaf)' })), p: s.p }))
  }
  plant()
  addEventListener('resize', plant)

  const tap = (e: PointerEvent) => {
    if ((e.target as Element).closest('form, fieldset')) return
    const box = root.getBoundingClientRect()
    const [x, y] = [e.clientX - box.left, e.clientY - box.top]
    for (const f of blooms) {
      if (f.r < 2 || Math.hypot(x - f.x, y - f.y) > f.r * 0.85) continue
      f.pulse()
      garden.scatter(x, y, 13, SHOWER, 290)
      return
    }
  }
  root.addEventListener('pointerdown', tap)

  const stop = onFrame((dt, t) => {
    const box = root.getBoundingClientRect()
    const edge = (el: Element) => {
      const r = el.getBoundingClientRect()
      return { x: r.right - box.left, y: r.bottom - box.top, mid: r.top - box.top + r.height / 2, cx: r.left - box.left + r.width / 2 }
    }
    const [a, b, c] = [edge(email), edge(password), edge(submit)]
    const small = phone.matches
    const short = small && innerHeight < 760
    const filled = [email.value.includes('@'), !!password.value] as const
    const step = Number(filled[0]) + Number(filled[1])
    const focus = document.activeElement
    const [px, py] = [pointer.x - box.left, pointer.y - box.top]
    const to = look === 'tangkai' ? 1 : 0
    blend = CALM ? to : clamp(blend + Math.sign(to - blend) * (dt / 1.15))
    grown = CALM ? to : clamp(grown + (to ? dt / 1.35 : -dt / 0.75))
    const [m, grow] = [smooth(blend), 1 - (1 - grown) ** 2.4]
    push *= Math.exp(-dt * 4)
    droop.step(dt)
    big.step(dt)

    // Tangkai dan daun: bergoyang, menjauh dari kursor, dan terdorong saat mengetik.
    const fit = small ? 1 : clamp((garden.w - a.x - 150) / 790, 0.5, 1.35)
    svg.style.visibility = grown > 0 ? '' : 'hidden'
    const ends = drawn.map((stem, i) => {
      const { p, leaves } = stems[i]!
      const [sx, sy] = sway[i]!
      const f = blooms[i]!
      const anchor = small || i === 0 ? { x: a.x, y: a.y - 1.5 } : i === 1 ? { x: b.x, y: b.y - 1.5 } : { x: c.x, y: c.mid }
      const [dx, dy] = [px - f.x, py - f.y]
      const far = Math.hypot(dx, dy) || 1
      const repel = pointer.on * Math.exp((-far * far) / 9e4) * 34
      const wind = CALM ? 0 : 1
      sx.t = wind * (Math.sin(t * 0.8 + i * 2) * 9 + Math.sin(t * 1.9 + i) * 3) - (dx / far) * repel
      sy.t = wind * Math.cos(t * 0.7 + i) * 5 - (dy / far) * repel - (focus === (i ? password : email) ? push * 8 : 0) + droop.x * (small ? 26 : 70)
      sx.step(dt)
      sy.step(dt)
      const q = p.map((v, k) => (k % 2 ? anchor.y + v * Math.max(1, fit) : anchor.x + v * fit)) as Curve
      q[4] += sx.x * 0.6
      q[5] += sy.x * 0.6
      q[6] += sx.x
      q[7] += sy.x
      if (small && i === 1) {
        const join = point(drawn[0]!.p, 0.5)
        q[0] = join.x
        q[1] = join.y
      }
      stem.p = q
      const reach = small && i === 1 ? clamp(grow * 2 - 1) : grow
      stem.line.setAttribute('d', `M${q[0]} ${q[1]}C${q.slice(2).join(' ')}`)
      stem.line.setAttribute('stroke-dashoffset', `${1 - reach}`)
      leaves.forEach(([at, turn, size], k) => {
        const l = point(q, at)
        stem.leaves[k]!.setAttribute('transform', `translate(${l.x} ${l.y}) rotate(${l.turn + turn + wind * Math.sin(t * 1.6 + k * 2 + i) * 5 + sx.x * 0.3}) scale(${size * clamp((reach - at) * 4)})`)
      })
      return { x: q[6], y: q[7], r: stems[i]!.r * (small ? 1 : 0.55 + 0.45 * fit), reach }
    })
    if (small && tails.length) {
      const p = drawn[0]!.p
      const fork = point(p, 0.2)
      const low = b.y - 1.5
      tails[0]!.setAttribute('d', `M${p[0]} ${p[1]}C${p[0] - 1} ${low - 22} ${p[0]} ${low} ${b.x} ${low}`)
      tails[1]!.setAttribute('d', `M${fork.x} ${fork.y}C${fork.x + 2} ${fork.y + 18} ${fork.x - 2} ${a.y - 1.5} ${a.x} ${a.y - 1.5}`)
      for (const el of tails) el.setAttribute('stroke-dashoffset', `${clamp(1 - grow * 3)}`)
    }

    // Bunga utama meluncur di antara kedua tempatnya.
    const home = { x: garden.w * (small ? 0.5 : 0.7), y: small ? (short ? 40 : a.y - 479) : garden.h / 2, r: small ? (short ? 130 : 220) : Math.min(560, garden.h * 0.62) }
    const perch = ends[0]!
    // Latar terang membuka dari titik ini (login.css).
    const spot = `${Math.round(home.x)}px ${Math.round(home.y)}px`
    if (spot !== seen) root.style.setProperty('--lg-spot', (seen = spot))
    main.x = lerp(home.x, perch.x, m)
    main.y = lerp(home.y, perch.y, m) - Math.sin(m * Math.PI) * (small ? 0 : 60)
    main.r = lerp(home.r, perch.r, m) * big.x * (state === 'done' ? 1 : 1 - Math.sin(m * Math.PI) * 0.12)
    for (let i = 0; i < 18; i++) main.colors[i] = lerp(DARK[i]!, GARDEN[0]![i]!, m)
    blooms.slice(1).forEach((f, i) => {
      const e = ends[i + 1]
      if (!e) return void (f.r = 0)
      f.x = e.x
      f.y = e.y
      f.r = e.r * smooth(clamp((e.reach - 0.6) * 2.5))
    })

    // Seberapa mekar: sesuai isian; menguncup saat memeriksa.
    blooms.forEach((f, i) => {
      const alone = [0.46, 0.74, 1][step]!
      const own = [filled[0], filled[1], filled[0] && filled[1]][i] ? 1 : i < 2 && focus === (i ? password : email) ? 0.74 : 0.56
      f.open.t = state === 'busy' ? 0.15 : state === 'done' ? 1.28 : i ? own : lerp(alone, own, m)
      const idle = !pointer.on || performance.now() - pointer.at > 2500
      // Di "Mekar" bunganya memalingkan muka selama kata sandi diketik tersembunyi.
      if (!i && !to && focus === password && password.value && !shown) f.look(f.x + 520, f.y - 260, 0.8)
      else if (!i && !to && idle && (focus === email || focus === password)) {
        const e = focus === email ? a : b
        f.look(e.cx, e.mid, 0.62)
      } else if (pointer.on) f.look(px, py, 0.57, 680)
      else {
        f.tx.t = CALM ? 0 : Math.sin(t * 0.55 + i) * 0.18 - 0.16
        f.ty.t = 0.25
      }
    })

    // Kupu-kupu menghampiri bunga milik kolom yang sedang diisi.
    const host = blooms[focus === password ? 1 : focus === email ? 0 : Math.floor(t / 6) % drawn.length] ?? main
    const target = host.r > 2 ? host : main
    const gone = Math.hypot(target.x - mx.x, target.y - my.x)
    mx.t = to ? target.x + Math.sin(t * 2.1) * Math.min(70, gone * 0.25) : garden.w * 0.6
    my.t = to ? target.y - target.r * 0.12 + Math.cos(t * 2.7) * Math.min(60, gone * 0.25) : -90
    mx.step(dt)
    my.step(dt)
    if (!CALM) wing += dt * (gone > 40 ? 16 : 3)
    wings.forEach((w) => w.setAttribute('transform', `scale(${0.3 + 0.7 * Math.abs(Math.cos(wing))} 1)`))
    moth.style.transform = `translate(${mx.x - 38}px,${my.x - 32}px) rotate(${clamp(mx.v * 0.12, -50, 50)}deg) scale(${small ? 0.66 : 1})`
    garden.draw(dt)
  })

  return {
    setLook: (next: Look) => {
      if (next === look) return
      look = next
      main.pulse()
      garden.scatter(main.x, main.y, 22, SHOWER, 420)
    },
    typed: (field: 'email' | 'password') => {
      ;(look === 'tangkai' && field === 'password' ? blooms[1]! : main).pulse()
      push = 1
    },
    peek: (on: boolean) => {
      shown = on
      const f = look === 'tangkai' && blooms[1]!.r > 2 ? blooms[1]! : main
      f.pulse()
      if (on) garden.scatter(f.x, f.y, 8, SHOWER, 210)
    },
    busy: () => void (state = 'busy'),
    failed: () => {
      state = 'idle'
      droop.t = 1
      for (const f of blooms) f.wilt.t = 1
      main.shake = 1
      later(() => {
        droop.t = 0
        for (const f of blooms) f.wilt.t = 0
      }, 1500)
    },
    done: () => {
      state = 'done'
      for (const f of blooms) if (f.r > 2) garden.scatter(f.x, f.y, look === 'mekar' ? 70 : 28, SHOWER, 560)
      if (look === 'mekar') Object.assign(big, { t: 3.4, k: 40, d: 11 })
    },
    destroy: () => {
      stop()
      timers.forEach(clearTimeout)
      removeEventListener('resize', plant)
      root.removeEventListener('pointerdown', tap)
      svg.querySelectorAll(':scope > path').forEach((el) => el.remove())
      garden.destroy()
    },
  }
}
