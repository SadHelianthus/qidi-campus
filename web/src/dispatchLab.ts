// No network calls or inventory changes here. Both plans consume the same arrival batches.
export interface LabSite {
  id: number
  campus: string
  name: string
  capacity: number
  used: number
  incoming: number
  outgoing: number
  staff: number
  waiting: number
}
export interface Policy {
  maxMeters: number
  sameArea: boolean
  // No override means all carriers. An empty array closes this site to transfers.
  accepts: Record<number, string[]>
}
export interface Scenario {
  volume: number
  growth: number
  absence: number
  rain: boolean
  closed: number
  carrier: string
}
export interface Shipment {
  from: number
  to: number
  count: number
  meters: number
  carrier: string
}
export interface Load {
  id: number
  capacity: number
  used: number
  pending: number
  arrived: number
  processed: number
}
export interface Frame {
  loads: Load[]
  paths: Shipment[]
  pending: number
  processed: number
  arrived: number
  freight: number
  cost: number
  redistributed: number
  pressure: number
}
export type Distances = Map<string, number>
export const slots = 4
export const interval = 30
export const limit = 0.85
export const target = 0.78
type Inventory = Pick<LabSite, 'used' | 'incoming' | 'outgoing' | 'capacity'>
export const projected = (s: Inventory) => s.used + s.incoming - s.outgoing
export const overload = (s: Inventory) =>
  projected(s) >= limit * s.capacity ? Math.max(0, projected(s) - Math.floor(target * s.capacity)) : 0
export const allowedCarrier = (policy: Policy, site: number, carrier: string) =>
  !policy.accepts[site] || policy.accepts[site].includes(carrier)
export const routeKey = (from: number, to: number) => from + '-' + to
export const unitCost = (meters: number, rain: boolean) => 0.4 + (meters / 1000) * (rain ? 0.8 : 0.5)
export const extraFee = 3
const capacity = (s: LabSite) => Math.max(s.capacity, 1)

interface Edge {
  from: number
  to: number
  meters: number
  penalty: number
}
function routes(sites: LabSite[], distances: Distances, policy: Policy): Edge[] {
  const edges: Edge[] = []
  for (const a of sites) {
    for (const b of sites) {
      if (a.id === b.id || (policy.sameArea && a.campus !== b.campus) || policy.accepts[b.id]?.length === 0)
        continue
      const meters = distances.get(routeKey(a.id, b.id))
      // An unavailable road must never turn into a zero-distance route.
      if (meters == null || !Number.isFinite(meters) || meters <= 0 || meters > policy.maxMeters) continue
      // Penalties are expressed in equivalent metres, not extra route length.
      const penalty =
        meters +
        (a.campus === b.campus ? 0 : 250) +
        Math.min(20, b.waiting) * 20 +
        Math.min(1, projected(b) / capacity(b)) * 120
      edges.push({ from: a.id, to: b.id, meters, penalty })
    }
  }
  return edges.sort((a, b) => a.penalty - b.penalty || a.from - b.from || a.to - b.to)
}

function frame(rows: Load[], paths: Shipment[], rain: boolean): Frame {
  const loads = rows.map((r) => ({ ...r }))
  const pending = loads.reduce((sum, s) => sum + s.pending, 0)
  const arrived = loads.reduce((sum, s) => sum + s.arrived, 0)
  const freight = paths.reduce((sum, p) => sum + p.count * unitCost(p.meters, rain), 0)
  return {
    loads,
    paths: paths.map((p) => ({ ...p })),
    pending,
    arrived,
    processed: arrived - pending,
    freight,
    cost: pending * extraFee + freight,
    redistributed: paths.reduce((sum, p) => sum + p.count, 0),
    pressure: loads.filter((s) => s.used >= limit * s.capacity).length,
  }
}

function initial(sites: LabSite[]): Load[] {
  return sites.map((s) => ({
    id: s.id,
    capacity: s.capacity,
    used: projected(s),
    pending: 0,
    arrived: 0,
    processed: 0,
  }))
}

