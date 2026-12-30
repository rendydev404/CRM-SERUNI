/** Batas atas sumbu yang seperempatnya tetap angka bulat, karena garisnya ada di 25, 50, dan 75 persen. */
export const niceMax = (v: number) => {
  if (v <= 0) return 1
  const p = 10 ** Math.floor(Math.log10(v))
  return ([1, 1.2, 1.6, 2, 2.4, 3.2, 4, 6, 8, 10].find((m) => v <= m * p) ?? 10) * p
}
