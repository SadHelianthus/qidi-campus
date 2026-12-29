<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from 'vue'
import {
  ArrowLeft,
  MapPin,
  Route,
  Building2,
  RotateCcw,
  Undo2,
  Redo2,
  Minus,
  Plus,
  Focus,
  Move,
  Check,
  Trash2,
  CloudUpload,
} from '@lucide/vue'
import { api, go, notify, state } from './store'
import {
  applyMap,
  baseRoads,
  baseSitePoint,
  blankMap,
  loadCampusMap,
  lake,
  ponds,
  landmarks,
  type Point,
  type CampusMap,
} from './deliveryRoute'
import plan from './campusPlan.json'
import type { Site } from './network'
const svg = ref<SVGSVGElement>(),
  sites = ref<Site[]>([]),
  selected = ref(Number(/^site:(\d+)$/.exec(String(state.focus))?.[1]) || 1),
  draft = ref(blankMap()),
  published = ref(''),
  undo = ref<string[]>([]),
  redo = ref<string[]>([])
const modes = [
  ['pin', '驿站', MapPin],
  ['road', '道路', Route],
  ['block', '建筑', Building2],
  ['pan', '平移', Move],
] as const
const mode = ref<(typeof modes)[number][0]>('pin'),
  building = ref(-1),
  road = ref<Point[]>([]),
  error = ref(''),
  busy = ref(false),
  conflict = ref(false)
const zoom = ref(1),
  centre = ref<Point>([0, 0])
