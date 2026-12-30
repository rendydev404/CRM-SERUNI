import { FileUp, Home, LayoutTemplate, type LucideIcon, MessageCircle, MessagesSquare, UserCog, Users } from 'lucide-react'

/** Semua halaman di menu. `short`: nama di menu bawah HP, yang tempatnya sempit. */
export const MENU: { to: string; label: string; short: string; icon: LucideIcon; admin?: boolean }[] = [
  { to: '/', label: 'Beranda', short: 'Beranda', icon: Home },
  { to: '/impor', label: 'Impor data customer', short: 'Impor data', icon: FileUp },
  { to: '/customer', label: 'Customer', short: 'Customer', icon: Users },
  { to: '/whatsapp', label: 'Otomasi WhatsApp', short: 'Otomasi', icon: MessageCircle },
  { to: '/chat', label: 'Chat', short: 'Chat', icon: MessagesSquare },
  { to: '/template', label: 'Template', short: 'Template', icon: LayoutTemplate },
  { to: '/pengguna', label: 'Pengguna', short: 'Pengguna', icon: UserCog, admin: true },
]
/** Jumlah di menu dan artinya, misalnya chat yang perlu dibalas. */
export type Badges = Record<string, [number, string] | undefined>
