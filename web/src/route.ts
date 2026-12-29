import type { Rack } from './station'
export type Point = { x: number; z: number }
export const desk = { x: 0, z: 5 }
export function position(n: number) {
  const i = n % 6
  return { x: (i - 2.5) * 2.16 + (i < 3 ? -0.66 : 0.66), z: 3.2 - Math.floor(n / 6) * 1.7 }
}
export function walkable(p: Point, blocks: Point[]) {
  return (
    Math.abs(p.x) <= 7.42 &&
    Math.abs(p.z) <= 5.76 &&
    !(p.z > 4.42 && ((p.x < -0.98 && p.x > -5.2) || (p.x > 1.5 && p.x < 5.9))) &&
    !blocks.some((b) => Math.abs(b.x - p.x) < 1.12 && Math.abs(b.z - p.z) < 0.57)
  )
}
// A* on a 20 cm occupancy grid. Grid coordinates are relative to the centre of the floor.
export function route(racks: Rack[], codes: string[]) {
  const map = new Map(racks.filter((r) => r.position !== null).map((r) => [r.code, position(r.position!)]))
  const blocks = Array.from(map.values())
  const point = (key: number) => ({ x: ((key % 100) - 50) / 5, z: (Math.floor(key / 100) - 40) / 5 })
  const key = (p: Point) => (Math.round(p.z * 5) + 40) * 100 + Math.round(p.x * 5) + 50
  const occupied = new Set<number>()
  for (let x = -37; x <= 37; x++)
    for (let z = -28; z <= 28; z++) {
      const p = { x: x / 5, z: z / 5 }
      if (!walkable(p, blocks)) occupied.add(key(p))
    }
  function find(from: number, to: number) {
    const target = point(to)
    const cost = new Map([[from, 0]]),
      prev = new Map<number, number>(),
      open = new Map([[from, 0]])
    while (open.size) {
      let current = 0,
        best = Infinity
      for (const [n, score] of open)
        if (score < best) {
          current = n
          best = score
        }
      if (current === to) {
        const path = [to]
        while (path[0] !== from) path.unshift(prev.get(path[0])!)
        return path
      }
      open.delete(current)
      for (const n of [current + 1, current - 1, current + 100, current - 100]) {
        const p = point(n),
          g = cost.get(current)! + 1
        if (Math.abs(p.x) > 7.4 || Math.abs(p.z) > 5.6 || occupied.has(n) || g >= (cost.get(n) ?? Infinity))
          continue
        cost.set(n, g)
        prev.set(n, current)
        open.set(n, g + Math.round(5 * (Math.abs(target.x - p.x) + Math.abs(target.z - p.z))))
      }
    }
    return []
  }
  // On larger lists a single breadth-first pass per source amortizes all pairwise queries.
  const unique = [...new Set(codes)]
  const graph = new Map<number, Int32Array>()
  function shortest(a: number, b: number) {
    if (unique.length < 5) return find(a, b)
    let prev = graph.get(a)
    if (!prev) {
      prev = new Int32Array(8000).fill(-1)
      const queue = [a]
      prev[a] = a
      for (let i = 0; i < queue.length; i++) {
        const v = queue[i]
        for (const n of [v + 1, v - 1, v + 100, v - 100]) {
          if (
            prev[n] !== -1 ||
            occupied.has(n) ||
            Math.abs((n % 100) - 50) > 37 ||
            Math.abs(Math.floor(n / 100) - 40) > 28
          )
            continue
          prev[n] = v
          queue.push(n)
        }
      }
      graph.set(a, prev)
    }
    if (prev[b] === -1) return []
    const path = [b]
    while (b !== a) {
      b = prev[b]
      path.push(b)
    }
    return path.reverse()
  }
  const stops = [key(desk)],
    names = ['']
  const excluded: string[] = []
  for (const code of unique) {
    const p = map.get(code)
    const target = p ? key({ x: p.x, z: p.z + 0.8 }) : -1
    if (!p || !shortest(stops[0], target).length) {
      excluded.push(code)
      continue
    }
    stops.push(target)
    names.push(code)
  }
  const n = stops.length - 1
  const paths = stops.map((a) => stops.map((b) => shortest(a, b)))
  const dist = (i: number, j: number) => paths[i][j].length - 1
  const length = (tour: number[]) => tour.reduce((d, j, i) => d + dist(tour[i - 1] ?? 0, j), 0)
  const remaining = new Set(stops.map((_, i) => i).slice(1))
  const baseline: number[] = []
  while (remaining.size) {
    const from = baseline.at(-1) ?? 0
    const closest = [...remaining].reduce((a, b) => (dist(from, a) <= dist(from, b) ? a : b))
    baseline.push(closest)
    remaining.delete(closest)
  }
  let best = baseline.slice()
  if (n > 1 && n <= 12) {
    // Held-Karp for an open path (end at last rack), starting at the service desk.
    const memo = new Int32Array((1 << n) * (n + 1)).fill(-1)
    const solve = (from: number, mask: number): number => {
      if (!mask) return 0
      const k = mask * (n + 1) + from
      if (memo[k] >= 0) return memo[k]
      let min = Infinity
      for (let j = 1; j <= n; j++) {
        const bit = 1 << (j - 1)
        if (mask & bit) min = Math.min(min, dist(from, j) + solve(j, mask ^ bit))
      }
      return (memo[k] = min)
    }
    let mask = (1 << n) - 1,
      from = 0
    best = []
    while (mask) {
      const min = solve(from, mask)
      for (let j = 1; j <= n; j++) {
        const bit = 1 << (j - 1)
        if (mask & bit && dist(from, j) + solve(j, mask ^ bit) === min) {
          best.push(j)
          mask ^= bit
          from = j
          break
        }
      }
    }
  } else if (n > 12) {
    // 2-opt only accepts strictly shorter tours.
    let improved = true
    while (improved) {
      improved = false
      for (let i = 0; i < n - 1; i++)
        for (let j = i + 1; j < n; j++) {
          const a = best[i - 1] ?? 0,
            b = best[i],
            c = best[j],
            d = best[j + 1]
          if (dist(a, c) + (d ? dist(b, d) : 0) < dist(a, b) + (d ? dist(c, d) : 0)) {
            best.splice(i, j - i + 1, ...best.slice(i, j + 1).reverse())
            improved = true
          }
        }
    }
  }
  const points = [desk]
  best.forEach((j, i) => points.push(...paths[best[i - 1] ?? 0][j].slice(1).map(point)))
  return {
    points,
    order: best.map((i) => names[i]),
    excluded,
    meters: length(best) / 5,
    before: length(baseline) / 5,
  }
}
