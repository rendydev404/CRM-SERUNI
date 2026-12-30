import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { api } from '@/api/client'
import type { Me } from '@/api/types/Me'
import { Flower } from '@/brand/Flower'
import { SeruniLogo } from '@/brand/Logo'
import { CALM } from './login/motion'
import { PetalEye } from './login/PetalEye'
import { createScene, type Look, type Scene } from './login/scene'
import './login/login.css'

const KEY = 'tampilan-masuk'
const LOOKS: { id: Look; name: string; icon: React.ReactNode }[] = [
  {
    id: 'mekar',
    name: 'Mekar',
    icon: Array.from({ length: 8 }, (_, i) => <path key={i} d="M12 12C9.2 8 9.6 3.6 12 1.4C14.4 3.6 14.8 8 12 12Z" fill={i % 2 ? '#e987a9' : '#b04f76'} transform={`rotate(${i * 45} 12 12)`} />),
  },
  {
    id: 'tangkai',
    name: 'Tangkai',
    icon: (
      <>
        <path d="M12 23C12 18 12.5 14 12 9M12 20C15.5 20 18.5 18 19 14.500C15.5 14.5 12.5 16.5 12 20Z" fill="#6c9264" stroke="#6c9264" strokeWidth="1.6" strokeLinecap="round" />
        {Array.from({ length: 7 }, (_, i) => (
          <path key={i} d="M12 8C10.2 5.5 10.5 2.5 12 1C13.5 2.5 13.8 5.5 12 8Z" fill="#d9779b" transform={`rotate(${(i * 360) / 7} 12 8)`} />
        ))}
        <circle cx="12" cy="8" r="1.8" fill="#fbe0e8" />
      </>
    ),
  },
]
const saved = (): Look => {
  try {
    return localStorage.getItem(KEY) === 'tangkai' ? 'tangkai' : 'mekar'
  } catch {
    return 'mekar'
  }
}

/** Layar masuk dengan bunga seruni 3D yang menanggapi isian. Tampilannya bisa ditukar dan pilihannya diingat di perangkat ini. */
export default function Login() {
  const client = useQueryClient()
  const root = useRef<HTMLElement>(null)
  const scene = useRef<Scene | null>(null)
  const [look, setLook] = useState<Look>(saved)
  const [flat, setFlat] = useState(false)
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [show, setShow] = useState(false)
  const login = useMutation({
    mutationFn: () => api.post<Me>('/auth/login', { email, password }),
    onMutate: () => scene.current?.busy(),
    onError: () => scene.current?.failed(),
    // Bunga mekar penuh sebentar sebelum aplikasi terbuka.
    onSuccess: (me) => {
      scene.current?.done()
      setTimeout(() => client.setQueryData(['me'], me), scene.current && !CALM ? 450 : 0)
    },
  })
  useEffect(() => {
    // Formulir digambar lebih dulu; bunganya menyusul sesudah itu.
    let timer = 0
    const frame = requestAnimationFrame(() => {
      timer = window.setTimeout(() => {
        const el = root.current
        if (!el) return
        scene.current = createScene(el, el.dataset.look === 'tangkai' ? 'tangkai' : 'mekar', () => setFlat(true))
        setFlat(!scene.current)
      })
    })
    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(timer)
      scene.current?.destroy()
      scene.current = null
    }
  }, [])
  const change = (next: Look) => {
    setLook(next)
    scene.current?.setLook(next)
    try {
      localStorage.setItem(KEY, next)
    } catch {
      // Penyimpanan diblokir: pilihan berlaku sampai halaman ditutup.
    }
  }
  const typed = (field: 'email' | 'password', value: string) => {
    ;(field === 'email' ? setEmail : setPassword)(value)
    if (login.isError) login.reset()
    scene.current?.typed(field)
  }
  const locked = login.isPending || login.isSuccess
  return (
    <main ref={root} className="lg" data-look={look}>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (!locked) login.mutate()
        }}
      >
        <div className="lg-brand">
          <SeruniLogo />
          <span>CRM</span>
        </div>
        <h1>Masuk ke CRM</h1>
        <p className="lg-note">Pakai email dan kata sandi akun CRM Anda.</p>
        <div>
          <label htmlFor="lg-email">Email</label>
          <div className="lg-box">
            <input id="lg-email" name="email" type="email" required autoFocus autoComplete="username" className="lg-input" value={email} onChange={(e) => typed('email', e.target.value)} />
          </div>
        </div>
        <div>
          <label htmlFor="lg-password">Kata sandi</label>
          <div className="lg-box">
            <input id="lg-password" name="password" type={show ? 'text' : 'password'} required autoComplete="current-password" autoCapitalize="none" spellCheck={false} className="lg-input" value={password} onChange={(e) => typed('password', e.target.value)} />
            <PetalEye
              open={show}
              onToggle={() => {
                setShow(!show)
                scene.current?.peek(!show)
              }}
            />
          </div>
        </div>
        {login.isError && (
          <p role="alert" className="lg-error">
            {login.error.message}
          </p>
        )}
        <button type="submit" className="lg-submit" aria-busy={login.isPending}>
          {login.isPending ? 'Memeriksa…' : login.isSuccess ? 'Selamat datang' : 'Masuk'}
        </button>
      </form>
      <fieldset className="lg-looks" aria-label="Tampilan halaman masuk">
        {LOOKS.map((l) => (
          <label key={l.id} title={`Tampilan ${l.name}`}>
            <input type="radio" name="look" value={l.id} checked={look === l.id} onChange={() => change(l.id)} />
            <svg viewBox="0 0 24 24" aria-hidden="true">
              {l.icon}
            </svg>
            <span>{l.name}</span>
          </label>
        ))}
      </fieldset>
      {flat ? (
        <Flower className="lg-flat" />
      ) : (
        <>
          <svg className="lg-stems" aria-hidden="true">
            <defs>
              <linearGradient id="lg-leaf" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stopColor="#7fa277" />
                <stop offset=".5" stopColor="#5b8054" />
                <stop offset=".52" stopColor="#456740" />
                <stop offset="1" stopColor="#55794e" />
              </linearGradient>
            </defs>
          </svg>
          <canvas aria-hidden="true" />
          <svg className="lg-moth" viewBox="-27 -23 54 46" aria-hidden="true">
            {[1, -1].map((side) => (
              <g key={side} transform={`scale(${side} 1)`}>
                <g data-wing="">
                  <path d="M1 0C5 -18 20 -24 25 -16C28 -8 16 1 1 0Z" fill="#a5426a" />
                  <path d="M1 0C12 0 20 5 17 13C13 20 3 14 1 0Z" fill="#e58ba6" />
                  <circle cx="18" cy="-13" r="2.6" fill="#fff" />
                  <circle cx="12" cy="9" r="1.9" fill="#fff" />
                </g>
              </g>
            ))}
            <path d="M0 -9C2 -5 2 8 0 12C-2 8 -2 -5 0 -9ZM0 -8L-4 -15M0 -8L4 -15" fill="#2f2028" stroke="#2f2028" strokeWidth="1.2" strokeLinecap="round" />
          </svg>
        </>
      )}
    </main>
  )
}
