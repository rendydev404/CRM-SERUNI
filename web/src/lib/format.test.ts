import { expect, test } from 'vitest'
import { hariLalu, isoDate, rp, rpPendek, tgl, tglJam, tglPendek, waLink } from './format'

test('uang dan tanggal WIB', () => {
  expect(rp(1250000)).toBe('Rp 1.250.000')
  expect(rpPendek(1_250_000)).toBe('1,3 jt')
  expect(isoDate('2026-12-27T17:30:00Z')).toBe('2026-12-28')
  expect(tgl('2026-12-27T17:30:00Z')).toBe('28 Des 2026')
  expect(tglJam('2026-12-27T17:30:00Z')).toBe('28 Des 2026, 00.30')
  expect(tglPendek('2026-05-01', true)).toBe('Mei 26')
  expect(hariLalu(0)).toBe('Hari ini')
})
test('tautan WhatsApp', () => {
  for (const p of ['0812 3456 7890', '+62 812-3456-7890', '81234567890']) expect(waLink(p)).toBe('https://wa.me/6281234567890')
  expect(waLink('0812****90')).toBeNull()
  expect(waLink('0217654321')).toBeNull()
})
