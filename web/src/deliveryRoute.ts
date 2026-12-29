// Geometry, routing and presentation are built from one local coordinate frame.
import { optimalOrder } from './walkingOrder.ts'
import type { RouteItem } from './network'
import campus from './hbeu.json' with { type: 'json' }
export type Point = [number, number]
const sites = campus.sites as Point[]
const dorms: Record<string, Point[]> = Object.fromEntries(
  Object.entries(campus.dorms).map(([name, pts]) => [name, pts.map(([x, z]): Point => [x, z])]),
)
export const baseRoads = campus.roads as Point[][]
export const avenues = [...baseRoads]
export interface CampusMap {
  rev: number
  pins: { site: number; point: Point }[]
  closed: number[]
  roads: Point[][]
  buildings: { name: string; point: Point; width: number; depth: number; floors: number }[]
}
export function blankMap(rev = 0): CampusMap {
  return { rev, pins: [], closed: [], roads: [], buildings: [] }
}
export let activePlan = blankMap()
export function baseSitePoint(site: number): Point {
  return sites[(Math.max(1, site) - 1) % sites.length]
}
let pending: Promise<CampusMap> | undefined
export function loadCampusMap() {
  if (!pending)
    pending = fetch('/api/campus-map', { cache: 'no-store' })
      .then(async (response) => {
        if (!response.ok) throw new Error('无法同步校园路网，请重新登录或刷新')
        const data = (await response.json()) as CampusMap
        applyMap(data)
        return activePlan
      })
      .finally(() => {
        pending = undefined
      })
  return pending
}
export function applyMap(data: CampusMap) {
  if (JSON.stringify(data) === JSON.stringify(activePlan)) return
  activePlan = data
  const offset = landmarks.length + nearby.length
  destinations.splice(
    offset,
    destinations.length - offset,
    ...data.buildings.map(({ name, point, floors }) => ({ name, point, height: floors * 3.55 + 1.25 })),
  )
  avenues.splice(0, avenues.length, ...baseRoads.filter((_, i) => !data.closed.includes(i)), ...data.roads)
  nodes.length = 0
  edges.length = 0
  nodeIds.clear()
  trees.clear()
  buildGraph()
}
export const landmarks = campus.landmarks as { name: string; point: Point; height: number }[]
export const nearby = campus.nearby as { name: string; area: string; uncertain: boolean; point: Point }[]
export const destinations = [...landmarks, ...nearby.map((point) => ({ ...point, height: 2 }))]
export const streetLabels = campus.streetLabels as { name: string; point: Point; angle: number }[]
export const lake = campus.lake as Point[]
export const ponds = campus.ponds as Point[][]
export function sitePoint(site: number): Point {
  return activePlan.pins.find((p) => p.site === site)?.point || baseSitePoint(site)
}
export function pinPoint(id: number): Point {
  return id < 0 ? destinations[-id - 1].point : sitePoint(id)
}
// Preserve dispatch previews for addresses recorded by earlier demo releases.
const aliases: Record<string, [string, number]> = {
  松苑: ['同大公寓', 0],
  竹苑: ['同大公寓', 6],
  兰苑: ['同大南', 0],
  桃苑: ['东区宿舍', 0],
  同大: ['同大公寓', 0],
  同大南学生公寓: ['同大南', 0],
  东区学生宿舍: ['东区宿舍', 0],
  同大南公寓: ['同大南', 0],
  东区: ['东区宿舍', 0],
  西区: ['西区宿舍', 0],
  西区学生宿舍: ['西区宿舍', 0],
  三里: ['三里公寓', 0],
  三里学生公寓: ['三里公寓', 0],
  三里宿舍: ['三里公寓', 0],
  三里学生宿舍: ['三里公寓', 0],
  三里园学生公寓: ['三里公寓', 0],
}
export function dormPoint(building: string): Point | null {
  const m = /^(\p{Script=Han}+?)第?0*([1-9]\d?|十[一二]?|[一二三四五六七八九])号?[幢栋楼]$/u.exec(
    building.replace(/\s/g, ''),
  )
  if (!m) return null
  const [key, offset] = aliases[m[1]] ?? [m[1], 0]
  const n = Number(m[2]) || '一二三四五六七八九十'.indexOf(m[2]) + 1 || (m[2] === '十一' ? 11 : 12)
  if (m[1].endsWith('苑') && n > 6) return null
  return dorms[key]?.[offset + n - 1] ?? null
}

