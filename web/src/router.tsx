import { createRootRoute, createRoute, createRouter, lazyRouteComponent } from '@tanstack/react-router'
import { Gate } from './app/Gate'
import { CHANNEL } from './lib/format'
import { ErrorBox, periodSearch, Skeleton } from './ui'

const root = createRootRoute({ component: Gate, notFoundComponent: () => <p className="py-10 text-muted">Halaman ini tidak ada. Pilih menu di samping.</p> })

const text = (v: unknown, max = 80) => (typeof v === 'string' && v !== '' ? v.slice(0, max) : typeof v === 'number' ? String(v) : undefined)
const one = <const T extends string>(v: unknown, of: readonly T[]) => (of.includes(v as T) ? (v as T) : undefined)
const CHANNELS = Object.keys(CHANNEL)
const page = (v: unknown) => (Number.isInteger(Number(v)) && Number(v) > 1 ? Number(v) : undefined)
const id = { parse: (p: { id: string }) => ({ id: Number(p.id) || 0 }), stringify: (p: { id: number }) => ({ id: String(p.id) }) }

type CustomerSearch = { segment?: 'aktif' | 'sapa' | 'hilang'; channel?: string; sort?: 'belanja' | 'sering'; q?: string; page?: number }
type WaSearch = { status?: 'scheduled' | 'sent' | 'read' | 'failed' | 'skipped'; q?: string; page?: number }

export const homeRoute = createRoute({ getParentRoute: () => root, path: '/', validateSearch: periodSearch, component: lazyRouteComponent(() => import('./pages/Home')) })
export const customersRoute = createRoute({
  getParentRoute: () => root,
  path: '/customer',
  validateSearch: (s: Record<string, unknown>): CustomerSearch => ({ segment: one(s.segment, ['aktif', 'sapa', 'hilang']), channel: one(s.channel, CHANNELS), sort: one(s.sort, ['belanja', 'sering']), q: text(s.q), page: page(s.page) }),
  component: lazyRouteComponent(() => import('./pages/Customers')),
})
export const customerRoute = createRoute({ getParentRoute: () => root, path: '/customer/$id', params: id, component: lazyRouteComponent(() => import('./pages/Customer')) })
export const usersRoute = createRoute({ getParentRoute: () => root, path: '/pengguna', component: lazyRouteComponent(() => import('./pages/Users')) })
export const profileRoute = createRoute({ getParentRoute: () => root, path: '/profil', component: lazyRouteComponent(() => import('./pages/Profile')) })

export const importRoute = createRoute({ getParentRoute: () => root, path: '/impor', component: lazyRouteComponent(() => import('./pages/Import')) })
export const importMapRoute = createRoute({ getParentRoute: () => root, path: '/impor/$token', component: lazyRouteComponent(() => import('./pages/ImportMap')) })
export const waRoute = createRoute({
  getParentRoute: () => root,
  path: '/whatsapp',
  validateSearch: (s: Record<string, unknown>): WaSearch => ({ status: one(s.status, ['scheduled', 'sent', 'read', 'failed', 'skipped']), q: text(s.q), page: page(s.page) }),
  component: lazyRouteComponent(() => import('./pages/WhatsApp')),
})
type ChatSearch = { /** Kosong = WhatsApp. */ ch?: 'shopee' | 'tiktok'; id?: number; q?: string; waiting?: true }
export const chatRoute = createRoute({
  getParentRoute: () => root,
  path: '/chat',
  validateSearch: (s: Record<string, unknown>): ChatSearch => ({ ch: one(s.ch, ['shopee', 'tiktok']), id: Number.isInteger(Number(s.id)) && Number(s.id) > 0 ? Number(s.id) : undefined, q: text(s.q), waiting: s.waiting === true || s.waiting === 'true' ? true : undefined }),
  component: lazyRouteComponent(() => import('./pages/Chat')),
})
type ContactSearch = { q?: string; rule?: 'default' | 'always' | 'never' }
export const contactsRoute = createRoute({
  getParentRoute: () => root,
  path: '/chat/kontak',
  validateSearch: (s: Record<string, unknown>): ContactSearch => ({ q: text(s.q), rule: one(s.rule, ['default', 'always', 'never']) }),
  component: lazyRouteComponent(() => import('./pages/Contacts')),
})
export const aiRoute = createRoute({ getParentRoute: () => root, path: '/chat/ai', component: lazyRouteComponent(() => import('./pages/AiKnowledge')) })
export const templatesRoute = createRoute({ getParentRoute: () => root, path: '/template', component: lazyRouteComponent(() => import('./pages/Templates')) })

const tree = root.addChildren([homeRoute, customersRoute, customerRoute, importRoute, importMapRoute, waRoute, chatRoute, contactsRoute, aiRoute, templatesRoute, usersRoute, profileRoute])

export const makeRouter = () =>
  createRouter({
    routeTree: tree,
    defaultPreload: 'intent',
    scrollRestoration: true,
    defaultPendingComponent: () => <Skeleton />,
    defaultErrorComponent: ({ error, reset }) => <ErrorBox error={error} retry={reset} />,
  })
