import { expect, test } from 'vitest'
import { niceMax } from './chart'
import { countVars, fill, sample } from './template'

test('penanda template', () => {
  expect(countVars('Halo {{1}}, {{ 2 }} ya {{1}}')).toBe(2)
  expect(countVars('Halo')).toBe(0)
  for (const bad of ['{{2}}', '{{nama}}', '{{1}} {{3}}']) expect(countVars(bad)).toBeNull()
  expect(fill('Halo {{1}} {{ 2 }}', ['Sari'])).toBe('Halo Sari {{ 2 }}')
  expect(sample('Halo {{1}}, pesanan {{2}}', ['nama', ''])).toBe('Halo Sari, pesanan {{2}}')
})
test('batas sumbu grafik', () => {
  expect([0, 7, 130, 2_100_000].map(niceMax)).toEqual([1, 8, 160, 2_400_000])
})