// Recommendations only move real, eligible stock. Do not spend space that
// will become free only after an unrelated outbound transfer is accepted.
export function recommend(
  sites: LabSite[],
  eligible: Record<number, { carrier: string; quantity?: number }[]>,
  distances: Distances,
  policy: Policy,
) {
  const rows = initial(sites)
  const room = new Map(
    sites.map((s) => [s.id, Math.max(0, Math.floor(target * s.capacity) - s.used - s.incoming)]),
  )
  const need = new Map(sites.map((s) => [s.id, overload(s)]))
  const stock = new Map<number, Map<string, number>>()
  for (const s of sites) {
    const counts = new Map<string, number>()
    for (const p of eligible[s.id] ?? [])
      counts.set(p.carrier, (counts.get(p.carrier) ?? 0) + (p.quantity ?? 1))
    stock.set(s.id, counts)
  }
  const paths: Shipment[] = []
  const before = frame(rows, [], false)
  for (const { from, to, meters } of routes(sites, distances, policy)) {
    if (!need.get(from) || !room.get(to)) continue
    const counts = stock.get(from)!
    for (const [carrier, quantity] of counts) {
      if (!quantity || !allowedCarrier(policy, to, carrier)) continue
      const count = Math.min(quantity, need.get(from)!, room.get(to)!)
      if (!count) break
      paths.push({ from, to, meters, carrier, count })
      counts.set(carrier, quantity - count)
      need.set(from, need.get(from)! - count)
      room.set(to, room.get(to)! - count)
      rows.find((s) => s.id === from)!.used -= count
      rows.find((s) => s.id === to)!.used += count
    }
  }
  return {
    before,
    after: frame(rows, paths, false),
    unmatched: [...need.values()].reduce((a, b) => a + b, 0),
  }
}

// Largest remainders preserve the exact campus-wide number of arrivals.
export function arrivals(sites: LabSite[], volume: number, growth: number) {
  const total = Math.round(volume * (1 + growth / 100))
  const weight = sites.reduce((n, s) => n + Math.sqrt(capacity(s)), 0)
  const parts = sites.map((s) => (total * Math.sqrt(capacity(s))) / weight)
  const counts = parts.map(Math.floor)
  const remainder = total - counts.reduce((a, b) => a + b, 0)
  const order = parts.map((v, i) => ({ i, f: v - counts[i] })).sort((a, b) => b.f - a.f || a.i - b.i)
  for (const { i } of order.slice(0, remainder)) counts[i]++
  return counts
}
export function throughput(s: LabSite, scenario: Scenario) {
  const people = s.id === scenario.closed ? 0 : Math.round((s.staff * (100 - scenario.absence)) / 100)
  return Math.floor(people * 24 * (scenario.rain ? 0.65 : 1))
}
export function simulate(sites: LabSite[], scenario: Scenario, distances: Distances, policy: Policy) {
  const counts = arrivals(sites, scenario.volume, scenario.growth)
  const speed = scenario.rain ? 85 : 160
  const edges = routes(sites, distances, policy).filter(
    (e) => allowedCarrier(policy, e.to, scenario.carrier) && e.meters / speed + 3 <= interval,
  )
  const rates = sites.map((s) => throughput(s, scenario))
  const indexes = new Map(sites.map((s, i) => [s.id, i]))
  function run(balance: boolean) {
    const rows = initial(sites)
    const paths: Shipment[] = []
    const frames = [frame(rows, [], scenario.rain)]
    for (let slot = 1; slot <= slots; slot++) {
      const excess: number[] = [],
        room: number[] = []
      rows.forEach((s, i) => {
        const cumulative = Math.floor((counts[i] * slot) / slots)
        s.pending += cumulative - s.arrived
        s.arrived = cumulative
        const handled = Math.max(0, Math.min(s.pending, rates[i], s.capacity - s.used))
        s.used += handled
        s.processed += handled
        s.pending -= handled
        const future = counts[i] - s.arrived
        const remaining = (slots - slot) * rates[i]
        const free = Math.max(0, s.capacity - s.used)
        // Protect later local arrivals. Transfer only what cannot clear locally by the end.
        room.push(Math.max(0, Math.min(rates[i] - handled, free - Math.min(future, remaining))))
        excess.push(Math.max(0, Math.min(s.pending, s.pending + future - Math.min(remaining, free))))
      })
      if (balance)
        for (const { from, to, meters } of edges) {
          const i = indexes.get(from)!,
            j = indexes.get(to)!
          const count = Math.min(excess[i], room[j])
          if (!count) continue
          rows[i].pending -= count
          rows[j].processed += count
          rows[j].used += count
          room[j] -= count
          excess[i] -= count
          const prior = paths.find((p) => p.from === from && p.to === to)
          if (prior) prior.count += count
          else paths.push({ from, to, meters, count, carrier: scenario.carrier })
        }
      frames.push(frame(rows, paths, scenario.rain))
    }
    return frames
  }
  return { before: run(false), after: run(true) }
}
