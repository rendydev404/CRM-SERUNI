import { expect, test } from 'vitest'
import { niceMax } from './chart'
import { countVars, fill, pieces, sample } from './template'

test('penanda template', () => {
  expect(countVars('Halo {{1}}, {{ 2 }} ya {{1}}')).toBe(2)
  expect(countVars('Halo')).toBe(0)
  for (const bad of ['{{2}}', '{{nama}}', '{{1}} {{3}}']) expect(countVars(bad)).toBeNull()
  expect(fill('Halo {{1}} {{ 2 }}', ['Sari'])).toBe('Halo Sari {{ 2 }}')
  expect(sample('Halo {{1}}, pesanan {{2}}', ['nama', ''])).toBe('Halo Sari, pesanan {{2}}')
})
test('contoh pesan menandai data customer dan huruf tebal', () => {
  expect(pieces('Kak {{1}}, *{{2}}* siap. Balas *MAU* ya', ['nama', 'produk'])).toEqual([
    { text: 'Kak ', bold: false },
    { text: 'Sari', bold: false, field: 'Nama depan' },
    { text: ', ', bold: false },
    { text: 'Brightening Serum', bold: true, field: 'Barang terakhir' },
    { text: ' siap. Balas ', bold: false },
    { text: 'MAU', bold: true },
    { text: ' ya', bold: false },
  ])
  // Bintang yang bukan penanda tebal dibiarkan, dan penanda tanpa isi tetap terlihat.
  expect(pieces('5 * 3 * 2 {{1}}', [''])).toEqual([{ text: '5 * 3 * 2 ', bold: false }, { text: '{{1}}', bold: false, field: 'Belum dipilih' }])
})
test('batas sumbu grafik', () => {
  expect([0, 7, 130, 2_100_000].map(niceMax)).toEqual([1, 8, 160, 2_400_000])
})
