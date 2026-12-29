// Visit each destination exactly once. Index 0 is the origin and is never
// included in the result. The caller decides whether to draw a return leg.
export function optimalOrder(dist: number[][], roundTrip = false): number[] {
  const n = dist.length - 1
  if (n <= 0) return []
  if (n > 12) return Array.from({ length: n }, (_, i) => i + 1)
  const costs = new Float64Array((1 << n) * (n + 1)).fill(-1)
  const next = new Uint8Array(costs.length)
  function solve(from: number, mask: number): number {
    if (!mask) return roundTrip ? dist[from][0] : 0
    const key = mask * (n + 1) + from
    if (costs[key] >= 0) return costs[key]
    let best = Infinity
    for (let j = 1; j <= n; j++) {
      const bit = 1 << (j - 1)
      if (!(mask & bit)) continue
      const cost = dist[from][j] + solve(j, mask ^ bit)
      if (cost < best) {
        best = cost
        next[key] = j
      }
    }
    return (costs[key] = best)
  }
  let remaining = (1 << n) - 1
  if (!Number.isFinite(solve(0, remaining))) return []
  const order: number[] = []
  let current = 0
  while (remaining) {
    current = next[remaining * (n + 1) + current]
    order.push(current)
    remaining ^= 1 << (current - 1)
  }
  return order
}