const distance = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1])
const nodes: Point[] = []
// Nearby projections may belong to different roads. Only identical coordinates join them.
const nodeIds = new Map<string, number>()
const edges: Map<number, number>[] = []
function node(p: Point) {
  const key = p.join(',')
  const i = nodeIds.get(key)
  if (i !== undefined) return i
  nodeIds.set(key, nodes.length)
  edges.push(new Map())
  return nodes.push(p) - 1
}
function buildGraph() {
  for (const road of avenues) {
    if (!road.length) continue
    let last = node(road[0])
    for (const p of road.slice(1)) {
      const next = node(p)
      if (last === next) continue
      const d = distance(nodes[last], p)
      edges[last].set(next, d)
      edges[next].set(last, d)
      last = next
    }
  }
}
buildGraph()
const trees = new Map<number, number[]>()
// One Dijkstra tree per origin, shared between rerenders and route comparisons.
function tree(start: number) {
  const cached = trees.get(start)
  if (cached) return cached
  const costs = nodes.map(() => Infinity),
    prev = nodes.map(() => -1),
    queue = new Set([start])
  costs[start] = 0
  while (queue.size) {
    const v = [...queue].reduce((a, b) => (costs[a] < costs[b] ? a : b))
    queue.delete(v)
    for (const [next, d] of edges[v])
      if (costs[v] + d < costs[next]) {
        costs[next] = costs[v] + d
        prev[next] = v
        queue.add(next)
      }
  }
  trees.set(start, prev)
  return prev
}
export function roadBetween(from: Point, to: Point): Point[] {
  const start = nodeIds.get(from.join(','))
  const end = nodeIds.get(to.join(','))
  if (start === undefined || end === undefined) return []
  if (start === end) return [from]
  const prev = tree(start)
  if (prev[end] < 0) return []
  const path: Point[] = []
  for (let n = end; n >= 0; n = prev[n]) path.push(nodes[n])
  return path.reverse()
}

interface Stop {
  label: string
  jobs: RouteItem[]
  point: Point | null
}
function length(path: Point[]) {
  return path.reduce((total, p, i) => total + (i ? distance(path[i - 1], p) : 0), 0)
}
// The dispatch desk caps a courier at 12 parcels. Solve the open tour from
// the station, finishing at the last building, within a single appointment.
export function itinerary(site: number, jobs: RouteItem[]) {
  const origin = sitePoint(site)
  const groups: Stop[] = []
  const incoming: number[] = []
  for (const j of jobs) {
    const label = j.building || j.address
    let i = groups.findIndex((s) => s.label === label)
    if (i < 0) {
      const point = dormPoint(label)
      const reachable = point && roadBetween(origin, point).length > 0
      i = groups.push({ label, jobs: [], point: reachable ? point : null }) - 1
    }
    groups[i].jobs.push(j)
    if (groups[i].point) incoming.push(i)
  }
  const order = [...new Set(incoming)]
  const stops = [origin, ...order.map((i) => groups[i].point!)]
  const legs = stops.map((a) => stops.map((b) => roadBetween(a, b)))
  const dist = legs.map((row) => row.map(length))
  const path = (seq: number[]) => [origin, ...seq.flatMap((i, k) => legs[seq[k - 1] ?? 0][i].slice(1))]
  const initial = path(incoming.map((i) => order.indexOf(i) + 1))
  const best = optimalOrder(dist)
  const points = path(best)
  const unknown = groups.filter((s) => !s.point)
  return {
    points,
    initial,
    stops: [...best.map((i) => groups[order[i - 1]]), ...unknown],
    unknown: unknown.length,
    meters: Math.round(length(points)),
    before: Math.round(length(initial)),
  }
}
