<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { Focus, Minus, Plus, LocateFixed, Navigation2 } from '@lucide/vue'
import { activePlan, avenues, lake, ponds, landmarks, streetLabels, type Point } from './deliveryRoute'
import type { WalkingLeg } from './pickupRoute'
import type { Cue } from './walkDirections'
import plan from './campusPlan.json'
import streets from './walkStreets.json'

const props = defineProps<{
  rev: number
  start: Point | null
  originTitle: string
  legs: WalkingLeg[]
  titles: string[]
  active: number
  cue?: Cue
}>()
const emit = defineEmits<{ focus: [number] }>()
const frame = ref<HTMLElement>()
const width = ref(600),
  height = ref(390)
const treePaths = shallowRef<string[]>([])
const abort = new AbortController()
let observer: ResizeObserver
onMounted(() => {
  observer = new ResizeObserver(([e]) => {
    width.value = Math.max(100, e.contentRect.width)
    height.value = Math.max(100, e.contentRect.height)
  })
  observer.observe(frame.value!)
  // Draw the same trees as the 3D scene in a handful of paths. Decoration is optional.
  fetch(import.meta.env.BASE_URL + 'avenues.json?hbeu5', { signal: abort.signal })
    .then((r) => r.json())
    .then(({ trees }: { trees: number[][] }) => {
      const groups = ['', '', '']
      for (const [x, z, h, v] of trees) {
        const r = Math.round(h * 0.58)
        groups[v % 3] +=
          'M' +
          (x - r).toFixed(2) +
          ',' +
          z +
          'a' +
          r +
          ',' +
          r +
          ' 0 1,1 ' +
          2 * r +
          ',0a' +
          r +
          ',' +
          r +
          ' 0 1,1 ' +
          -2 * r +
          ',0'
      }
      treePaths.value = groups
    })
    .catch(() => {})
})
onUnmounted(() => {
  observer.disconnect()
  abort.abort()
})
const line = (rows: number[][][], closed = true) =>
  rows.map((row) => 'M' + row.join(' ') + (closed ? 'Z' : '')).join(' ')
const districts = line(plan.grounds),
  blocks = line(plan.buildings),
  city = line(plan.city),
  water = line([lake, ...ponds])
