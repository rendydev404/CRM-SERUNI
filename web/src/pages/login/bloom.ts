// Bunga seruni 3D tanpa pustaka: tiap kelopak satu lembar melengkung yang dihitung dan digambar GPU.
import { CALM, clamp, pointer, Spring } from './motion'

const PETAL = `#version 300 es
precision highp float;
layout(location=0) in vec2 g;layout(location=1) in vec4 a;layout(location=2) in vec4 b;
uniform vec2 size,at,tilt;uniform float R,open,time,wilt;uniform vec4 pulse;uniform vec3 point,W[6];
out vec3 n,tint;out vec2 uv;
void main(){
 // Lapisan luar (t=0) membuka lebih dulu daripada yang dalam (t=1).
 float t=a.w,o=clamp(open*1.6-t*.6,0.,1.);o=o*o*(3.-2.*o)+max(open-1.,0.)*.5;
 vec2 dir=vec2(cos(a.z),sin(a.z));
 float e=mix(1.32,mix(.12,1.25,pow(t,1.2)),o)+(b.z-.5)*.16,c=mix(.75,mix(-.55,.35,t),o)+.0123;
 e+=.045*sin(time*1.5+b.z*6.3+a.z*3.);
 vec2 mid=dir*b.x*.6;float d=length(point.xy-mid);e+=.6*exp(-d*d*8.)*point.z;
 for(int i=0;i<4;i++)if(pulse[i]>=0.){float q=(length(mid)-pulse[i]*1.7)*4.5;e+=.5*exp(-q*q)*exp(-pulse[i]*1.1);}
 e-=wilt*(.35+.5*b.z);c-=wilt*(.7+.5*b.z);if(abs(c)<.01)c=.01;
 float s=g.y,es=e+c*s,r=b.x*(sin(es)-sin(e))/c,z=b.x*(cos(e)-cos(es))/c,end=max(0.,(s-.62)/.38);
 float w=b.y*(.42+.58*smoothstep(0.,.6,s))*sqrt(max(0.,1.-end*end));
 vec3 T=vec3(-dir.y,dir.x,0.),N=vec3(-sin(es)*dir,cos(es)),p=vec3(dir*r,z+t*.1)+T*g.x*w+N*.42*g.x*g.x*w,m=normalize(N-T*.84*g.x);
 float ca=cos(tilt.x),sa=sin(tilt.x),cb=cos(tilt.y),sb=sin(tilt.y);
 mat3 M=mat3(1,0,0,0,cb,sb,0,-sb,cb)*mat3(ca,0,-sa,0,1,0,sa,0,ca);p=M*p;n=M*m;
 vec2 q=at+vec2(p.x,-p.y)*R/(1.-p.z*.22);
 gl_Position=vec4(q.x/size.x*2.-1.,1.-q.y/size.y*2.,-p.z*.2,1.);
 float k=t*5.;int i=int(min(k,4.));tint=mix(W[i],W[i+1],k-float(i))*(.94+.12*b.z);uv=g;}`
const LOOSE = `#version 300 es
precision highp float;
layout(location=0) in vec2 g;layout(location=1) in vec4 a;layout(location=2) in vec4 b;
uniform vec2 size;out vec3 n,tint;out vec2 uv;
void main(){float s=g.y,end=max(0.,(s-.62)/.38),w=.3*(.42+.58*smoothstep(0.,.6,s))*sqrt(max(0.,1.-end*end));
 vec3 p=vec3(g.x*w,s-.5,.35*(s-.5)*(s-.5)+.4*g.x*g.x*w),m=normalize(vec3(-.8*g.x,-.7*(s-.5),1.)),S=sin(vec3(b.xy,a.w)),C=cos(vec3(b.xy,a.w));
 mat3 M=mat3(C.z,S.z,0,-S.z,C.z,0,0,0,1)*mat3(1,0,0,0,C.x,S.x,0,-S.x,C.x)*mat3(C.y,0,-S.y,0,1,0,S.y,0,C.y);
 p=M*p;n=M*m;vec2 q=a.xy+vec2(p.x,-p.y)*a.z;gl_Position=vec4(q.x/size.x*2.-1.,1.-q.y/size.y*2.,-p.z*.05-.8,1.);
 tint=vec3(mod(b.w,256.),mod(floor(b.w/256.),256.),floor(b.w/65536.))/255.;uv=g;}`
