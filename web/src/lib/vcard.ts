export type CardContact = { name: string; phone: string }

/** Teks quoted-printable (kontak dari HP Android lama) menjadi UTF-8. */
const decode = (v: string) => {
  const bytes: number[] = []
  for (let i = 0; i < v.length; i++) {
    const hex = v[i] === '=' ? /^[0-9A-F]{2}$/i.exec(v.slice(i + 1, i + 3))?.[0] : undefined
    if (hex) {
      bytes.push(parseInt(hex, 16))
      i += 2
    } else bytes.push(...new TextEncoder().encode(v[i]))
  }
  return new TextDecoder().decode(new Uint8Array(bytes))
}

/** Isi berkas kontak HP (.vcf). Satu orang dengan beberapa nomor menjadi beberapa baris; nomor kembar cukup sekali. */
export function readCards(text: string): CardContact[] {
  // Baris panjang dilipat: sambungannya diawali spasi, atau baris sebelumnya diakhiri "=" (quoted-printable).
  const lines = text.replace(/\r\n?/g, '\n').replace(/\n[ \t]/g, '').replace(/=\n/g, '').split('\n')
  const found = new Map<string, string>()
  let name = ''
  let phones: string[] = []
  for (const line of lines) {
    const at = line.indexOf(':')
    if (at < 0) continue
    const [key = '', ...options] = line.slice(0, at).toUpperCase().split(';')
    const field = key.replace(/^.*\./, '')
    const raw = line.slice(at + 1).trim()
    const value = (options.some((o) => o.includes('QUOTED-PRINTABLE')) ? decode(raw) : raw).replace(/\\([,;\\])/g, '$1').trim()
    if (field === 'BEGIN') [name, phones] = ['', []]
    else if (field === 'FN' && value) name = value
    else if (field === 'N' && !name) name = value.split(';').slice(0, 2).reverse().filter(Boolean).join(' ')
    else if (field === 'TEL') phones.push(value.replace(/^tel:/i, ''))
    else if (field === 'END') for (const p of phones) if (p.replace(/\D/g, '').length >= 9 && !found.has(p)) found.set(p, name)
  }
  return [...found].map(([phone, name]) => ({ phone, name }))
}
