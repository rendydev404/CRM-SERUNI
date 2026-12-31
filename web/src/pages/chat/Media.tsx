import { Contact, FileText, MapPin, Pause, Pencil, Play, ShoppingBag, SmilePlus } from 'lucide-react'
import { type ReactNode, useRef, useState } from 'react'
import type { ChatMessage } from '@/api/types/ChatMessage'
import type { WaMedia } from '@/api/types/WaMedia'
import { Note, Picture, Row } from './Card'

const clock = (s: number) => (Number.isFinite(s) ? `${Math.floor(s / 60)}.${String(Math.floor(s % 60)).padStart(2, '0')}` : '')

/** Pemutar pesan suara. Lamanya baru diketahui setelah awal berkasnya terbaca. */
function Voice({ src }: { src: string }) {
  const ref = useRef<HTMLAudioElement>(null)
  const [playing, setPlaying] = useState(false)
  const [at, setAt] = useState(0)
  const [length, setLength] = useState(NaN)
  const [lost, setLost] = useState(false)
  if (lost) return <p className="text-[13px] text-muted">Pesan suara tidak bisa diputar lagi.</p>
  const part = Number.isFinite(length) && length > 0 ? (at / length) * 100 : 0
  return (
    <div className="flex w-60 max-w-full items-center gap-3">
      <audio ref={ref} src={src} preload="metadata" onLoadedMetadata={(e) => setLength(e.currentTarget.duration)} onDurationChange={(e) => setLength(e.currentTarget.duration)} onTimeUpdate={(e) => setAt(e.currentTarget.currentTime)} onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)} onEnded={() => setAt(0)} onError={() => setLost(true)} />
      <button type="button" aria-label={playing ? 'Jeda pesan suara' : 'Putar pesan suara'} onClick={() => (playing ? ref.current?.pause() : void ref.current?.play().catch(() => setLost(true)))} className="grid size-10 shrink-0 place-items-center rounded-full bg-brand text-(--on-brand) transition-[scale] active:scale-92">
        {playing ? <Pause size={17} fill="currentColor" /> : <Play size={17} fill="currentColor" className="ml-0.5" />}
      </button>
      <span className="min-w-0 flex-1">
        <input
          type="range"
          aria-label="Posisi pesan suara"
          min={0}
          max={100}
          step={0.5}
          value={part}
          disabled={!Number.isFinite(length)}
          onChange={(e) => {
            if (ref.current) ref.current.currentTime = (Number(e.target.value) / 100) * length
          }}
          className="voice"
          style={{ background: `linear-gradient(to right, var(--brand) ${part}%, color-mix(in srgb, var(--muted) 35%, transparent) ${part}%)` }}
        />
        <span className="num mt-1 block text-[11.5px] text-muted">{at > 0 ? clock(at) : clock(length) || 'Pesan suara'}</span>
      </span>
    </div>
  )
}

/** Reaksi dan suntingan: kejadian di chat, bukan pesan baru. Suntingan yang tulisannya diketahui tampil sebagai pesan. */
export function waNote(m: ChatMessage, name: string): ReactNode {
  const kind = m.media?.kind ?? (m.text === '[Reaction]' ? 'reaction' : m.text === '[Edit]' ? 'edit' : '')
  const who = m.by === 'customer' ? name : 'Admin'
  if (kind === 'reaction') return <Note icon={SmilePlus}>{m.media?.name ? `${who} memberi reaksi ${m.media.name}` : `${who} memberi reaksi`}</Note>
  if (kind === 'edit' && !m.media?.name) return <Note icon={Pencil}>{who} mengedit pesan sebelumnya</Note>
  return undefined
}

const link = (href: string, children: ReactNode) => (
  <a href={href} target="_blank" rel="noopener noreferrer" className="link">
    {children}
  </a>
)

/** Media di chat WhatsApp. `text`: tulisan yang menyertainya. */
export function mediaBody(m: WaMedia, text: string, words: (text: string) => ReactNode): ReactNode {
  const [top, tight] = ((): [ReactNode, boolean] => {
    switch (m.kind) {
      case 'photo':
        return [<Picture key="m" open src={m.url} caption={text.replace(/^↩ "[\s\S]*?"(\n|$)/, '')} alt={text || 'Foto di chat'} className="max-h-80 min-h-16 rounded-xl object-cover" />, true]
      case 'video':
        return [<video key="m" src={m.url} controls preload="metadata" className="max-h-80 w-72 max-w-full rounded-xl bg-(--softer)" />, true]
      case 'sticker':
        return [<Picture key="m" src={m.url} alt="Stiker" className="size-32 object-contain" />, true]
      case 'audio':
        return [<Voice key={m.url} src={m.url} />, false]
      case 'location':
        return [
          <Row key="m" icon={<MapPin size={18} />} title={m.name || 'Lokasi'}>
            {m.url && link(m.url, 'Buka di Google Maps')}
          </Row>,
          false,
        ]
      case 'order':
        return [
          <Row key="m" icon={<ShoppingBag size={18} />} title="Pesanan dari katalog WhatsApp">
            {m.name || 'Rinciannya ada di WhatsApp di HP admin'}
          </Row>,
          false,
        ]
      case 'edit':
        return [
          <div key="m">
            {words(m.name)}
            <p className="mt-0.5 flex items-center gap-1 text-[12px] text-muted">
              <Pencil size={11} aria-hidden /> Diedit
            </p>
          </div>,
          false,
        ]
      case 'contact':
        return [<Row key="m" icon={<Contact size={18} />} title={m.name || 'Kartu kontak'} />, false]
      default:
        return [
          <Row key="m" icon={<FileText size={18} />} title={m.name || 'Dokumen'}>
            {link(m.url, 'Buka berkas')}
          </Row>,
          false,
        ]
    }
  })()
  return (
    <div className={tight ? '-mx-[0.55rem] -mt-[0.2rem] grid gap-2' : 'grid gap-2'}>
      {top}
      {text && <div className={tight ? 'px-[0.55rem]' : undefined}>{words(text)}</div>}
    </div>
  )
}
