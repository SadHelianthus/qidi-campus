import type { Point } from './deliveryRoute'
import { optimalOrder } from './walkingOrder.ts'

export const maxStops = 12
export const walkingMinutes = (meters: number) => Math.ceil(meters / 72)

interface Pickup {
  recipientId: number
  status: string
  blocked: boolean
  service: string | null
  siteId: number
}
export function pickupCounts(items: Pickup[], owner: number) {
  const counts = new Map<number, number>()
  for (const p of items) {
    if (p.recipientId !== owner || p.status !== 'stored' || p.blocked || p.service) continue
    counts.set(p.siteId, (counts.get(p.siteId) ?? 0) + 1)
  }
  return counts
}

// Landmarks refer to the centres of buildings, fields or water. Never draw a
// straight line from the middle of a building to a road or across the lake.
export function entrance(point: Point, roads: Point[][]): Point | null {
  let nearest: Point | null = null
  let best = Infinity
  for (const road of roads)
    for (const p of road) {
      const delta = Math.hypot(p[0] - point[0], p[1] - point[1])
      if (delta < best) {
        nearest = p
        best = delta
      }
    }
  return nearest
}

export interface Stop {
  id: number
  point: Point
}

export interface WalkingLeg {
  id: number | null
  points: Point[]
  meters: number
  cumulative: number
}

function meters(path: Point[]) {
  if (!path.length) return Infinity
  return path.reduce(
    (sum, [x, z], i) => (i ? sum + Math.hypot(path[i - 1][0] - x, path[i - 1][1] - z) : sum),
    0,
  )
}

export function walkingRoute(
  start: Point | null,
  selected: Stop[],
  roundTrip: boolean,
  shortest: boolean,
  roadBetween: (a: Point, b: Point) => Point[],
) {
  const legs: WalkingLeg[] = []
  const failed = { legs, blocked: true, meters: 0, saved: 0 }
  if (!start || selected.length > maxStops) return failed
  const nodes = [start, ...selected.map((s) => s.point)]
  const paths = nodes.map((a) => nodes.map((b) => roadBetween(a, b)))
  const distances = paths.map((row) => row.map(meters))
  const original = selected.map((_, i) => i + 1)
  const order = shortest ? optimalOrder(distances, roundTrip) : original.slice()
  if (order.length !== selected.length) return failed
  if (roundTrip && original.length) {
    original.push(0)
    order.push(0)
  }
  const walkingCost = (sequence: number[]) =>
    sequence.reduce((total, to, i) => total + distances[sequence[i - 1] ?? 0][to], 0)
  const baseline = walkingCost(original)
  if (!Number.isFinite(walkingCost(order))) return failed
  let total = 0
  for (const [i, to] of order.entries()) {
    const from = order[i - 1] ?? 0
    const length = distances[from][to]
    total += length
    legs.push({
      id: to ? selected[to - 1].id : null,
      points: paths[from][to],
      meters: length,
      cumulative: total,
    })
  }
  return {
    legs,
    blocked: false,
    meters: total,
    saved: Number.isFinite(baseline) ? Math.max(0, baseline - total) : 0,
  }
}
