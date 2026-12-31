import { Bot, ImageOff, PackageCheck, ReceiptText, TicketPercent, Truck } from 'lucide-react'
import { type ReactNode, use, useState } from 'react'
import type { CardProduct } from '@/api/types/CardProduct'
import type { ShopCard } from '@/api/types/ShopCard'
import { angka, rp } from '@/lib/format'
import { cx } from '@/ui'
import { View } from './Viewer'

const ORDER: Record<string, string> = { unpaid: 'Belum dibayar', paid: 'Sudah dibayar', packed: 'Dikemas', shipped: 'Dikirim', delivered: 'Sampai', completed: 'Selesai', cancelled: 'Dibatalkan', refund: 'Dana dikembalikan' }

/** Gambar dari server Shopee, TikTok, atau SendWia. Diambil hanya saat terlihat, dan sebagian alamatnya kedaluwarsa. `open`: bisa dibuka memenuhi layar, dengan `caption` di bawahnya. */
export function Picture({ src, alt, className, open, caption }: { src: string; alt: string; className: string; open?: boolean; caption?: string }) {
  const view = use(View)
  const [lost, setLost] = useState(false)
  if (!src || lost)
    return (
      <span className={cx('grid place-content-center justify-items-center gap-1 bg-(--softer) p-2 text-center text-[11.5px]', className, open && 'h-24 w-44')} style={{ color: '#96707f' }}>
        <ImageOff size={18} aria-hidden />
        {open && 'Foto tidak bisa dibuka lagi'}
      </span>
    )
  const img = <img src={src} alt={alt} loading="lazy" decoding="async" referrerPolicy="no-referrer" onError={() => setLost(true)} className={className} />
  return open ? (
    <button type="button" data-photo={src} data-caption={caption} aria-label="Perbesar foto" onClick={(e) => view(e.currentTarget)} className="block w-fit cursor-zoom-in">
      {img}
    </button>
  ) : (
    img
  )
}
/** Shopee menyediakan versi kecil dari foto produk yang sama. */
const small = (url: string) => (/susercontent\.com|cf\.shopee\./.test(url) && !/_tn(\.|$)/.test(url) ? `${url}_tn` : url)

export function Row({ icon, title, children }: { icon: ReactNode; title: ReactNode; children?: ReactNode }) {
  return (
    <div className={cx('flex gap-2.5', !children && 'items-center')}>
      <span className="mt-0.5 grid size-9 shrink-0 place-items-center rounded-lg bg-(--softer) text-brand-ink">{icon}</span>
      <div className="min-w-0">
        <p className="font-semibold [overflow-wrap:anywhere]">{title}</p>
        {children && <div className="text-[13px] text-muted">{children}</div>}
      </div>
    </div>
  )
}

function Product({ p }: { p: CardProduct }) {
  const facts = [p.variant && `Varian ${p.variant}`, p.price != null && rp(p.price), p.stock != null && (p.stock > 0 ? `stok ${angka(p.stock)}` : 'habis')].filter(Boolean)
  const body = (
    <>
      <Picture src={small(p.image)} alt="" className="size-14 shrink-0 rounded-lg object-cover" />
      <span className="min-w-0">
        <span className="line-clamp-2 text-[13.5px] font-semibold leading-snug">{p.name || 'Produk yang tidak lagi dijual'}</span>
        <span className={cx('num mt-0.5 block text-[12.5px]', p.stock === 0 ? 'text-bad' : 'text-muted')}>{facts.join(', ')}</span>
      </span>
    </>
  )
  return p.url ? (
    <a href={p.url} target="_blank" rel="noopener noreferrer" className="flex items-center gap-3 hover:underline">
      {body}
    </a>
  ) : (
    <div className="flex items-center gap-3">{body}</div>
  )
}

