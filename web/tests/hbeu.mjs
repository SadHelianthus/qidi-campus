import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { gunzipSync } from 'node:zlib'
import { avenues, dormPoint, itinerary, landmarks, roadBetween, sitePoint } from '../src/deliveryRoute.ts'
import model from '../src/hbeu.json' with { type: 'json' }

// Exercise both model variants, including the metre scaling used in campusScene.ts.
assert.equal(landmarks.length, 18)
assert.equal(new Set(model.nearby.map((point) => point.name)).size, 7)
assert.equal(model.nearby.filter((point) => point.uncertain).length, 1)
assert.equal(new Set(model.sites.slice(0, 6).map(String)).size, 6)
for (const {
  point: [x, z],
} of model.nearby)
  assert.ok(Math.abs(x) <= 940 && Math.abs(z) <= 477)
const place = Object.fromEntries(landmarks.map(({ name, point }) => [name, point]))
assert.ok(place.北正门[1] < place.图书馆[1] && place.图书馆[1] < place.春晖湖[1])
assert.ok(place.三园区[0] < place.同大公寓[0] && place.同大公寓[0] < place.湛林体育馆[0])
assert.ok(place.湛林体育馆[0] < place.西区操场[0] && place.西区操场[0] < place.东区操场[0])
assert.ok(place.三里公寓[0] > place.春晖湖[0] && place.同大南[1] > place.同大公寓[1])
assert.equal(model.ponds.length, 2)
for (const variant of ['campus', 'campus-lite']) {
  const mesh = gunzipSync(readFileSync(new URL('../public/' + variant + '.bin', import.meta.url)))
  assert.equal(mesh.length % 19, 0)
  const peaks = { 图书馆: 0, 湛林体育馆: 0, 北正门: 0 }
  for (let i = 0; i < mesh.length; i += 19) {
    assert.ok(mesh[i + 18] < 24)
    for (let j = i; j < i + 18; j += 6) {
      const x = mesh.readInt16LE(j) / 32,
        y = mesh.readInt16LE(j + 2) / 600,
        z = mesh.readInt16LE(j + 4) / 32
      assert.ok(Math.abs(x) <= 940 && Math.abs(z) <= 477 && y >= 0 && y < 54)
      for (const name in peaks) {
        const [u, v] = place[name]
        if (Math.hypot(x - u, z - v) < 26) peaks[name] = Math.max(y, peaks[name])
      }
    }
  }
  assert.ok(peaks.图书馆 > 45 && peaks.湛林体育馆 > 28 && peaks.北正门 > 11, JSON.stringify(peaks))
}
const edges = new Set()
for (const road of avenues) {
  for (let i = 1; i < road.length; i++) {
    edges.add(road[i - 1] + ';' + road[i])
    edges.add(road[i] + ';' + road[i - 1])
  }
}
const stops = Object.entries(model.dorms).flatMap(([name, points]) =>
  points.map((point, i) => {
    const label = name + (i + 1) + '栋'
    assert.deepEqual(dormPoint(label), point)
    return point
  }),
)
assert.deepEqual(Object.fromEntries(Object.entries(model.dorms).map(([k, v]) => [k, v.length])), {
  同大公寓: 12,
  同大南: 10,
  东区宿舍: 6,
  西区宿舍: 4,
  三里公寓: 4,
})
assert.equal(new Set(stops.map(String)).size, 36)
const sites = model.sites.map((point, i) => {
  assert.deepEqual(sitePoint(i + 1), point)
  return point
})
const endpoints = [...sites, ...stops]
for (const start of endpoints) {
  for (const dest of endpoints) {
    const path = roadBetween(start, dest)
    assert.deepEqual(path[0], start)
    assert.deepEqual(path.at(-1), dest)
    if (String(start) === String(dest)) assert.deepEqual(path, [start])
    for (let k = 1; k < path.length; k++) {
      assert.notDeepEqual(path[k - 1], path[k])
      const edge = path[k - 1] + ';' + path[k]
      assert.ok(edges.has(edge), 'Route jumps across missing segment ' + edge)
    }
  }
}
// An off-road point, even very close to a vertex, must not be snapped onto the network.
const missing = [sites[0][0] + 0.000001, sites[0][1]]
assert.deepEqual(roadBetween(missing, sites[0]), [])
assert.deepEqual(roadBetween(sites[0], missing), [])
assert.ok(landmarks.find((p) => p.name === '春晖湖'))
assert.ok(landmarks.find((p) => p.name === '图书馆'))
assert.deepEqual(dormPoint('同大公寓 第十二号楼'), model.dorms.同大公寓[11])
assert.deepEqual(dormPoint('同大南学生公寓 10 幢'), model.dorms.同大南[9])
assert.deepEqual(dormPoint('东区学生宿舍 6 栋'), model.dorms.东区宿舍[5])
assert.deepEqual(dormPoint('西区学生宿舍 第四号楼'), model.dorms.西区宿舍[3])
assert.deepEqual(dormPoint('西区 02 栋'), model.dorms.西区宿舍[1])
assert.deepEqual(dormPoint('三里学生公寓 四幢'), model.dorms.三里公寓[3])
assert.deepEqual(dormPoint('三里 01 栋'), model.dorms.三里公寓[0])
assert.deepEqual(dormPoint('三里园学生公寓第3号楼'), model.dorms.三里公寓[2])
assert.deepEqual(dormPoint('松苑 3 栋'), model.dorms.同大公寓[2])
assert.deepEqual(dormPoint('竹苑 6 栋'), model.dorms.同大公寓[11])
assert.deepEqual(dormPoint('兰苑 6 栋'), model.dorms.同大南[5])
assert.deepEqual(dormPoint('桃苑 6 栋'), model.dorms.东区宿舍[5])
for (const label of [
  '东区宿舍7栋',
  '同大公寓13栋',
  '同大南11栋',
  '同大公寓9栋 208',
  '东区学生宿舍101室',
  '西区宿舍5栋',
  '西区学生宿舍0号楼',
  '三里学生公寓5栋',
  '三里公寓4栋王同学',
  '王同学西区3栋',
  '三里公寓4栋402室',
  '松苑7栋',
  '未登记',
])
  assert.equal(dormPoint(label), null)
const tour = itinerary(
  1,
  ['西区宿舍4栋', '三里公寓1栋', '西区宿舍4栋', '三里公寓5栋'].map((building) => ({ building })),
)
assert.equal(tour.unknown, 1)
assert.equal(tour.stops.length, 3)
assert.equal(tour.stops.find((s) => s.label === '西区宿舍4栋').jobs.length, 2)
assert.equal(tour.stops.at(-1).point, null)
assert.ok(tour.meters > 0 && tour.meters <= tour.before)
console.log(
  'PASS',
  sites.length * stops.length,
  'station-to-dorm itineraries,',
  endpoints.length ** 2,
  'endpoint pairs, landmarks, building limits and legacy labels',
)
