import assert from 'node:assert/strict'
import { desk, route, walkable, position } from '../src/route.ts'
const racks = Array.from({ length: 30 }, (_, position) => ({
  position,
  code: 'ABCDE'[Math.floor(position / 6)] + '0' + (1 + (position % 6)),
}))
const blocks = racks.map((r) => position(r.position))
function verify(codes) {
  const result = route(racks, codes)
  assert.deepEqual(result.points[0], desk)
  assert.ok(result.meters <= result.before)
  assert.equal((result.points.length - 1) / 5, result.meters)
  assert.deepEqual(
    result.order.slice().sort(),
    [...new Set(codes)].filter((c) => !result.excluded.includes(c)).sort(),
  )
  for (const [i, p] of result.points.entries()) {
    assert.ok(walkable(p, blocks))
    if (!i) continue
    const prev = result.points[i - 1]
    assert.ok(Math.abs(Math.abs(prev.x - p.x) + Math.abs(prev.z - p.z) - 0.2) < 1e-6)
  }
  return result
}
assert.equal(verify([]).meters, 0)
assert.deepEqual(verify(['A01', 'A01', 'F01', 'C04']).excluded, ['F01'])
const run = verify(['A03', 'A06', 'B04', 'C04', 'C02'])
assert.equal(run.before, 31)
assert.equal(run.meters, 28.6)
for (const n of [12, 13, 30]) verify(racks.slice(0, n).map((r) => r.code))
console.log('PASS route distances, duplicates, unreachable racks and collision checks up to 30 stops')
