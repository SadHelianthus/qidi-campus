import assert from 'node:assert/strict'
import model from '../src/hbeu.json' with { type: 'json' }
import {
  applyMap,
  avenues,
  blankMap,
  dormPoint,
  landmarks,
  roadBetween,
  sitePoint,
} from '../src/deliveryRoute.ts'
import { entrance, pickupCounts, walkingMinutes, walkingRoute } from '../src/pickupRoute.ts'
import { optimalOrder } from '../src/walkingOrder.ts'

const eligible = { recipientId: 2, status: 'stored', siteId: 4, blocked: false, service: null }
assert.deepEqual(
  [
    ...pickupCounts(
      [
        eligible,
        { ...eligible },
        { ...eligible, siteId: 3 },
        { ...eligible, recipientId: 3 },
        { ...eligible, status: 'picked' },
        { ...eligible, blocked: true },
        { ...eligible, service: 'delivery' },
      ],
      2,
    ),
  ],
  [
    [4, 2],
    [3, 1],
  ],
)
assert.equal(walkingMinutes(0), 0)
assert.equal(walkingMinutes(72), 1)
assert.equal(walkingMinutes(73), 2)
assert.equal(entrance([5, 4], []), null)
assert.deepEqual(
  optimalOrder([
    [0, Infinity],
    [Infinity, 0],
  ]),
  [],
)
assert.deepEqual(
  optimalOrder([
    [0, 1, 1],
    [1, 0, 1],
    [1, 1, 0],
  ]),
  [1, 2],
)
const selected = Array.from({ length: 6 }, (_, i) => ({ id: i + 1, point: sitePoint(i + 1) }))
const allOrders = []
function permutations(rest, order = []) {
  if (!rest.length) {
    allOrders.push(order)
    return
  }
  for (const id of rest)
    permutations(
      rest.filter((n) => n !== id),
      [...order, id],
    )
}
permutations(selected.map((s) => s.id))
assert.equal(allOrders.length, 720)
const origins = [...Object.values(model.dorms).flat(), ...landmarks.map((l) => entrance(l.point, avenues))]
assert.equal(origins.length, 54)
for (const from of origins) {
  const points = [from, ...selected.map((s) => s.point)]
  const dist = points.map((a) =>
    points.map((b) => {
      const path = roadBetween(a, b)
      assert.ok(path.length)
      return path.slice(1).reduce((n, [x, z], i) => n + Math.hypot(x - path[i][0], z - path[i][1]), 0)
    }),
  )
  for (const round of [true, false]) {
    const route = walkingRoute(from, selected, round, true, roadBetween)
    const original = walkingRoute(from, selected, round, false, roadBetween)
    const minimum = Math.min(
      ...allOrders.map(
        (order) =>
          order.reduce((total, to, i) => total + dist[order[i - 1] ?? 0][to], 0) +
          (round ? dist[order.at(-1)][0] : 0),
      ),
    )
    assert.equal(route.blocked, false)
    assert.equal(route.legs.length, round ? 7 : 6)
    assert.ok(Math.abs(route.meters - minimum) < 1e-6)
    assert.ok(Math.abs(route.meters + route.saved - original.meters) < 1e-6)
    assert.deepEqual(
      original.legs.slice(0, 6).map((leg) => leg.id),
      [1, 2, 3, 4, 5, 6],
    )
    assert.deepEqual(route.legs[0].points[0], from)
    if (round) assert.deepEqual(route.legs.at(-1).points.at(-1), from)
    for (const [i, leg] of route.legs.entries()) {
      assert.deepEqual(leg.points.at(-1), points[leg.id ?? 0])
      if (i) assert.deepEqual(leg.points[0], route.legs[i - 1].points.at(-1))
    }
  }
}
const origin = dormPoint('同大公寓3栋')
assert.equal(walkingRoute(origin, [], true, true, roadBetween).meters, 0)
assert.equal(walkingRoute(null, selected, true, true, roadBetween).blocked, true)
assert.equal(
  walkingRoute(origin, [...selected, ...selected, ...selected], false, true, roadBetween).blocked,
  true,
)
const move = { ...blankMap(1), pins: [{ site: 1, point: origin }] }
applyMap(move)
assert.equal(walkingRoute(origin, [{ id: 1, point: sitePoint(1) }], false, true, roadBetween).meters, 0)
applyMap({ ...blankMap(2), closed: avenues.map((_, i) => i) })
for (const opt of [false, true])
  assert.equal(walkingRoute(origin, selected, false, opt, roadBetween).blocked, true)
applyMap(blankMap(3))
assert.equal(walkingRoute(origin, selected, false, true, roadBetween).blocked, false)
console.log(
  'PASS 54 origins × 2 trip types checked against 720 orders each, parcel scoping, pin updates and closures',
)
