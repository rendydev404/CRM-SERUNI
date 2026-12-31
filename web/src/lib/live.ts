import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useSyncExternalStore } from 'react'

/** Kunci data yang dimuat ulang untuk tiap topik dari server (src/live.rs). */
const TOPICS: Record<string, string[]> = { chat: ['chats', 'chat', 'chat-tabs', 'shop-chats', 'shop-chat', 'ai', 'home/now'], wa: ['wa', 'chats', 'chat', 'home/now'] }

let on = false
const listeners = new Set<() => void>()
function set(next: boolean) {
  if (next === on) return
  on = next
  for (const f of listeners) f()
}
const subscribe = (f: () => void) => {
  listeners.add(f)
  return () => listeners.delete(f)
}
/** true = kabar datang sendiri dari server, jadi bertanya berkala cukup sesekali sebagai cadangan. */
export const useLive = () => useSyncExternalStore(subscribe, () => on)

/** Satu sambungan untuk seluruh aplikasi. Ditutup selama tabnya tidak terlihat. */
export function useNews() {
  const client = useQueryClient()
  useEffect(() => {
    let source: EventSource | undefined
    let again: ReturnType<typeof setTimeout> | undefined
    let missed = false
    const refresh = (topic: string) => {
      const keys = TOPICS[topic] ?? Object.values(TOPICS).flat()
      void client.invalidateQueries({ predicate: (q) => keys.includes(q.queryKey[0] === 'home' ? q.queryKey.slice(0, 2).join('/') : String(q.queryKey[0])) })
    }
    const close = () => {
      clearTimeout(again)
      source?.close()
      source = undefined
      missed = true
      set(false)
    }
    const open = () => {
      if (source || document.hidden) return
      const s = new EventSource('/api/events')
      source = s
      s.onopen = () => {
        // Yang terjadi selama terputus belum terlihat.
        if (missed) refresh('all')
        missed = false
      }
      s.onmessage = (e: MessageEvent<string>) => (e.data === 'live' ? set(true) : refresh(e.data))
      s.onerror = () => {
        missed = true
        set(false)
        // Terputus sebentar disambung lagi oleh browser. Yang ditolak server tidak, jadi dicoba lagi di sini.
        if (s.readyState !== EventSource.CLOSED) return
        close()
        again = setTimeout(open, 15_000)
      }
    }
    const visible = () => (document.hidden ? close() : open())
    open()
    document.addEventListener('visibilitychange', visible)
    return () => {
      document.removeEventListener('visibilitychange', visible)
      close()
    }
  }, [client])
}
