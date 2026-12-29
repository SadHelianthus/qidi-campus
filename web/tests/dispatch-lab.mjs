import assert from 'node:assert/strict'
import { recommend, simulate, projected, routeKey, slots, arrivals, throughput } from '../src/dispatchLab.ts'
import { roadBetween, sitePoint } from '../src/deliveryRoute.ts'

const sites = [
  [246, 540],
  [55, 72],
  [55, 90],
  [23, 54],
  [19, 54],
  [48, 54],
].map(([used, capacity], i) => ({
  id: i + 1,
  used,
  capacity,
  staff: 3,
  waiting: 0,
  campus: ['东区', '同大', '西区', '同大', '同大', '西区'][i],
  name: '站' + i,
  incoming: i === 2 ? 1 : 0,
  outgoing: i === 4 ? 1 : 0,
}))
const policy = { maxMeters: 2400, sameArea: false, accepts: {} }
const distances = new Map()
for (const a of sites)
  for (const b of sites) {
    const route = roadBetween(sitePoint(a.id), sitePoint(b.id))
    if (route.length > 1)
      distances.set(
        routeKey(a.id, b.id),
        Math.ceil(
          route.reduce(
            (d, [x, z], i) => (i ? d + Math.hypot(x - route[i - 1][0], z - route[i - 1][1]) : 0),
            0,
          ),
        ),
      )
  }
const carrier = '申通快递'
const eligible = { 6: Array.from({ length: 8 }, () => ({ carrier })) }
const initial = recommend(sites, eligible, distances, policy)
assert.equal(initial.after.paths.length, 1)
assert.equal(initial.before.loads[2].used, 56)
assert.equal(initial.before.loads[4].used, 18)
assert.deepEqual(initial.after.paths[0], { from: 6, to: 3, count: 6, meters: distances.get('6-3'), carrier })
assert.equal(initial.after.loads[5].used, 42)
assert.equal(initial.after.loads[2].used, 62)
assert.equal(initial.unmatched, 0)
assert.equal(recommend(sites, eligible, new Map(), policy).unmatched, 6)
assert.equal(recommend(sites, eligible, distances, { ...policy, maxMeters: 5 }).unmatched, 6)
assert.equal(
  recommend(sites, eligible, distances, { ...policy, sameArea: true, accepts: { 3: ['京东物流'] } })
    .unmatched,
  6,
)
assert.equal(recommend(sites, { 6: [{ carrier }] }, distances, policy).unmatched, 5)
const full = sites.map((s) => (s.id === 3 ? { ...s, used: 70, incoming: 0, outgoing: 10 } : s))
assert.equal(recommend(full, eligible, distances, { ...policy, sameArea: true }).unmatched, 6)
const peak = { volume: 100, growth: 300, absence: 0, closed: 0, rain: false, carrier }
assert.equal(
  arrivals(sites, peak.volume, peak.growth).reduce((a, b) => a + b, 0),
  400,
)
assert.ok(throughput(sites[1], peak) > throughput(sites[1], { ...peak, rain: true }))
assert.equal(throughput(sites[1], { ...peak, absence: 100 }), 0)
const result = simulate(sites, peak, distances, policy)
assert.ok(result.after.at(-1).processed > result.before.at(-1).processed)
for (const growth of [0, 50, 300, 475])
  for (const closed of [0, 1, 6])
    for (const absence of [0, 50, 100])
      for (const rain of [false, true]) {
        const input = { ...peak, growth, closed, absence, rain }
        const { before, after } = simulate(sites, input, distances, policy)
        assert.equal(before.length, slots + 1)
        for (const [at, f] of after.entries()) {
          assert.equal(before[at].arrived, f.arrived)
          assert.equal(before[at].redistributed, 0)
          assert.equal(f.pending + f.processed, f.arrived)
          assert.ok(f.processed >= before[at].processed)
          assert.equal(
            f.loads.reduce((sum, s) => sum + s.processed, 0),
            f.processed,
          )
          assert.equal(
            f.loads.reduce((sum, s) => sum + s.used, 0),
            sites.reduce((sum, s) => sum + projected(s), 0) + f.processed,
          )
          for (const [i, s] of f.loads.entries()) {
            assert.ok(s.pending >= 0 && s.used <= s.capacity)
            assert.ok(s.processed <= at * throughput(sites[i], input))
            if (s.id === closed) assert.equal(s.processed, 0)
          }
          for (const p of f.paths) {
            assert.notEqual(p.to, closed)
            assert.ok(p.count > 0 && p.meters > 0 && p.from !== p.to)
          }
        }
      }
const noTransfer = simulate(sites, peak, distances, {
  ...policy,
  accepts: Object.fromEntries(sites.map((s) => [s.id, []])),
})
assert.deepEqual(noTransfer.before, noTransfer.after)
assert.deepEqual(simulate([], peak, distances, policy).after.at(-1).loads, [])
console.log('PASS real roads, reserve constraints, partnership rules and 72 peak simulations')
const summary = (f) => [f.arrived, f.processed, f.pending, f.cost.toFixed(2), f.redistributed]
console.log('Peak: baseline and routed', summary(result.before.at(-1)), summary(result.after.at(-1)))