const box = computed(() =>
  [
    centre.value[0] - 940 / zoom.value,
    centre.value[1] - 477 / zoom.value,
    1880 / zoom.value,
    954 / zoom.value,
  ].join(' '),
)
const dirty = computed(
  () => !!published.value && (JSON.stringify(draft.value) !== published.value || !!road.value.length),
)
const targets = computed(() =>
  [...baseRoads.filter((_, i) => !draft.value.closed.includes(i)), ...draft.value.roads].flat(),
)
const current = computed(() => draft.value.buildings[building.value])
const hints = {
  pin: '拖动编号或点选道路，入口会吸附到最近的路网节点。',
  road: '点选两个蓝色节点连接新路。中途可点击空白处添加转折。点击现有道路可关闭或恢复通行。',
  block: '点击空地新增建筑。拖动建筑调整位置，右侧可编辑名称和尺寸。',
  pan: '按住画布拖动平移，滚动缩放。点击定位按钮恢复全景。',
}
function at(id: number) {
  return draft.value.pins.find((p) => p.site === id)?.point || baseSitePoint(id)
}
function switchMode(m: typeof mode.value) {
  mode.value = m
  road.value = []
  error.value = ''
}
function record() {
  undo.value = [...undo.value.slice(-39), JSON.stringify(draft.value)]
  redo.value = []
  error.value = ''
}
function travel(back: boolean) {
  const [stack, out] = back ? [undo, redo] : [redo, undo]
  const data = stack.value.pop()
  if (!data) return
  out.value.push(JSON.stringify(draft.value))
  draft.value = JSON.parse(data)
  building.value = -1
  road.value = []
  error.value = ''
}
function setPlan(data: CampusMap) {
  published.value = JSON.stringify(data)
  draft.value = JSON.parse(published.value)
  undo.value = []
  redo.value = []
  building.value = -1
  road.value = []
  conflict.value = false
}
async function refresh() {
  if (published.value && dirty.value && !confirm('重新载入将丢弃未发布的编辑，继续吗？')) return
  busy.value = true
  error.value = ''
  try {
    const [data, s] = await Promise.all([loadCampusMap(), api<Site[]>('/branches')])
    sites.value = s
    if (!s.some((item) => item.id === selected.value)) selected.value = s[0]?.id || 1
    setPlan(data)
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
async function save() {
  busy.value = true
  error.value = ''
  try {
    const data = await api<CampusMap>('/campus-map', 'PATCH', draft.value)
    applyMap(data)
    setPlan(data)
    notify('地图已发布，校园全景和导航已同步')
  } catch (e) {
    error.value = (e as Error).message
    conflict.value = error.value.includes('重新载入')
  } finally {
    busy.value = false
  }
}
function reset() {
  if (confirm('将所有自定义入口、道路和建筑恢复为初始版本？发布后生效。')) {
    record()
    draft.value = blankMap(draft.value.rev)
    building.value = -1
    road.value = []
  }
}
function leavePage(e: Event) {
  if (dirty.value && !confirm('地图尚未发布，是否放弃更改并离开？')) e.preventDefault()
}
function leave(e: BeforeUnloadEvent) {
  if (dirty.value) {
    e.preventDefault()
    e.returnValue = true
  }
}
onMounted(() => {
  void refresh()
  window.addEventListener('beforeunload', leave)
  window.addEventListener('qidi-map-leave', leavePage)
})
onBeforeUnmount(() => {
  window.removeEventListener('beforeunload', leave)
  window.removeEventListener('qidi-map-leave', leavePage)
})
function bound(n: number, max: number) {
  return Math.max(-max, Math.min(max, Math.round(n * 100) / 100))
}
function point(e: MouseEvent): Point {
  const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.value!.getScreenCTM()!.inverse())
  return [bound(p.x, 940), bound(p.y, 477)]
}
function changeZoom(f: number, anchor = centre.value) {
  const old = zoom.value
  zoom.value = Math.max(1, Math.min(8, old * f))
  centre.value =
    zoom.value === 1
      ? [0, 0]
      : [
          bound(anchor[0] + ((centre.value[0] - anchor[0]) * old) / zoom.value, 940),
          bound(anchor[1] + ((centre.value[1] - anchor[1]) * old) / zoom.value, 477),
        ]
}
function nearest(p: Point) {
  const dist = (x: Point) => Math.hypot(x[0] - p[0], x[1] - p[1])
  return targets.value.reduce((a, b) => (dist(a) < dist(b) ? a : b))
}
function placePin(p: Point) {
  const site = selected.value,
    dest = nearest(p)
  draft.value.pins = draft.value.pins.filter((pin) => pin.site !== site)
  if (String(dest) !== String(baseSitePoint(site))) draft.value.pins.push({ site, point: dest })
}
function node(p: Point) {
  if (!road.value.length) {
    road.value = [p]
    return
  }
  if (String(road.value.at(-1)) === String(p)) return
  record()
  draft.value.roads.push([...road.value, p])
  road.value = []
}
function roadClick(i: number, extra = false) {
  if (mode.value !== 'road') return
  record()
  if (extra) draft.value.roads.splice(i, 1)
  else if (draft.value.closed.includes(i)) draft.value.closed = draft.value.closed.filter((n) => n !== i)
  else draft.value.closed.push(i)
}
let drag:
  | { id: number; kind: 'pin' | 'block' | 'pan'; x: number; y: number; start: Point; changed: boolean }
  | undefined
function start(e: PointerEvent, kind: 'pin' | 'block' | 'pan') {
  svg.value!.setPointerCapture(e.pointerId)
  drag = { id: e.pointerId, kind, x: e.clientX, y: e.clientY, start: centre.value, changed: false }
}
function pick(e: PointerEvent, id: number, kind: 'block' | 'pin') {
  if (kind === 'block') building.value = id
  else selected.value = id
  start(e, kind)
}
function select(id: number) {
  selected.value = id
  if (zoom.value > 1) centre.value = at(id)
}
function move(e: PointerEvent) {
  if (!drag || drag.id !== e.pointerId) return
  const dx = e.clientX - drag.x,
    dy = e.clientY - drag.y
  if (!drag.changed && Math.hypot(dx, dy) < 3) return
  if (drag.kind === 'pan') {
    const scale = svg.value!.getScreenCTM()!.a
    centre.value = [bound(drag.start[0] - dx / scale, 940), bound(drag.start[1] - dy / scale, 477)]
  } else {
    if (!drag.changed) record()
    if (drag.kind === 'pin') placePin(point(e))
    else if (current.value) current.value.point = point(e)
  }
  drag.changed = true
}
function canvasClick(e: PointerEvent) {
  if (busy.value || e.button !== 0 || !published.value) return
  const p = point(e)
  if (mode.value === 'pan') {
    start(e, 'pan')
    return
  }
  if (mode.value === 'road') {
    if (!road.value.length) node(nearest(p))
    else if (road.value.length < 15) road.value.push(p)
    return
  }
  record()
  if (mode.value === 'pin') placePin(p)
  else
    building.value =
      draft.value.buildings.push({
        point: p,
        name: '新建筑 ' + (draft.value.buildings.length + 1),
        width: 28,
        depth: 18,
        floors: 4,
      }) - 1
}
function changeBuilding(key: 'name' | 'width' | 'depth' | 'floors', e: Event) {
  const b = current.value
  if (!b) return
  record()
  const v = (e.target as HTMLInputElement).value
  if (key === 'name') b.name = v.trim()
  else
    b[key] = Math.round(Math.max(key === 'floors' ? 1 : 6, Math.min(key === 'floors' ? 14 : 80, Number(v))))
}
function remove() {
  record()
  draft.value.buildings.splice(building.value, 1)
  building.value = -1
}
function back() {
  go('campus', 'site:' + selected.value)
}
</script>
<template>
  <div class="editor">
    <header>
      <div>
        <button class="link" @click="back"><ArrowLeft :size="15" /> 校园全景</button>
        <h1>地图编辑</h1>
      </div>
      <div class="actions">
        <span>{{ dirty ? '未发布' : '已同步' }} · V{{ draft.rev }}</span>
        <button class="btn" aria-label="撤销" :disabled="busy || !undo.length" @click="travel(true)">
          <Undo2 :size="17" /></button
        ><button class="btn" aria-label="重做" :disabled="busy || !redo.length" @click="travel(false)">
          <Redo2 :size="17" />
        </button>
        <button
          class="btn primary"
          :disabled="busy || !published || !dirty || conflict || !!road.length"
          @click="save"
        >
          <CloudUpload :size="16" />发布地图
        </button>
      </div>
    </header>
    <div v-if="error || conflict" role="alert" class="warning">
      {{ error || '地图已由其他窗口更新，请重新载入后编辑' }}
      <button v-if="conflict || !published" class="link" @click="refresh">重新载入</button>
    </div>
    <section :inert="busy || !published">
      <div class="stage">
        <svg
          ref="svg"
          class="plan"
          :class="mode"
          :viewBox="box"
          aria-label="正北校园编辑图"
          @pointerdown="canvasClick"
          @pointermove="move"
          @lostpointercapture="drag = undefined"
          @wheel.prevent="changeZoom($event.deltaY > 0 ? 0.86 : 1.15, point($event))"
        >
          <g pointer-events="none">
            <rect x="-940" y="-477" width="1880" height="954" fill="var(--land)" />
            <polygon
              v-for="(g, i) in plan.grounds"
              :key="'g' + i"
              :points="g.join(' ')"
              fill="var(--grass)"
            />
            <polygon v-for="(g, i) in plan.city" :key="'c' + i" :points="g.join(' ')" fill="var(--city)" />
            <polygon
              v-for="(g, i) in [lake, ...ponds]"
              :key="'l' + i"
              :points="g.join(' ')"
              fill="var(--water)"
            />
            <polygon
              v-for="(g, i) in plan.buildings"
              :key="'b' + i"
              :points="g.join(' ')"
              fill="var(--wall)"
              stroke="var(--edge)"
              stroke-width="1.6"
            />
          </g>
          <g
            fill="none"
            stroke-linejoin="round"
            stroke-linecap="round"
            :style="{ pointerEvents: mode === 'road' ? 'stroke' : 'none' }"
          >
            <polyline
              v-for="(path, i) in baseRoads"
              :key="i"
              :points="path.join(' ')"
              class="lane"
              :class="{ closed: draft.closed.includes(i) }"
              @pointerdown.stop="roadClick(i)"
            />
            <polyline
              v-for="(path, i) in draft.roads"
              :key="'r' + i"
              :points="path.join(' ')"
              class="lane extra"
              @pointerdown.stop="roadClick(i, true)"
            />
            <polyline :points="road.join(' ')" stroke="#ff881d" stroke-width="7" pointer-events="none" />
          </g>
          <g pointer-events="none" fill="var(--muted)" font-size="17" text-anchor="middle">
            <text v-for="p in landmarks.slice(0, 10)" :key="p.name" :x="p.point[0]" :y="p.point[1] - 12">
              {{ p.name }}
            </text>
          </g>
          <g
            v-for="(b, i) in draft.buildings"
            :key="'building' + i"
            :transform="'translate(' + b.point + ')'"
            :style="{ pointerEvents: mode === 'block' ? 'auto' : 'none' }"
            @pointerdown.stop="pick($event, i, 'block')"
          >
            <rect
              :width="b.width"
              :height="b.depth"
              :x="-b.width / 2"
              :y="-b.depth / 2"
              rx="3"
              :fill="building === i ? '#0979ea' : '#9070ef'"
              stroke="white"
              stroke-width="2"
            />
            <text
              :y="-b.depth / 2 - 6"
              fill="currentColor"
              text-anchor="middle"
              :font-size="16 / Math.sqrt(zoom)"
            >
              {{ b.name }}
            </text>
          </g>
          <g
            v-for="s in sites"
            :key="'pin' + s.id"
            :class="{ selected: s.id === selected }"
            class="pin"
            :style="{ pointerEvents: mode === 'pin' ? 'all' : 'none' }"
            :transform="'translate(' + at(s.id) + ') scale(' + 1 / Math.sqrt(zoom) + ')'"
            @pointerdown.stop="pick($event, s.id, 'pin')"
          >
            <circle r="16" />
            <text y="6" font-size="17" font-weight="650" text-anchor="middle" fill="white">{{ s.id }}</text>
          </g>
          <g v-if="mode === 'road'">
            <circle
              v-for="(p, i) of targets"
              :key="'node' + i"
              class="vertex"
              :cx="p[0]"
              :cy="p[1]"
              :r="7 / Math.sqrt(zoom)"
              @pointerdown.stop="node(p)"
            />
            <circle
              v-for="(p, i) of road"
              :key="'draft' + i"
              :cx="p[0]"
              :cy="p[1]"
              :r="10 / Math.sqrt(zoom)"
              fill="#ff8400"
              pointer-events="none"
            />
          </g>
        </svg>
        <div class="zooms">
          <button aria-label="放大地图" @click="changeZoom(1.5)"><Plus /></button
          ><button aria-label="缩小地图" @click="changeZoom(1 / 1.5)"><Minus /></button
          ><button aria-label="恢复全景" @click="changeZoom(0.01)"><Focus /></button>
        </div>
      </div>
      <aside>
        <nav>
          <button
            v-for="[id, title, Icon] in modes"
            :key="id"
            :aria-pressed="mode === id"
            @click="switchMode(id)"
          >
            <component :is="Icon" :size="17" />{{ title }}
          </button>
        </nav>
        <p>{{ hints[mode] }}</p>
        <div class="entries" v-if="mode === 'pin'">
          <button v-for="s in sites" :key="s.id" :aria-pressed="s.id === selected" @click="select(s.id)">
            <b>{{ s.id }}</b>{{ s.campus }} · {{ s.name }}<Check v-if="s.id === selected" :size="16" />
          </button>
        </div>
        <template v-if="mode === 'road'"
          ><h3>道路调整</h3>
          <p>新增 {{ draft.roads.length }} 条 · 停用 {{ draft.closed.length }} 条</p>
          <button class="link" v-if="road.length" @click="road = []">
            取消绘制 · {{ road.length }} 个点
          </button>
          <button v-for="i in draft.closed" :key="i" class="link" @click="roadClick(i)">
            恢复道路 {{ i + 1 }}
          </button>
          <button v-for="(_, i) in draft.roads" :key="'custom' + i" class="link" @click="roadClick(i, true)">
            删除新增道路 {{ i + 1 }}
          </button></template
        >
        <template v-if="mode === 'block'">
          <select v-if="draft.buildings.length" v-model.number="building" aria-label="选择建筑">
            <option :value="-1">选择新增建筑</option>
            <option v-for="(b, i) in draft.buildings" :key="i" :value="i">{{ b.name }}</option>
          </select>
          <template v-if="current"
            ><label
              >名称<input :value="current.name" maxlength="20" @change="changeBuilding('name', $event)"
            /></label>
            <label v-for="key in ['width', 'depth', 'floors'] as const" :key="key"
              >{{ { width: '宽度（米）', depth: '纵深（米）', floors: '层数' }[key]
              }}<input
                type="number"
                :value="current[key]"
                :min="key === 'floors' ? 1 : 6"
                :max="key === 'floors' ? 14 : 80"
                @change="changeBuilding(key, $event)"
            /></label>
            <button class="link" @click="remove"><Trash2 :size="15" />删除建筑</button></template
          ></template
        >
        <footer>
          <p>发布后全校同步。系统检查路网连通性，请自行核对地物、桥梁和可通行区域。</p>
          <button class="link" @click="reset"><RotateCcw :size="14" />恢复默认布局</button>
        </footer>
      </aside>
    </section>
  </div>
</template>
<style scoped>
.editor {
  container-type: inline-size;
}
header,
.actions,
.link,
.zooms,
nav,
.entries button,
label {
  display: flex;
  align-items: center;
  gap: 9px;
}
header,
label {
  justify-content: space-between;
}
header {
  margin-bottom: 20px;
  flex-wrap: wrap;
}
h1 {
  font-size: clamp(26px, 3cqw, 40px);
  letter-spacing: -0.045em;
  margin-top: 5px;
}
section {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 318px;
  gap: 16px;
}
.stage,
aside {
  background: var(--paper);
  border: 1px solid var(--line);
  border-radius: 26px;
  overflow: hidden;
  position: relative;
}
.stage {
  min-height: 530px;
  display: grid;
  place-items: center;
  background:
    radial-gradient(ellipse at 30% 0%, light-dark(#f6fbff, #1d3448), transparent),
    light-dark(#d9e6f3, #121c29);
  --land: light-dark(#eef2f7, #223242);
  --grass: light-dark(#c8e4d5, #295049);
  --water: light-dark(#7fc8f0, #196496);
  --wall: light-dark(white, #677d92);
  --edge: light-dark(#a8b7c4, #9cafc0);
  --city: light-dark(#d8e1ea, #314455);
}
.plan {
  position: absolute;
  width: 100%;
  height: 100%;
  touch-action: none;
  cursor: crosshair;
  user-select: none;
}
.plan.pan {
  cursor: grab;
}
.lane {
  stroke: light-dark(#9cadbe, #8098ac);
  stroke-width: 6;
}
.lane.extra {
  stroke: #31b588;
}
.road .lane:hover,
.lane.closed {
  stroke: #f46551;
  stroke-dasharray: 10 6;
}
.vertex {
  fill: #117eef;
  stroke: white;
  stroke-width: 1.6;
  cursor: pointer;
}
.vertex:hover {
  fill: #fe9a20;
}
.pin circle {
  fill: #334961;
  stroke: #ffffff;
  stroke-width: 2.5;
}
.pin.selected circle,
.pin:hover circle {
  fill: #087df6;
  stroke-width: 4;
}
.pin {
  cursor: grab;
}
.zooms {
  position: absolute;
  right: 18px;
  bottom: 18px;
  background: var(--paper);
  border-radius: 22px;
  box-shadow: 0 4px 20px #1235;
  padding: 4px;
  gap: 0;
}
.zooms button {
  display: grid;
  place-items: center;
  width: 38px;
  height: 36px;
}
.zooms svg {
  width: 18px;
}
aside {
  padding: 19px;
  display: flex;
  flex-direction: column;
  gap: 13px;
}
nav {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 3px;
}
nav button {
  display: grid;
  justify-items: center;
  gap: 5px;
  font-size: 13px;
  padding: 9px 0;
  border-radius: 14px;
}
nav button[aria-pressed='true'],
.entries button[aria-pressed='true'] {
  color: var(--accent);
  background: color-mix(in srgb, var(--accent) 10%, transparent);
}
p,
.actions span {
  color: var(--muted);
  font-size: 13px;
  line-height: 1.65;
}
.entries {
  max-height: 360px;
  overflow: auto;
}
.entries button {
  font-weight: 540;
  width: 100%;
  border-radius: 14px;
  padding: 11px;
  text-align: left;
}
.entries b {
  background: var(--canvas);
  border-radius: 50%;
  width: 27px;
  line-height: 27px;
  text-align: center;
}
.entries svg {
  margin-left: auto;
}
footer {
  margin-top: auto;
  border-top: 1px solid var(--line);
  padding-top: 13px;
}
footer .link {
  margin-top: 12px;
}
label input {
  width: 60%;
}
.warning {
  padding: 14px;
  color: light-dark(#952b12, #ffc2ab);
  background: #ff650012;
  border-radius: 14px;
  margin-bottom: 15px;
}
@container (max-width:860px) {
  section {
    grid-template-columns: 1fr;
  }
  .stage {
    min-height: clamp(270px, 57cqw, 500px);
  }
  .actions {
    gap: 6px;
    flex-wrap: wrap;
  }
  .actions .btn {
    padding: 0 11px;
  }
  .zooms {
    bottom: 8px;
    right: 8px;
  }
  .zooms button {
    height: 30px;
    width: 32px;
  }
}
</style>
