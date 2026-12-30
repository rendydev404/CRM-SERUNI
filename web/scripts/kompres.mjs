// Salinan .br dan .gz untuk semua berkas teks di dist, supaya server tidak mengompres di tiap permintaan.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { extname, join } from 'node:path'
import { brotliCompressSync, gzipSync } from 'node:zlib'
let js = 0
for (const f of readdirSync('dist', { recursive: true })) {
  if (!['.js', '.css', '.html', '.svg'].includes(extname(f))) continue
  const raw = readFileSync(join('dist', f)), gz = gzipSync(raw, { level: 9 })
  writeFileSync(join('dist', `${f}.gz`), gz)
  writeFileSync(join('dist', `${f}.br`), brotliCompressSync(raw))
  if (f.endsWith('.js')) js += gz.length
}
console.log(`JS total ${(js / 1024).toFixed(0)} KB gzip`)
