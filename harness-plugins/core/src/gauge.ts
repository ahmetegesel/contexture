/**
 * The fullness gauge: the usable window, the reserve, and the line.
 *
 * usable = 95 percent of the model window, floored; reserve = the larger of 5
 * percent of usable, rounded, or 10240 tokens; the line is usable less reserve.
 * A configured line, in tokens or as a share of the window, lowers the line and
 * never raises it; the lower of the two wins, which is how a test reaches its
 * rounds early without changing the arithmetic the product uses.
 */

export interface Gauge {
  window: number
  usable: number
  reserve: number
  line: number
  configured: number | null
  percent: number | null
  effective: number
}

export function gauge(window: number, configured?: number, percent?: number): Gauge {
  const usable = Math.floor(window * 0.95)
  const reserve = Math.max(Math.round(usable * 0.05), 10240)
  const line = usable - reserve
  const fromTokens = configured !== undefined && configured > 0 ? configured : null
  const fromPercent = percent !== undefined && percent > 0 ? Math.floor((window * percent) / 100) : null
  const picked = [fromTokens, fromPercent].reduce<number | null>(
    (low, value) => (value === null ? low : low === null || value < low ? value : low),
    null,
  )
  const clipped = picked === null ? null : Math.min(picked, line)
  const percentLine = fromPercent === null ? null : Math.min(fromPercent, line)
  return { window, usable, reserve, line, configured: clipped, percent: percentLine, effective: clipped ?? line }
}

export interface Buckets {
  input: number
  output: number
  reasoning: number
  cache: { read: number; write: number }
}

export const fullness = (tokens: Buckets): number =>
  tokens.input + tokens.output + tokens.reasoning + tokens.cache.read + tokens.cache.write