// Arterial road widths and field locations use the same local metres as scripts/campus.py.
const external = streets.map((s) => ({ width: s.width, d: line([s.points], false) }))
const fields = [
  { x: 397.95, z: -45.15 },
  { x: -556.2, z: 244.76 },
]
const roads = computed(() => {
  void props.rev
  return line(avenues, false)
})
const additions = computed(() => {
  void props.rev
  return activePlan.buildings
})
const segment = computed(() => props.legs[props.active])
type View = { x: number; z: number; unit: number }
const free = ref<View>()
const fitted = computed(() => {
  void props.rev
  let points = props.cue?.points || segment.value?.points || props.legs.flatMap((leg) => leg.points)
  if (!points.length) points = avenues.flat()
  if (!points.length) points = [[0, 0]]
  const xs = points.map((p) => p[0]),
    zs = points.map((p) => p[1])
  const left = Math.min(...xs),
    top = Math.min(...zs)
  const dx = Math.max(...xs) - left,
    dz = Math.max(...zs) - top
  const unit = Math.max(
    dx / Math.max(width.value - 128, 72),
    dz / Math.max(height.value - 126, 64),
    props.cue ? 0.26 : 0.43,
  )
  // For long cross-campus walks preserve context north of the route when the viewport is tall.
  const mid = top + dz / 2
  const slack = Math.max(0, (height.value - 145) * unit - dz) / 2
  const shift = props.cue || segment.value ? 0 : Math.max(-slack, Math.min(slack, mid * 0.51, 135))
  return { x: left + dx / 2, z: mid - shift, unit }
})
watch(
  () =>
    [
      props.rev,
      props.active,
      props.cue?.points[0]?.join(','),
      props.legs.map((leg) => leg.points.map((p) => p.join(',')).join(' ')).join('|'),
    ].join('/'),
  () => (free.value = undefined),
)
const view = computed(() => {
  const { x, z, unit } = free.value || fitted.value
  const w = width.value * unit,
    h = height.value * unit
  const project = ([px, pz]: Point): Point => [
    (px - x) / unit + width.value / 2,
    (pz - z) / unit + height.value / 2,
  ]
  const scale = [1000, 500, 200, 100, 50, 25, 10].find((n) => n / unit < 84) ?? 10
  return { x, z, unit, scale, project, box: [x - w / 2, z - h / 2, w, h].join(' ') }
})
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v))
function move(x: number, z: number, unit: number) {
  free.value = { x: clamp(x, -940, 940), z: clamp(z, -477, 477), unit }
}
function zoom(ratio: number, point?: Point, delta: Point = [0, 0]) {
  const { x, z, unit } = view.value
  const rect = frame.value!.getBoundingClientRect()
  const to = clamp(unit * ratio, 0.105, Math.max(fitted.value.unit * 1.2, 1880 / width.value))
  const dx = point ? point[0] - rect.left - width.value / 2 : 0
  const dz = point ? point[1] - rect.top - height.value / 2 : 0
  move(x + dx * (unit - to) - delta[0] * to, z + dz * (unit - to) - delta[1] * to, to)
}
function panKey(e: KeyboardEvent) {
  const arrows: Record<string, Point> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  }
  if (e.key === '+' || e.key === '=') zoom(0.72)
  else if (e.key === '-') zoom(1.38)
  else if (arrows[e.key]) {
    const [dx, dz] = arrows[e.key]
    const { x, z, unit } = view.value
    move(x + dx * 75 * unit, z + dz * 75 * unit, unit)
  } else return
  e.preventDefault()
}
const pointers = new Map<number, Point>()
function startDrag(e: PointerEvent) {
  if (e.button !== 0 || pointers.size >= 2 || (e.target as Element).closest('button')) return
  pointers.set(e.pointerId, [e.clientX, e.clientY])
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function drag(e: PointerEvent) {
  const a = pointers.get(e.pointerId)
  if (!a) return
  const b = [...pointers.values()].find((p) => p !== a)
  const dx = e.clientX - a[0],
    dz = e.clientY - a[1]
  pointers.set(e.pointerId, [e.clientX, e.clientY])
  if (b) {
    const from = Math.hypot(b[0] - a[0], b[1] - a[1])
    const to = Math.hypot(b[0] - e.clientX, b[1] - e.clientY)
    if (Math.min(from, to) > 6) zoom(from / to, [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2], [dx / 2, dz / 2])
  } else {
    const { x, z, unit } = view.value
    move(x - dx * unit, z - dz * unit, unit)
  }
}
function fit() {
  if (segment.value && !props.cue) emit('focus', -1)
  free.value = undefined
}
const cursor = computed(() => props.cue && view.value.project(props.cue.points[0]))
const pins = computed(() => {
  const points: { point: Point; index: number }[] = []
  if (props.start) points.push({ point: props.start, index: -1 })
  for (const [index, leg] of props.legs.entries()) {
    if (leg.id != null) points.push({ point: leg.points[leg.points.length - 1], index })
  }
  const result: { x: number; y: number; px: number; py: number; index: number }[] = []
  for (const { point, index } of points) {
    const [px, py] = view.value.project(point)
    if (px < 8 || px > width.value - 8 || py < 8 || py > height.value - 8) continue
    // Keep each entrance unambiguous, including the pairs in Tongda and West campus.
    for (let step = 0; step < 97; step++) {
      const r = 42 * Math.ceil(step / 12),
        angle = ((step % 12) * Math.PI) / 6
      const x = px + r * Math.sin(angle),
        y = py - r * Math.cos(angle)
      if (x < 23 || x > width.value - 23 || y < 25 || y > height.value - 32) continue
      if (x > width.value - 73 && y < 230) continue
      if (cursor.value && Math.hypot(cursor.value[0] - x, cursor.value[1] - y) < 40) continue
      if (result.some((p) => Math.hypot(p.x - x, p.y - y) < 39)) continue
      result.push({ x, y, px, py, index })
      break
    }
  }
  return result
})
const labels = computed(() => {
  const used: { x: number; y: number; half: number; name: string; angle: number; kind: string }[] = []
  // Sample the lines at screen intervals to keep text from straddling long segments.
  const route: Point[] = []
  const project = view.value.project
  for (const leg of props.legs) {
    for (let i = 1; i < leg.points.length; i++) {
      const [a, b] = project(leg.points[i - 1]),
        [c, d] = project(leg.points[i])
      const parts = Math.ceil(Math.hypot(c - a, d - b) / 18)
      for (let k = 0; k < parts; k++) route.push([a + ((c - a) * k) / parts, b + ((d - b) * k) / parts])
    }
  }
  if (!props.cue) {
    for (const p of pins.value) {
      const name = p.index === -1 ? props.originTitle : props.titles[p.index]
      if (
        !name ||
        name.length > 13 ||
        (width.value < 680 &&
          p.index !== -1 &&
          p.index !== (segment.value ? props.active : props.legs.length - 1))
      )
        continue
      const half = name.length * 7 + 7
      const x = clamp(p.x, half + 4, width.value - half - 4)
      for (const y of [p.y + 35, p.y - 27]) {
        if (y < 36 || y > height.value - 42 || (x + half > width.value - 60 && y < 210)) continue
        if (route.some(([u, v]) => Math.abs(u - x) < half + 4 && Math.abs(v - y + 4) < 15)) continue
        if (pins.value.some((q) => Math.abs(q.x - x) < half + 19 && Math.abs(q.y - y + 4) < 28)) continue
        if (used.some((q) => Math.abs(q.x - x) < q.half + half + 8 && Math.abs(q.y - y) < 28)) continue
        used.push({
          x,
          y,
          half,
          name,
          angle: 0,
          kind: p.index === props.legs.length - 1 ? 'finishLabel' : 'stopLabel',
        })
        break
      }
    }
  }
  for (const place of [...additions.value, ...landmarks, ...streetLabels]) {
    const [x, y] = view.value.project(place.point)
    const street = 'angle' in place
    const half = place.name.length * 6.5 + 6
    if (x < half || x > width.value - half || y < 26 || y > height.value - 44) continue
    if (x > width.value - 65 - half && y < 212) continue
    if (pins.value.some((p) => Math.abs(p.x - x) < half + 21 && Math.abs(p.y - y) < 29)) continue
    if (route.some((p) => Math.abs(p[0] - x) < half + 5 && Math.abs(p[1] - y) < 16)) continue
    if (used.some((p) => p.name === place.name)) continue
    if (used.some((p) => Math.abs(p.x - x) < p.half + half + 8 && Math.abs(p.y - y) < 32)) continue
    const kind = street
      ? 'street'
      : place.name === '春晖湖'
        ? 'pool'
        : place.name.includes('操场')
          ? 'field'
          : 'landmark'
    used.push({ x, y, half, name: place.name, angle: street ? place.angle : 0, kind })
  }
  return used
})
const arrows = computed(() => {
  const result: string[] = []
  if (props.cue) return []
  for (const leg of segment.value ? [segment.value] : props.legs) {
    let next = 51
    for (let i = 1; i < leg.points.length; i++) {
      const [x, y] = view.value.project(leg.points[i - 1])
      const [xx, yy] = view.value.project(leg.points[i])
      const dx = xx - x,
        dy = yy - y,
        d = Math.hypot(dx, dy)
      if (!d) continue
      while (next <= d) {
        const u = x + (dx * next) / d,
          v = y + (dy * next) / d
        if (
          u > 0 &&
          u < width.value &&
          v > 0 &&
          v < height.value &&
          !pins.value.some((p) => Math.hypot(u - p.x, v - p.y) < 29)
        )
          result.push('translate(' + u + ' ' + v + ') rotate(' + (Math.atan2(dy, dx) * 180) / Math.PI + ')')
        next += 86
      }
      next -= d
    }
  }
  return result
})
</script>

<template>
  <div
    class="walk-map"
    aria-label="步行路线示意图"
    role="group"
    tabindex="0"
    @keydown="panKey"
    @pointerdown="startDrag"
    @pointermove="drag"
    @lostpointercapture="pointers.delete($event.pointerId)"
    @wheel.prevent="
      zoom(Math.exp(Math.max(-0.5, Math.min(0.5, $event.deltaY * 0.002))), [$event.clientX, $event.clientY])
    "
  >
    <div class="frame" ref="frame">
      <svg class="sheet" :viewBox="view.box" preserveAspectRatio="none" aria-hidden="true">
        <path class="districts" :d="districts" />
        <path class="city" :d="city" />
        <g
          v-for="(field, i) in fields"
          :key="i"
          :transform="'translate(' + field.x + ' ' + field.z + ')'"
          class="stadium"
        >
          <rect x="-46" y="-88" width="92" height="176" rx="46" />
          <rect x="-40" y="-82" width="80" height="164" rx="40" fill="none" stroke="#ffffff94" />
          <rect x="-35" y="-77" width="70" height="154" rx="35" class="turf" />
          <path
            d="M-32 -50H32V50H-32ZM-32 0H32M-17 -50V-34H17V-50M-17 50V34H17V50"
            stroke="#ffffffa8"
            stroke-width="1.5"
            fill="none"
          />
          <circle cx="0" cy="0" r="10" fill="none" stroke="#ffffffc9" stroke-width="1.4" />
        </g>
        <g class="grove"><path v-for="(d, i) in treePaths" :key="i" :d="d" /></g>
        <path class="blocks shade" :d="blocks" transform="translate(1.4,2.4)" />
        <path class="blocks" :d="blocks" />
        <rect
          v-for="(b, i) of additions"
          :key="'b' + i"
          class="blocks custom"
          :x="b.point[0] - b.width / 2"
          :y="b.point[1] - b.depth / 2"
          :width="b.width"
          :height="b.depth"
          rx="1.2"
        />
        <path class="water" :d="water" />
        <g class="artery">
          <path v-for="(s, i) in external" :key="i" :d="s.d" :stroke-width="s.width + 2" />
          <path
            v-for="(s, i) in external"
            :key="'road' + i"
            :d="s.d"
            :stroke-width="s.width"
            class="road"
          />
        </g>
        <g class="street">
          <path :d="roads" :stroke-width="Math.max(5, view.unit * 4.8) + 1.6 * view.unit" />
          <path :d="roads" :stroke-width="Math.max(5, view.unit * 4.8)" class="road" />
        </g>
        <g class="route" :class="{ mutedLine: segment || cue }">
          <path v-for="(leg, i) of legs" :key="i" :d="line([leg.points], false)" class="outline" />
          <path v-for="(leg, i) of legs" :key="'p' + i" :d="line([leg.points], false)" />
        </g>
        <g v-if="cue || segment" class="route">
          <path :d="line([(cue || segment).points], false)" class="outline" />
          <path :d="line([(cue || segment).points], false)" />
        </g>
      </svg>
      <svg class="sheet labels" aria-hidden="true">
        <text
          v-for="p of labels"
          :key="p.name + p.x + ',' + p.y"
          :x="p.x"
          :y="p.y"
          :class="p.kind"
          :transform="'rotate(' + p.angle + ' ' + p.x + ' ' + p.y + ')'"
          text-anchor="middle"
        >
          {{ p.name }}
        </text>
        <path
          v-for="(angle, i) of arrows"
          :key="i"
          :transform="angle"
          d="M-2 -2.3 L1.3 0 L-2 2.3"
          fill="none"
          stroke="#fff"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <template v-for="p of pins" :key="p.index">
          <g v-if="p.x !== p.px || p.y !== p.py">
            <line :x1="p.x" :y1="p.y" :x2="p.px" :y2="p.py" stroke="#0073e5" stroke-width="2" />
            <circle :cx="p.px" :cy="p.py" r="4" fill="#0073e5" stroke="#fff" />
          </g>
        </template>
      </svg>
      <button
        v-for="p of pins"
        :key="p.index"
        class="pin"
        :class="{
          origin: p.index === -1,
          bright: p.index === active && !!segment,
          finish: p.index === legs.length - 1,
        }"
        :style="{ left: p.x + 'px', top: p.y + 'px' }"
        :title="p.index === -1 ? '起点' : titles[p.index]"
        :aria-label="p.index === -1 ? '查看全程' : '查看第 ' + (p.index + 1) + ' 段，' + titles[p.index]"
        @click="emit('focus', p.index === active ? -1 : p.index)"
      >
        <LocateFixed v-if="p.index === -1" :size="18" />
        <template v-else>{{ p.index + 1 }}</template>
      </button>
      <span
        v-if="cursor && cue"
        class="cursor"
        :style="{
          left: cursor[0] + 'px',
          top: cursor[1] + 'px',
          transform: 'translate(-50%,-50%) rotate(' + cue.heading + 'deg)',
        }"
        ><Navigation2 :size="22" fill="currentColor"
      /></span>
      <div class="control">
        <span class="north"><Navigation2 :size="14" fill="currentColor" />北</span>
        <div class="adjust">
          <button aria-label="放大路线" @click="zoom(0.7)"><Plus :size="20" /></button>
          <button aria-label="缩小路线" @click="zoom(1.43)"><Minus :size="20" /></button>
          <button aria-label="居中路线" title="居中路线" @click="free = undefined">
            <Focus :size="19" />
          </button>
        </div>
      </div>
      <button v-if="segment && !cue" class="reset" @click="fit"><Focus :size="15" />全程</button>
      <span class="scale" :style="{ width: view.scale / view.unit + 'px' }">{{ view.scale }} m</span>
      <span class="hint">校园步行示意</span>
    </div>
  </div>
