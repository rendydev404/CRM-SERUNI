import { Search as Icon } from 'lucide-react'
import { useEffect, useState } from 'react'
import { cx, Input } from '.'

/** Kotak cari yang menunggu 300 ms setelah ketikan terakhir. */
export function Search({ value, onChange, label, full }: { value?: string; onChange: (q: string | undefined) => void; label: string; full?: boolean }) {
  const [text, setText] = useState(value ?? '')
  // Hanya ikut berubah bila nilainya diganti dari luar: spasi yang sedang diketik tidak hilang.
  useEffect(() => setText((t) => (t.trim() === (value ?? '') ? t : (value ?? ''))), [value])
  useEffect(() => {
    const v = text.trim()
    if (v === (value ?? '')) return
    const t = setTimeout(() => onChange(v || undefined), 300)
    return () => clearTimeout(t)
  }, [text])
  return (
    <div className={cx('relative min-w-0 flex-1', !full && 'sm:w-64 sm:flex-none')}>
      <Icon size={16} className="pointer-events-none absolute top-3 left-3 text-muted" />
      <Input type="search" aria-label={label} placeholder={label} className="pl-9" value={text} onChange={(e) => setText(e.target.value)} />
    </div>
  )
}