const SKIN = `#version 300 es
precision highp float;in vec3 n,tint;in vec2 uv;uniform vec3 light;uniform float deep;out vec4 o;
void main(){vec3 N=normalize(n);bool back=N.z<0.;if(back)N=-N;
 float ao=mix(deep,1.,smoothstep(0.,.8,uv.y)),vein=1.-.13*smoothstep(.55,1.,abs(sin(uv.x*7.5)))*(1.-uv.y*.7);
 float t=(.3+.8*max(dot(N,light),0.))*ao*vein+.18*pow(1.-N.z,2.)*ao;if(back)t*=.8;
 // Bayangan ditarik ke plum supaya kelopak pucat tidak tampak abu-abu.
 vec3 c=tint*mix(vec3(.5,.14,.3),vec3(1.05),clamp(t,0.,1.05));
 c+=vec3(1.,.86,.9)*.12*pow(max(reflect(-light,N).z,0.),14.)*ao;
 o=vec4(mix(c,tint*1.08,.25*smoothstep(.7,1.,uv.y)+.22*smoothstep(.75,1.,abs(uv.x))*ao),1.);}`

/** Lapisan kelopak dari luar ke dalam: banyaknya, panjang, setengah lebar. */
const LAYERS: [number, number, number][] = [[30, 0.98, 0.088], [26, 0.84, 0.084], [23, 0.69, 0.078], [18, 0.54, 0.07], [13, 0.4, 0.06], [8, 0.28, 0.05]]
const COLS = 8
const ROWS = 14
const MAX_LOOSE = 90
const byte = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))
/** Enam warna lapisan menjadi 18 angka untuk GPU. */
export const palette = (hex: string[]) => new Float32Array(hex.flatMap(byte).map((v) => v / 255))

export class Bloom {
  x = 0
  y = 0
  r = 0
  deep = 0.34
  shake = 0
  open = new Spring(0, 26, 7)
  wilt = new Spring(0, 40, 8)
  tx = new Spring(0, 30, 8)
  ty = new Spring(0, 30, 8)
  near = new Spring(0, 60, 14)
  pulses = [-1, -1, -1, -1]
  private next = 0
  constructor(public colors: Float32Array) {}
  /** Gelombang yang merambat dari pusat ke ujung kelopak. */
  pulse() {
    this.pulses[this.next++ % 4] = 0
  }
  look(x: number, y: number, power: number, far = 620) {
    this.tx.t = clamp((x - this.x) / far, -1, 1) * power
    this.ty.t = clamp((y - this.y) / far, -1, 1) * power
  }
  step(dt: number) {
    this.pulses.forEach((p, i) => p >= 0 && (this.pulses[i] = p + dt > 3 ? -1 : p + dt))
    this.shake = Math.max(0, this.shake - dt * 1.4)
    this.near.t = pointer.on
    for (const s of [this.open, this.wilt, this.tx, this.ty, this.near]) s.step(dt)
  }
}

type Loose = { x: number; y: number; vx: number; vy: number; a: number; b: number; c: number; va: number; vb: number; age: number; size: number; color: number; phase: number }

