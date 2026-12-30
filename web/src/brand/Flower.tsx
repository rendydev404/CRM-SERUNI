// Bunga seruni di layar masuk, sama dengan ERP: lapisan kelopak dari luar ke dalam, makin dalam makin terang.
const PETALS = [
  { count: 30, length: 196, width: 15, turn: 0, fill: '#5d2c42' },
  { count: 26, length: 162, width: 14, turn: 5, fill: '#7b3854' },
  { count: 22, length: 128, width: 13, turn: 2, fill: '#9c4767' },
  { count: 17, length: 94, width: 12, turn: 8, fill: '#bd6382' },
  { count: 12, length: 60, width: 10, turn: 3, fill: '#d98ca4' },
  { count: 7, length: 31, width: 8, turn: 12, fill: '#edb9c6' },
]
export const Flower = ({ className }: { className: string }) => (
  <svg viewBox="-200 -200 400 400" className={className} aria-hidden="true">
    {PETALS.map(({ count, length, width, turn, fill }) => {
      const [mid, tip] = [length * 0.5, length * 0.92]
      const petal = `M0 0C${-width} ${-mid} ${-width} ${-tip} 0 ${-length}C${width} ${-tip} ${width} ${-mid} 0 0Z`
      return (
        <g key={length} fill={fill} stroke="#2a1c24" strokeWidth="1.2">
          {Array.from({ length: count }, (_, i) => (
            <path key={i} d={petal} transform={`rotate(${((i * 360) / count + turn).toFixed(2)})`} />
          ))}
        </g>
      )
    })}
  </svg>
)
