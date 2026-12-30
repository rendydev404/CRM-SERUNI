import { useState } from 'react'
import type { TrendPoint } from '@/api/types/TrendPoint'
import { niceMax } from '@/lib/chart'
import { CHANNEL, channelColor, rp, rpPendek, tglPendek } from '@/lib/format'

/** Grafik batang bertumpuk per sumber belanja, tanpa pustaka grafik. */
export function Bars({ data, channels, monthly }: { data: TrendPoint[]; channels: string[]; monthly: boolean }) {
  const [at, setAt] = useState<number | null>(null)
  const sum = (p: TrendPoint) => p.values.reduce((a, b) => a + b, 0)
  const top = niceMax(Math.max(...data.map(sum)))
  const step = Math.max(1, Math.ceil(data.length / 8))
  const d = at === null ? undefined : data[at]
  return (
    <figure className="px-4 pb-5 sm:px-5" aria-label={`Grafik nilai belanja per ${monthly ? 'bulan' : 'hari'}`}>
      <div className="grid grid-cols-[auto_1fr] gap-x-2.5">
        <div className="num flex h-56 flex-col justify-between text-right text-[11.5px] leading-none text-muted" aria-hidden>
          {[1, 0.75, 0.5, 0.25, 0].map((f) => (
            <span key={f}>{rpPendek(top * f)}</span>
          ))}
        </div>
        <div className="relative my-[5px]" onPointerLeave={() => setAt(null)}>
          {[0, 25, 50, 75, 100].map((y) => (
            <i key={y} className="absolute inset-x-0 border-t border-dashed" style={{ top: `${y}%` }} />
          ))}
          <div className="absolute inset-0 flex items-end">
            {data.map((p, i) => (
              <div key={p.at} className="flex h-full min-w-0 flex-1 items-end justify-center" onPointerEnter={() => setAt(i)} onPointerDown={() => setAt(i)}>
                <div className={`flex w-[68%] max-w-9 flex-col-reverse gap-px overflow-hidden rounded-t-[4px] ${at !== null && at !== i ? 'opacity-45' : ''}`} style={{ height: `${(sum(p) / top) * 100}%` }}>
                  {p.values.map((v, k) => v > 0 && <i key={channels[k]} className="block" style={{ flexGrow: v, background: channelColor(channels[k]!) }} />)}
                </div>
              </div>
            ))}
          </div>
          {d && (
            <div className="pointer-events-none absolute top-0 z-10 min-w-40 rounded-lg border bg-card px-3 py-2 text-[12.5px] shadow-lg" style={at! < data.length / 2 ? { left: `${((at! + 1) / data.length) * 100}%` } : { right: `${(1 - at! / data.length) * 100}%` }}>
              <strong className="num flex justify-between gap-4 whitespace-nowrap">
                {tglPendek(d.at, monthly)} <span>{rp(sum(d))}</span>
              </strong>
              {d.values.map(
                (v, k) =>
                  v > 0 && (
                    <span key={channels[k]} className="num flex items-center gap-2 whitespace-nowrap">
                      <i className="size-2 shrink-0 rounded-[2px]" style={{ background: channelColor(channels[k]!) }} />
                      <span className="mr-auto pr-2 text-muted">{CHANNEL[channels[k]!] ?? channels[k]}</span> {rp(v)}
                    </span>
                  ),
              )}
            </div>
          )}
        </div>
        <span />
        <div className="mt-2 flex h-4 text-[11.5px] text-muted" aria-hidden>
          {data.map((p, i) => (
            <span key={p.at} className="relative min-w-0 flex-1">
              {i % step === 0 && <span className={`absolute left-1/2 -translate-x-1/2 whitespace-nowrap ${(i / step) % 2 ? 'max-sm:hidden' : ''}`}>{tglPendek(p.at, monthly)}</span>}
            </span>
          ))}
        </div>
      </div>
      {/* Dibungkus div: sr-only pada <table> tidak memotong tingginya dan menambah ruang kosong di bawah halaman. */}
      <div className="sr-only">
        <table>
          <caption>Nilai belanja per {monthly ? 'bulan' : 'hari'}</caption>
          <thead>
            <tr>
              <th scope="col">Tanggal</th>
              {channels.map((c) => (
                <th key={c} scope="col">
                  {CHANNEL[c] ?? c}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {data.map((p) => (
              <tr key={p.at}>
                <th scope="row">{tglPendek(p.at, monthly)}</th>
                {p.values.map((v, k) => (
                  <td key={channels[k]}>{rp(v)}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </figure>
  )
}
