import { routeKey, simulate, type Distances } from '../dispatchLab'
import { sitePoint, roadBetween } from '../deliveryRoute'
import { sites } from './fixtures'

// Travel constraints are measured along the same campus roads as the student map.
const distances: Distances = new Map()
for (const a of sites)
  for (const b of sites) {
    if (a.id >= b.id) continue
    const points = roadBetween(sitePoint(a.id), sitePoint(b.id))
    if (points.length < 2) continue
    const meters = Math.ceil(
      points.reduce(
        (sum, [x, z], i) => sum + (i ? Math.hypot(x - points[i - 1][0], z - points[i - 1][1]) : 0),
        0,
      ),
    )
    distances.set(routeKey(a.id, b.id), meters)
    distances.set(routeKey(b.id, a.id), meters)
  }

export function scenario(volume: number, absence = 0, rain = false) {
  return simulate(sites, { volume, growth: 0, absence, rain, closed: 0, carrier: '申通快递' }, distances, {
    maxMeters: 2400,
    sameArea: false,
    accepts: {},
  })
}