/** Kanvas berisi bunga dan kelopak lepas. `null` bila peramban tidak mendukung WebGL2; `onFail` bila kartu grafisnya menolak. */
export function createGarden(canvas: HTMLCanvasElement, onFail: () => void) {
  const gl = canvas.getContext('webgl2', { antialias: true, premultipliedAlpha: true, powerPreference: 'low-power' })
  if (!gl) return null
  const program = (vertex: string) => {
    const p = gl.createProgram()
    for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, SKIN]] as const) {
      const s = gl.createShader(type)!
      gl.shaderSource(s, source)
      gl.compileShader(s)
      gl.attachShader(p, s)
    }
    gl.linkProgram(p)
    const seen = new Map<string, WebGLUniformLocation | null>()
    return { p, at: (name: string) => (seen.has(name) ? seen.get(name)! : (seen.set(name, gl.getUniformLocation(p, name)), seen.get(name)!)) }
  }
  const petal = program(PETAL)
  const loose = program(LOOSE)
  // Penyusunan program GPU bisa ratusan milidetik; ditunggu di latar supaya formulir tidak tertahan.
  const parallel = gl.getExtension('KHR_parallel_shader_compile')
  let status: 'wait' | 'ready' | 'failed' = 'wait'
  const ready = () => {
    if (status !== 'wait') return status === 'ready'
    const all = (what: number) => [petal, loose].every(({ p }) => gl.getProgramParameter(p, what))
    if (parallel && !all(parallel.COMPLETION_STATUS_KHR) && !gl.isContextLost()) return false
    status = all(gl.LINK_STATUS) ? 'ready' : 'failed'
    if (status === 'failed') onFail()
    return status === 'ready'
  }

  const grid: number[] = []
  const index: number[] = []
  // Baris lebih rapat ke ujung supaya ujung kelopak membulat halus.
  for (let j = 0; j <= ROWS; j++) for (let i = 0; i <= COLS; i++) grid.push((i / COLS) * 2 - 1, 1 - (1 - j / ROWS) ** 1.9)
  for (let j = 0; j < ROWS; j++) for (let i = 0; i < COLS; i++) {
    const k = j * (COLS + 1) + i
    index.push(k, k + 1, k + COLS + 1, k + 1, k + COLS + 2, k + COLS + 1)
  }
  const buffer = (type: number, data: Float32Array | Uint16Array, usage: number = gl.STATIC_DRAW) => {
    const b = gl.createBuffer()
    gl.bindBuffer(type, b)
    gl.bufferData(type, data, usage)
    return b
  }
  const gridBuffer = buffer(gl.ARRAY_BUFFER, new Float32Array(grid))
  const indexBuffer = buffer(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(index))
  const layout = (data: Float32Array, usage?: number) => {
    const vao = gl.createVertexArray()
    gl.bindVertexArray(vao)
    gl.bindBuffer(gl.ARRAY_BUFFER, gridBuffer)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
    const items = buffer(gl.ARRAY_BUFFER, data, usage)
    for (const i of [1, 2]) {
      gl.enableVertexAttribArray(i)
      gl.vertexAttribPointer(i, 4, gl.FLOAT, false, 32, (i - 1) * 16)
      gl.vertexAttribDivisor(i, 1)
    }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer)
    gl.bindVertexArray(null)
    return { vao, items }
  }
  const petals = LAYERS.flatMap(([count, length, width], i) =>
    Array.from({ length: count }, (_, j) => {
      const seed = Math.random()
      return [0, 0, ((j + (i % 2) * 0.5) / count) * Math.PI * 2, i / (LAYERS.length - 1), length * (0.93 + 0.12 * seed), width, seed, 0]
    }).flat(),
  )
  const flower = layout(new Float32Array(petals))
  const looseData = new Float32Array(MAX_LOOSE * 8)
  const looseLayout = layout(looseData, gl.DYNAMIC_DRAW)
  const falling: Loose[] = []
  const garden = { w: 0, h: 0, blooms: [] as Bloom[], scatter, draw, destroy: () => observer.disconnect() }
  const observer = new ResizeObserver(() => {
    const scale = Math.min(devicePixelRatio, 1.5)
    garden.w = canvas.clientWidth
    garden.h = canvas.clientHeight
    canvas.width = garden.w * scale
    canvas.height = garden.h * scale
  })
  observer.observe(canvas)
  let time = 0

  /** Menaburkan `count` kelopak lepas dari satu titik. */
  function scatter(x: number, y: number, count: number, colors: string[], power = 260) {
    if (CALM) return
    for (let i = 0; i < count; i++) {
      if (falling.length >= MAX_LOOSE) falling.shift()
      const [turn, speed, rnd] = [Math.random() * 6.28, power * (0.3 + Math.random()), () => Math.random() * 6]
      const [r, g, b] = byte(colors[i % colors.length]!) as [number, number, number]
      falling.push({ x, y, vx: Math.cos(turn) * speed, vy: Math.sin(turn) * speed - power * 0.5, a: rnd(), b: rnd(), c: rnd(), va: Math.random() * 3 - 1.5, vb: Math.random() * 3 - 1.5, age: 0, size: 26 + Math.random() * 22, color: r + g * 256 + b * 65536, phase: rnd() })
    }
  }

  function draw(dt: number) {
    if (!gl || !garden.w || !ready()) return
    if (!CALM) time += dt
    const box = canvas.getBoundingClientRect()
    const [px, py] = [pointer.x - box.left, pointer.y - box.top]
    const light = [((px / garden.w) * 2 - 1) * 0.45 - 0.15, (1 - (py / garden.h) * 2) * 0.35 + 0.4, 0.95] as const
    const len = Math.hypot(...light)
    const common = (p: typeof petal) => {
      gl.useProgram(p.p)
      gl.uniform2f(p.at('size'), garden.w, garden.h)
      gl.uniform3f(p.at('light'), light[0] / len, light[1] / len, light[2] / len)
    }
    gl.viewport(0, 0, canvas.width, canvas.height)
    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
    gl.enable(gl.DEPTH_TEST)
    common(petal)
    gl.uniform1f(petal.at('time'), time)
    gl.bindVertexArray(flower.vao)
    for (const f of garden.blooms) {
      f.step(dt)
      if (f.r < 2) continue
      gl.clear(gl.DEPTH_BUFFER_BIT)
      gl.uniform2f(petal.at('at'), f.x + (CALM ? 0 : Math.sin(f.shake * 34) * f.shake * 26), f.y)
      gl.uniform2f(petal.at('tilt'), f.tx.x, f.ty.x)
      gl.uniform1f(petal.at('R'), f.r)
      gl.uniform1f(petal.at('open'), Math.max(0, f.open.x))
      gl.uniform1f(petal.at('wilt'), f.wilt.x)
      gl.uniform1f(petal.at('deep'), f.deep)
      gl.uniform4fv(petal.at('pulse'), f.pulses)
      gl.uniform3f(petal.at('point'), (px - f.x) / f.r, (f.y - py) / f.r, f.near.x)
      gl.uniform3fv(petal.at('W'), f.colors)
      gl.drawElementsInstanced(gl.TRIANGLES, index.length, gl.UNSIGNED_SHORT, 0, petals.length / 8)
    }
    for (let i = falling.length; i--; ) {
      const p = falling[i]!
      p.age += dt
      p.vx += (-p.vx * 1.1 + Math.sin(p.age * 2 + p.phase) * 60) * dt
      p.vy += (150 - p.vy * 1.5) * dt
      p.x += p.vx * dt
      p.y += p.vy * dt
      p.a += p.va * dt
      p.b += p.vb * dt
      p.c += Math.sin(p.age + p.phase) * dt
      if (p.y > garden.h + 60 || p.age > 14) falling.splice(i, 1)
    }
    if (falling.length) {
      falling.forEach((p, i) => looseData.set([p.x, p.y, p.size * Math.min(1, p.age * 5), p.c, p.a, p.b, 0, p.color], i * 8))
      common(loose)
      gl.uniform1f(loose.at('deep'), 0.7)
      gl.clear(gl.DEPTH_BUFFER_BIT)
      gl.bindBuffer(gl.ARRAY_BUFFER, looseLayout.items)
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, looseData.subarray(0, falling.length * 8))
      gl.bindVertexArray(looseLayout.vao)
      gl.drawElementsInstanced(gl.TRIANGLES, index.length, gl.UNSIGNED_SHORT, 0, falling.length)
    }
    gl.bindVertexArray(null)
  }
  return garden
}