</template>

<style scoped>
.walk-map {
  position: absolute;
  inset: 0;
  overflow: hidden;
  isolation: isolate;
  background: light-dark(#eff1f4, #1c2532);
  color: light-dark(#334b66, #dceafe);
  touch-action: none;
  user-select: none;
  cursor: grab;
  outline-offset: -3px;
}
.walk-map:active {
  cursor: grabbing;
}
.frame {
  position: absolute;
  inset: var(--map-top) var(--map-right) var(--map-bottom) var(--map-left);
}
.sheet {
  width: 100%;
  height: 100%;
  position: absolute;
  inset: 0;
  pointer-events: none;
  overflow: visible;
}
.districts {
  fill: light-dark(#dbefcf, #243e38);
}
.grove {
  fill: light-dark(#a7d799, #315d4d);
  opacity: 0.76;
}
.grove path:nth-child(2) {
  fill: light-dark(#b4dfad, #38624f);
}
.grove path:nth-child(3) {
  fill: light-dark(#98d298, #39685c);
}
.city {
  fill: light-dark(#e0e4e9, #283444);
}
.blocks {
  fill: light-dark(#fdfdfb, #46576a);
  stroke: light-dark(#c1cfc1, #556977);
  stroke-linejoin: round;
  stroke-width: 0.85;
}
.shade {
  fill: light-dark(#9ea5a22e, #10152077);
  stroke: none;
}
.custom {
  fill: light-dark(#fff5db, #685748);
}
.stadium {
  fill: light-dark(#ecb490, #955c53);
}
.turf {
  fill: light-dark(#9ed299, #397967);
}
.water {
  fill: light-dark(#90cdf9, #174b73);
  stroke: light-dark(#80c1ef, #1d5976);
  stroke-width: 2;
}
.artery,
.street,
.route path {
  fill: none;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.artery,
.street {
  stroke: light-dark(#cbd3cb, #202a39);
}
.road {
  stroke: light-dark(#ffffff, #52647a);
}
.route path {
  stroke: light-dark(#1587ff, #42a3ff);
  stroke-width: 6px;
  vector-effect: non-scaling-stroke;
}
.route .outline {
  stroke: light-dark(#095abc, #133a86);
  stroke-width: 9px;
}
.mutedLine {
  opacity: 0.3;
}
text {
  font-size: 12px;
  font-weight: 570;
  fill: light-dark(#546d60, #d5e7f2);
  paint-order: stroke;
  stroke: light-dark(#f9fffaf5, #102534d4);
  stroke-linejoin: round;
  stroke-width: 3px;
}
text.stopLabel,
text.finishLabel {
  font-size: 13px;
  font-weight: 680;
  fill: light-dark(#075bbb, #7cc1ff);
  stroke: light-dark(#fff, #102844);
  stroke-width: 4;
}
text.finishLabel {
  fill: light-dark(#ce3342, #ff9ca2);
}
text.pool {
  fill: light-dark(#2273ac, #99d9ff);
  stroke: light-dark(#92d6ff, #174b73);
}
text.street {
  font-size: 11px;
  letter-spacing: 1px;
  fill: light-dark(#77818b, #e3e8ef);
  stroke: light-dark(white, #263646);
}
text.field {
  fill: light-dark(#397955, #abe9cd);
}
.pin,
.cursor {
  display: grid;
  place-items: center;
  position: absolute;
  width: 33px;
  height: 33px;
  transform: translate(-50%, -50%);
  color: #fff;
  background: #0879f9;
  border: 2.5px solid white;
  border-radius: 50%;
  font-weight: 700;
  box-shadow: 0 3px 8px #07357054;
  transition: box-shadow 0.2s;
}
.pin.origin {
  background: #fff;
  color: #0879f9;
  box-shadow:
    0 0 0 6px #268bff34,
    0 3px 8px #07357041;
}
.pin.finish {
  background: #f44348;
}
.cursor,
.pin.bright,
.pin:hover {
  box-shadow:
    0 0 0 6px #1676f735,
    0 3px 8px #1450b360;
}
.cursor {
  pointer-events: none;
  width: 37px;
  height: 37px;
  background: #0571ff;
}
.control,
.reset,
.scale,
.hint {
  position: absolute;
  font-size: 11px;
  font-weight: 560;
}
.north,
.reset,
.adjust {
  display: flex;
  align-items: center;
  gap: 4px;
  background: var(--glass);
  color: var(--ink);
  backdrop-filter: var(--blur);
  box-shadow: var(--shadow);
  border: 1px solid var(--rim);
  border-radius: 22px;
  cursor: default;
}
.control {
  right: 12px;
  top: 14px;
  display: grid;
  gap: 10px;
  justify-items: end;
}
.north {
  justify-content: center;
  width: 42px;
  height: 42px;
  font-size: 10px;
  gap: 1px;
}
.north svg {
  color: #ff453a;
}
.adjust {
  flex-direction: column;
  gap: 0;
}
.adjust button {
  width: 40px;
  height: 42px;
  display: grid;
  place-items: center;
  position: relative;
}
.adjust button + button:before {
  content: '';
  position: absolute;
  top: 0;
  height: 1px;
  inset-inline: 7px;
  background: var(--line);
}
.reset {
  top: 14px;
  left: 14px;
  cursor: pointer;
  color: var(--accent);
  font-size: 13px;
  padding: 9px 15px;
}
.scale,
.hint {
  bottom: 12px;
  text-shadow: 0 1px 3px light-dark(#fff, #000);
  pointer-events: none;
}
.scale {
  left: 16px;
  border: 1px solid currentColor;
  border-top: none;
  white-space: nowrap;
  text-align: center;
}
.hint {
  right: 16px;
}
@media (max-height: 620px) {
  .north {
    display: none;
  }
}
@media (max-height: 520px) {
  .control {
    top: 7px;
    right: 8px;
  }
  .adjust button {
    width: 33px;
    height: 35px;
  }
  .scale,
  .hint {
    bottom: 5px;
  }
}
</style>
