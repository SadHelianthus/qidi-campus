import campus from './hbeu.json' with { type: 'json' }
import type { Point } from './deliveryRoute'

export type ViewKind = 'walk' | 'fly' | 'orbit'
export type Target = { name: string; point: Point; height: number }
export type SearchResult = Target & { id: number; group: '驿站' | '宿舍' | '地标' | '校外' }
export type Calibration = { id: number; lng: number; lat: number }[]
export type SceneStats = {
  heap?: number
  meshBytes: number
  triangles: number
  calls: number
  geometries: number
  textures: number
  fps: number
  scale: number
  lite: boolean
}
export const dormitories: Target[] = Object.entries(campus.dorms).flatMap(([name, points]) =>
  points.map(([x, z], i) => ({ name: name + (i + 1) + '栋', point: [x, z] as Point, height: 21 })),
)
export const calibrateKey = 'qidi.campus.controls.hbeu.1'
// Small-area, two-point similarity fit. Longitude and latitude must use one datum.
// Local east is +x and north is -z. This display transform never changes routing.
export function geoFit(anchors: Calibration) {
  if (
    !Array.isArray(anchors) ||
    anchors.length !== 2 ||
    anchors.some(
      (a) =>
        !a ||
        !Number.isInteger(a.id) ||
        !campus.landmarks[a.id] ||
        !Number.isFinite(a.lng) ||
        !Number.isFinite(a.lat) ||
        Math.abs(a.lng) > 180 ||
        Math.abs(a.lat) > 85,
    )
  )
    return
  const [one, two] = anchors
  const [[x, z], [u, v]] = anchors.map((a) => campus.landmarks[a.id].point)
  const d = (u - x) ** 2 + (v - z) ** 2
  if (d < 2500) return
  const latitude = 111195,
    longitude = latitude * Math.cos(((one.lat + two.lat) * Math.PI) / 360)
  const east = (two.lng - one.lng) * longitude,
    north = (two.lat - one.lat) * latitude
  const a = (east * (u - x) - north * (v - z)) / d
  const b = (north * (u - x) + east * (v - z)) / d
  const scale = Math.hypot(a, b)
  if (scale < 0.4 || scale > 2.5 || !Number.isFinite(scale)) return
  return {
    scale,
    transform: ([i, j]: Point): Point => [
      one.lng + ((i - x) * a + (j - z) * b) / longitude,
      one.lat + ((i - x) * b - (j - z) * a) / latitude,
    ],
  }
}
export function savedAnchors(): Calibration {
  try {
    const v = JSON.parse(localStorage.getItem(calibrateKey) || '[]')
    if (geoFit(v)) return v
  } catch {
    /* Unavailable storage or old calibration. */
  }
  return []
}
export function nearestStreet(point: Point, roads: Point[][]) {
  let distance = Infinity
  let closest = point
  for (const road of roads)
    for (let i = 1; i < road.length; i++) {
      const [x, z] = road[i - 1],
        dx = road[i][0] - x,
        dz = road[i][1] - z
      const t = Math.min(
        1,
        Math.max(0, ((point[0] - x) * dx + (point[1] - z) * dz) / (dx ** 2 + dz ** 2 || 1)),
      )
      const pos: Point = [x + dx * t, z + dz * t]
      const score = Math.hypot(point[0] - pos[0], point[1] - pos[1])
      if (score < distance) {
        closest = pos
        distance = score
      }
    }
  return { closest, distance }
}

const descriptions: Record<string, string> = {
  图书馆: '春晖湖北岸的双塔建筑。环绕查看弧形阅览楼、中央连廊和面湖的圆形露台。',
  春晖湖: '湖岸沿教学区和运动场展开。向北看图书馆，切换黄昏观察水面倒影。',
  湛林体育馆: '西区操场旁的体育场馆。近景可看到弧形屋面与外圈立柱。',
  北正门: '校园北侧入口，接近交通大道。沿入口广场可向图书馆方向探索。',
  南大门: '校园南侧的入口，可从此处沿校园路网前往运动场和生活区。',
}
export function introduction(name: string) {
  return (
    descriptions[name] ||
    (name.includes('操场')
      ? '室外运动场地。切换正北俯视可对照场地与校园主路。'
      : /宿舍|公寓|同大|三园/.test(name)
        ? '学生生活区。楼栋标记以模拟取件入口为准，可切换步行视角查看附近道路。'
        : /学院|楼/.test(name)
          ? '教学与科研区域。环绕建筑可查看模型立面和周边道路。'
          : '校园自定义地标，位置和层数来自当前地图版本。')
  )
}