function Robot({ card }: { card: ShopCard }) {
  const [all, setAll] = useState(false)
  const talk = card.talk ?? []
  const shown = all ? talk : talk.slice(-4)
  return (
    <div className="grid gap-2">
      <p className="flex items-center gap-1.5 text-[12.5px] font-semibold text-muted">
        <Bot size={15} aria-hidden /> Obrolan pembeli dengan robot Shopee
      </p>
      {card.text && <p className="text-[13.5px]">{card.text}</p>}
      {shown.length < talk.length && (
        <button type="button" className="link w-fit text-[12.5px] font-semibold" onClick={() => setAll(true)}>
          Lihat {talk.length - shown.length} pesan sebelumnya
        </button>
      )}
      <ul className="grid gap-1.5 border-l-2 pl-3">
        {shown.map((l, i) => (
          <li key={i} className="text-[13.5px]">
            <b className={cx('text-[12px]', l.robot ? 'text-muted' : 'text-brand-ink')}>{l.robot ? 'Robot' : 'Pembeli'}</b>
            {l.product ? (
              <div className="mt-1">
                <Product p={l.product} />
              </div>
            ) : l.photo ? (
              <Picture open src={l.photo} alt="Foto dari pembeli" className="mt-1 max-h-40 rounded-lg" />
            ) : <p className={cx('whitespace-pre-line [overflow-wrap:anywhere]', l.robot && 'text-muted')}>{l.text.replace(/^\[(.*)\]$/, '$1')}</p>}
          </li>
        ))}
      </ul>
    </div>
  )
}

/** Isi pesan khusus. null: tampilkan tulisannya saja. */
export function cardBody(card: ShopCard, seen: string | null): ReactNode {
  switch (card.kind) {
    case 'photo':
      return (
        <div className="grid gap-1.5">
          <Picture open src={card.url ?? ''} caption={card.text ?? undefined} alt={seen ?? 'Foto di chat'} className="max-h-72 rounded-lg" />
          {card.text && <p className="whitespace-pre-line [overflow-wrap:anywhere]">{card.text}</p>}
          {seen && <p className="max-w-80 text-[12.5px] text-muted">{seen.replace(/^\[Foto ([^:]*): /, 'Dibaca AI ($1): ').replace(/\]$/, '')}</p>}
        </div>
      )
    case 'video':
      return card.url ? <video src={card.url} poster={card.cover || undefined} controls preload="none" className="max-h-72 w-64 max-w-full rounded-lg bg-(--softer)" /> : null
    case 'sticker':
      return card.url ? <Picture src={card.url} alt="Stiker" className="size-24 object-contain" /> : null
    case 'products':
      return card.products?.length ? (
        <div className="grid min-w-56 gap-2.5">
          {card.text && <p className="text-[12.5px] font-semibold text-muted">{card.text}</p>}
          {card.products.map((p, i) => (
            <Product key={i} p={p} />
          ))}
        </div>
      ) : null
    case 'order':
      return (
        <Row icon={<ReceiptText size={18} />} title={<>Pesanan {card.code}</>}>
          {card.order ? (
            <>
              <p className="num">{[ORDER[card.order.status] ?? card.order.status, rp(card.order.total)].filter(Boolean).join(', ')}</p>
              <p className="line-clamp-2">{card.order.summary}</p>
            </>
          ) : (
            'Belum tercatat di CRM'
          )}
        </Row>
      )
    case 'voucher':
      return (
        <Row icon={<TicketPercent size={18} />} title="Voucher toko">
          {card.code && `Kode ${card.code}`}
        </Row>
      )
    case 'parcel':
      return (
        <Row icon={<Truck size={18} />} title="Info pengiriman">
          Pesanan {card.code}
        </Row>
      )
    case 'robot':
      return card.talk?.length ? <Robot card={card} /> : null
    default:
      return null
  }
}

/** Pemberitahuan: bukan tulisan siapa pun, jadi tampil di tengah tanpa gelembung. */
export function noteText(text: string, card: ShopCard | null): string | null {
  if (card?.kind === 'note') return card.text ?? ''
  if (card?.kind === 'robot' && !card.talk?.length) return 'Pembeli disambungkan dari robot Shopee'
  if (!card && text.startsWith('[Pesan khusus')) return text.includes('TikTok') ? 'Kartu otomatis TikTok, isinya hanya ada di Seller Center' : 'Kartu Shopee, isinya hanya ada di Seller Centre'
  return null
}
export function Note({ icon: Icon = PackageCheck, children }: { icon?: typeof PackageCheck; children: ReactNode }) {
  return (
    <p className="flex max-w-full items-center gap-1.5 justify-self-center px-3 text-center text-[12.5px] text-muted">
      <Icon size={14} className="shrink-0" aria-hidden /> {children}
    </p>
  )
}
