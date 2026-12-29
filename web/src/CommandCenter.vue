<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import {
  ArrowUpRight,
  ChevronRight,
  Compass,
  Focus,
  Maximize,
  Minimize,
  Pause,
  Play,
  Sparkles,
  Waypoints,
  Radio,
  Boxes,
  ArrowDownLeft,
  ArrowUpRight as Outbound,
  Truck,
  Activity,
} from '@lucide/vue'
import { api, go, state, type Page } from './store'
import { useLive } from './station'
import { reducedMotion } from './theme'
import { load, type CampusSite } from './campusPins'
import { dormPoint, loadCampusMap } from './deliveryRoute'
import CampusLens from './CampusLens.vue'
import type { Flow } from './campusWorld'
type Trip = {
  site: number
  dest: number | null
  building: string
  stage: string
  count: number
  kind: string
}
type Feed = { time: string; kind: string; name: string }
type Live = { heat: number[][]; inbound: number[]; issues: number; feed: Feed[] }
const sites = ref<CampusSite[]>([]),
  trips = ref<Trip[]>([]),
  live = ref<Live>(),
  rev = ref(0),
  focus = ref(Number(/^site:(\d+)$/.exec(String(state.focus))?.[1]) || 0),
  north = ref(false)
const lens = ref<InstanceType<typeof CampusLens>>()
const { connected, error, sync } = useLive(async () => {
  const [overview, events, layout] = await Promise.all([
    api<{ sites: CampusSite[]; trips: Trip[] }>('/campus'),
    api<Live>('/live'),
    loadCampusMap(),
  ])
  sites.value = overview.sites
  trips.value = overview.trips
  live.value = events
  rev.value = layout.rev
  if (!sites.value.some((s) => s.id === focus.value)) focus.value = 0
})
const stamp = ref(Date.now()),
  root = ref<HTMLElement>(),
  full = ref(false),
  play = ref(false)
const clock = computed(() =>
  new Date(stamp.value).toLocaleTimeString('zh-CN', { hour12: false, timeZone: 'Asia/Shanghai' }),
)
const selected = computed(() => sites.value.find((s) => s.id === focus.value))
const labels = computed(() => Object.fromEntries(sites.value.map((s) => [s.id, s.name])))
const rank = computed(() =>
  sites.value
    .map((s) => ({ ...s, ...load(s) }))
    .sort((a, b) => b.percent - a.percent || b.waiting - a.waiting),
)
const flows = computed(() =>
  trips.value.flatMap((t): Flow[] => {
    if (t.stage === 'moving' && t.dest) return [{ from: t.site, to: t.dest, count: t.count }]
    const end = t.stage === 'onway' && dormPoint(t.building)
    return end ? [{ from: t.site, to: 0, count: t.count, end }] : []
  }),
)
const inTransit = computed(() =>
  trips.value.reduce((total, t) => total + (t.stage === 'moving' || t.stage === 'onway' ? t.count : 0), 0),
)
const unlocated = computed(() => inTransit.value - flows.value.reduce((n, t) => n + t.count, 0))
const alertSite = computed(() => rank.value.find((s) => s.level === 'alert'))
const metrics = computed(() => {
  const sum = (v: number[] | undefined) => v?.reduce((n, i) => n + i, 0) ?? 0
  const count = (k: 'used' | 'capacity' | 'waiting' | 'onDuty' | 'delivery') =>
    sum(sites.value.map((s) => s[k]))
  return [
    [ArrowDownLeft, '今日入库', sum(live.value?.inbound), '件', '#6cbaff'],
    [Outbound, '今日取件', sum(live.value?.heat.at(-1)), '件', '#46dfc7'],
    [Boxes, '在库包裹', count('used'), ' / ' + count('capacity'), '#ac9dfb'],
    [Truck, '在办配送', count('delivery'), '件', '#7ddaff'],
    [Activity, '排队人数', count('waiting'), '人', '#ffbc72'],
    [Radio, '在岗员工', count('onDuty'), '人', '#65dbb0'],
  ] as const
})
const hour = ref<number>()
const series = computed(() => [live.value?.inbound || [], live.value?.heat.at(-1) || []])
const maximum = computed(() => Math.max(1, ...series.value.flat()))
const x = (i: number) => 12 + (676 * i) / 23
const y = (n: number) => 107 - (94 * n) / maximum.value
const charts = computed(() =>
  series.value.map((arr) => arr.map((v, i) => (i ? 'L' : 'M') + x(i) + ' ' + y(v)).join(' ')),
)
function preview(e: PointerEvent) {
  const bounds = (e.currentTarget as SVGElement).getBoundingClientRect()
  hour.value = Math.max(
    0,
    Math.min(23, Math.round(((((e.clientX - bounds.left) * 700) / bounds.width - 12) * 23) / 676)),
  )
}
function select(id: number) {
  play.value = false
  north.value = false
  focus.value = focus.value === id ? 0 : id
}
function reset() {
  play.value = false
  north.value = false
  focus.value = 0
  lens.value?.reset()
}
function overhead() {
  play.value = false
  focus.value = 0
  north.value = !north.value
}
let step = 0
function run() {
  play.value = !play.value
  if (play.value) {
    north.value = false
    focus.value = 0
    step = stamp.value
  }
}
function changed() {
  full.value = document.fullscreenElement === root.value
}
async function toggle() {
  if (document.fullscreenElement) {
    await document.exitFullscreen()
    return
  }
  if (full.value) {
    full.value = false
    return
  }
  try {
    await root.value!.requestFullscreen()
  } catch {
    full.value = true
  }
}
function escape(e: KeyboardEvent) {
  if (e.key === 'Escape' && full.value && !document.fullscreenElement) full.value = false
}
function visit(view: Page, id = 0) {
  if (document.fullscreenElement) void document.exitFullscreen()
  go(view, view === 'assistant' ? 'ops:' + id : id ? 'site:' + id : 0)
}
const timer = window.setInterval(() => {
  stamp.value = Date.now()
  if (play.value && !document.hidden && stamp.value - step >= 8500) {
    step = stamp.value
    const i = sites.value.findIndex((s) => s.id === focus.value)
    focus.value = sites.value[i + 1]?.id || 0
  }
}, 1000)
onMounted(() => {
  document.addEventListener('fullscreenchange', changed)
  window.addEventListener('keydown', escape)
})
onUnmounted(() => {
  clearInterval(timer)
  document.removeEventListener('fullscreenchange', changed)
  window.removeEventListener('keydown', escape)
})
</script>
<template>
  <div ref="root" class="command" :class="{ full }">
    <header>
      <div>
        <small>湖北工程学院　/　校园物流</small>
        <h1>运营指挥中心</h1>
      </div>
      <div class="controls">
        <span :class="{ online: connected && !error }">{{
          error ? '同步异常' : connected ? '实时同步' : '定时同步'
        }}</span><time>{{ clock }}</time>
        <button @click="visit('lab', alertSite?.id)"><Waypoints :size="16" />调度实验室</button>
        <button :aria-label="full ? '退出全屏' : '全屏展示'" @click="toggle">
          <component :is="full ? Minimize : Maximize" :size="17" />
        </button>
      </div>
    </header>
    <p v-if="error" role="alert">{{ error }} <button @click="sync">重新加载</button></p>
    <section v-if="live" class="metrics">
      <div v-for="[icon, title, value, unit, color] in metrics" :key="title">
        <span><component :is="icon" :size="16" :style="{ color }" />{{ title }}</span>
        <strong>{{ value.toLocaleString() }}</strong><small>{{ unit }}</small>
      </div>
    </section>
    <div class="grid">
      <section class="ranking">
        <h2>
          库位负荷 <small>{{ sites.length }} 站</small>
        </h2>
        <div class="rows">
          <button
            v-for="s in rank"
            :key="s.id"
            :class="s.level"
            :aria-pressed="focus === s.id"
            @click="select(s.id)"
          >
            <b>{{ s.id }}</b>
            <div>
              <span>{{ s.name }}</span><i><u :style="{ width: Math.min(s.percent, 100) + '%' }"></u></i>
            </div>
            <em>{{ s.percent }}%</em>
          </button>
        </div>
      </section>
      <section class="scene">
        <CampusLens
          v-if="live"
          ref="lens"
          :rev="rev"
          :labels="labels"
          :loads="sites"
          :paths="flows"
          :focus="focus"
          :north="north"
          :rotate="play && !reducedMotion"
          night
          @manual="play = false"
          @select="select"
        />
        <div v-else class="empty">正在载入校园…</div>
        <div class="scene-tools">
          <button :aria-pressed="play" @click="run">
            <component :is="play ? Pause : Play" :size="13" />{{ play ? '暂停巡览' : '自动巡览' }}</button
          ><button aria-label="正北俯视" :aria-pressed="north" @click="overhead">
            <Compass :size="16" /></button
          ><button aria-label="恢复全景" @click="reset"><Focus :size="16" /></button>
        </div>
        <button class="location" @click="visit('campus', focus)">
          {{ selected ? selected.campus + ' · ' + selected.name : '校园全景' }}<ArrowUpRight :size="14" />
        </button>
        <div class="legend" v-if="selected">
          {{ selected.used }} / {{ selected.capacity }} 件　·　排队 {{ selected.waiting }} 人　·　在岗
          {{ selected.onDuty }} 人
        </div>
        <div v-else class="legend">
          <i />配送 <i />调拨
          <span
            >在途 {{ inTransit }} 件{{ unlocated ? '（含 ' + unlocated + ' 件未定位）' : '' }} ·
            车辆位置模拟</span
          >
        </div>
      </section>
      <section class="feed">
        <h2>
          业务动态 <small>最近 {{ live?.feed.length || 0 }} 条</small>
        </h2>
        <div class="list">
          <div v-for="(item, i) in live?.feed" :key="i">
            <b :class="{ pickup: item.kind === '取件' }">{{ item.kind }}</b><span>{{ item.name }}</span
            ><time>{{ item.time.slice(11, 16) }}</time>
          </div>
          <div v-if="!live?.feed.length" class="empty">暂无动态</div>
        </div>
      </section>
      <section class="trend">
        <h2>
          今日吞吐 <small><i />入库 <i />取件</small>
        </h2>
        <div class="plot">
          <svg
            viewBox="0 0 700 120"
            preserveAspectRatio="none"
            role="img"
            aria-label="今日逐小时入库及取件量"
            @pointermove="preview"
            @pointerleave="hour = undefined"
          >
            <defs>
              <linearGradient id="arrival" x2="0" y2="1">
                <stop stop-color="#55afff" stop-opacity=".32" />
                <stop offset="1" stop-color="#55afff" stop-opacity="0" />
              </linearGradient>
            </defs>
            <path v-for="n in [13, 44, 76, 108]" :key="n" :d="'M12 ' + n + 'H688'" stroke="#a8d7ff1b" />
            <path v-if="charts[0]" :d="charts[0] + ' L688 108H12Z'" fill="url(#arrival)" />
            <path
              v-for="(line, i) in charts"
              :key="i"
              :d="line"
              :stroke="i ? '#52d6c6' : '#67b9ff'"
              fill="none"
              stroke-width="2.5"
              vector-effect="non-scaling-stroke"
              stroke-linejoin="round"
            />
            <path
              v-if="hour !== undefined"
              :d="'M' + x(hour) + ' 5V108'"
              stroke="#ffffff90"
              stroke-dasharray="4 3"
            />
          </svg>
          <div v-if="hour !== undefined" class="tip">
            {{ hour }} 时　入库 {{ series[0][hour] }}　取件 {{ series[1][hour] }}
          </div>
        </div>
        <div class="axis">
          <span v-for="n in ['00', '04', '08', '12', '16', '20', '23']" :key="n">{{ n }} 时</span>
        </div>
      </section>
      <section class="signal">
        <h2>
          运营提醒
          <button @click="visit('assistant', focus)">
            <Sparkles :size="15" />{{ focus ? '本站' : '全校' }} AI 简报
          </button>
        </h2>
        <button
          class="notice"
          @click="alertSite ? visit('lab', alertSite.id) : visit('insights', rank[0]?.id)"
        >
          <div>
            <strong>{{ alertSite ? alertSite.name + ' · 容量预警' : '暂无容量预警' }}</strong>
            <p>
              {{
                alertSite
                  ? '已用 ' +
                    alertSite.percent +
                    '%，剩余 ' +
                    (alertSite.capacity - alertSite.used) +
                    ' 个货位。查看调拨建议。'
                  : '查看各站客流预测和容量变化。'
              }}
            </p>
          </div>
          <ChevronRight :size="17" />
        </button>
        <button class="cases" @click="visit('issues')">
          待处理异常 <b>{{ live?.issues || 0 }}</b><ChevronRight :size="16" />
        </button>
      </section>
    </div>
  </div>
</template>
<style scoped>
.command {
  container-type: inline-size;
  --muted: #a7bdd4;
  --stroke: #96c1fc1c;
  --sky: #71bcff;
  --mint: #50dbc6;
  color: #eff7ff;
  color-scheme: dark;
  min-width: 0;
  background: radial-gradient(ellipse at 60% 0, #16355599, transparent 70%), #071321;
  border-radius: 31px;
  padding: clamp(16px, 2.1vw, 39px);
  font-variant-numeric: tabular-nums;
  box-shadow: 0 12px 38px #00163316;
}
.command.full {
  position: fixed;
  z-index: 80;
  inset: 0;
  overflow: auto;
  border-radius: 0;
}
:global(html:has(.command.full)) {
  overflow: hidden;
}
section {
  background: linear-gradient(120deg, #98d0ff0c, #a7c8fc04), #0e1e30;
  border: 1px solid var(--stroke);
  border-radius: 22px;
  min-width: 0;
  padding: clamp(15px, 1.5cqw, 26px);
}
header,
h2,
.controls,
button,
.metrics span,
.legend,
.scene-tools,
.axis,
.list > div,
.rows button,
.cases {
  display: flex;
  align-items: center;
  gap: 9px;
}
header,
h2,
.axis,
.notice {
  justify-content: space-between;
}
header {
  margin-bottom: 22px;
  flex-wrap: wrap;
}
h1 {
  font-size: clamp(25px, 2.2cqw, 42px);
  font-weight: 630;
  letter-spacing: -0.045em;
}
header small {
  letter-spacing: 0.17em;
  color: var(--sky);
  font-size: 12px;
}
.controls {
  gap: 12px;
  flex-wrap: wrap;
}
.controls span {
  font-size: 12px;
  color: var(--muted);
}
.controls span:before {
  content: '';
  width: 6px;
  height: 6px;
  background: #efb168;
  box-shadow: 0 0 0 5px #efb16813;
  display: inline-block;
  margin-right: 9px;
  border-radius: 50%;
  vertical-align: 2px;
}
.controls .online:before {
  background: var(--mint);
  box-shadow: 0 0 0 5px #50dbc614;
}
.controls time {
  font-size: 20px;
  margin-right: 8px;
}
.controls button,
h2 button,
.scene-tools button,
.location {
  background: #89bcf413;
  border: 1px solid var(--stroke);
  font-size: 13px;
  padding: 9px 13px;
  border-radius: 30px;
  justify-content: center;
}
.controls button:last-child,
.scene-tools button:not(:first-child) {
  width: 36px;
  padding-inline: 0;
}
button:hover,
button[aria-pressed='true'] {
  background: #7abeff1f;
}
.metrics {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  margin-bottom: 14px;
  padding: 18px 0;
}
.metrics div {
  padding: 0 1.9cqw;
  border-right: 1px solid var(--stroke);
}
.metrics div:last-child {
  border: 0;
}
.metrics span {
  color: #bfcee3;
  font-size: 13px;
  margin-bottom: 6px;
}
.metrics strong {
  font-size: clamp(24px, 2.45cqw, 42px);
  font-weight: 560;
  letter-spacing: -0.04em;
}
small {
  font-size: 12px;
  color: var(--muted);
  font-weight: 450;
}
.metrics small {
  margin-left: 6px;
}
.grid {
  display: grid;
  gap: 14px;
  grid-template-columns: minmax(218px, 1.1fr) 3.7fr minmax(207px, 1fr);
  grid-template-areas: 'rank scene feed' 'trend trend signal';
  grid-template-rows: minmax(370px, 43svh) auto;
}
.full .grid {
  grid-template-rows: minmax(380px, calc(100svh - 488px)) auto;
}
.scene {
  grid-area: scene;
  position: relative;
  padding: 0;
  overflow: hidden;
}
.ranking {
  grid-area: rank;
}
.trend {
  grid-area: trend;
}
.signal {
  grid-area: signal;
}
.feed {
  grid-area: feed;
}
h2 {
  font-size: 16px;
  font-weight: 570;
  min-height: 26px;
}
.scene-tools,
.legend,
.location,
.tip {
  position: absolute;
  z-index: 2;
}
.scene-tools,
.location {
  top: 14px;
}
.scene-tools {
  right: 14px;
  gap: 5px;
}
.scene-tools button,
.location,
.legend,
.tip {
  background: #101f32ca;
  backdrop-filter: blur(16px);
  border: 1px solid #c3dcff20;
  border-radius: 22px;
  font-size: 12px;
  padding: 8px 11px;
}
.location {
  left: 14px;
  max-width: 51%;
  text-align: left;
}
.legend {
  bottom: 14px;
  left: 14px;
  color: #d8eaff;
  pointer-events: none;
  flex-wrap: wrap;
}
.legend span {
  opacity: 0.8;
}
.legend i,
h2 i {
  width: 7px;
  height: 7px;
  display: inline-block;
  border-radius: 50%;
  background: #57bcff;
}
.legend i + i {
  background: #b58aff;
}
h2 i + i {
  background: var(--mint);
  margin-left: 8px;
}
.rows,
.list {
  height: calc(100% - 30px);
  overflow: auto;
  scrollbar-width: thin;
  display: flex;
  flex-direction: column;
  justify-content: space-evenly;
}
.rows button {
  flex: 1 0 43px;
  text-align: left;
  width: 100%;
  padding: 3px;
  border-radius: 12px;
}
.rows button > div {
  flex: 1;
  min-width: 0;
}
.rows b {
  border-radius: 7px;
  font-size: 11px;
  width: 22px;
  line-height: 22px;
  text-align: center;
  background: #a7dffb16;
  color: #acc4dc;
}
.rows span,
.list span {
  font-size: 13px;
  display: block;
  white-space: nowrap;
  text-overflow: ellipsis;
  overflow: hidden;
}
.rows em {
  font-size: 13px;
  font-style: normal;
  color: var(--level);
}
.rows button {
  --level: #57d7b9;
}
.rows .alert {
  --level: #ff8383;
}
.rows .busy {
  --level: #ffc272;
}
.rows i,
.rows u {
  display: block;
  height: 3px;
  border-radius: 8px;
  background: #dbeaff16;
  margin-top: 7px;
}
.rows u {
  background: var(--level);
}
.list > div {
  flex: 1 0 36px;
  border-bottom: 1px solid var(--stroke);
  gap: 7px;
}
.list > div:last-child {
  border: none;
}
.list b {
  color: var(--sky);
  background: #46aaff12;
  border-radius: 7px;
  padding: 4px 6px;
  font-size: 11px;
  white-space: nowrap;
}
.list .pickup {
  color: var(--mint);
  background: #45ffc310;
}
.list time {
  margin-left: auto;
  color: var(--muted);
  font-size: 12px;
}
.plot {
  position: relative;
  height: 124px;
  margin-top: 10px;
}
.plot svg {
  width: 100%;
  height: 100%;
}
.tip {
  right: 0;
  top: 0;
  pointer-events: none;
}
.axis {
  color: var(--muted);
  font-size: 11px;
}
.signal h2 {
  flex-wrap: wrap;
}
.signal h2 button {
  font-size: 12px;
  padding: 6px 9px;
  color: #c5bdff;
  background: #9878ff1a;
}
.notice,
.cases {
  width: 100%;
  text-align: left;
  font-size: 13px;
  border-radius: 12px;
}
.notice {
  margin-top: 14px;
  padding: 12px;
  background: #ffffff06;
  line-height: 1.55;
}
.notice strong {
  font-size: 14px;
  color: #ffcd90;
}
.notice p {
  font-size: 12px;
  color: var(--muted);
  margin: 4px 0 0;
}
.cases {
  padding: 12px 4px 0;
  color: var(--muted);
}
.cases b {
  margin-left: auto;
  color: #e3f2ff;
}
.empty {
  display: grid;
  place-items: center;
  color: var(--muted);
  height: 100%;
}
@container (min-width:1050px) {
  .grid {
    grid-template-columns: minmax(228px, 1.12fr) 2.25fr 1.46fr minmax(215px, 1fr);
    grid-template-areas: 'rank scene scene feed' 'trend trend signal signal';
  }
}
@container (max-width:1049px) {
  .grid,
  .full .grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-areas: 'scene scene' 'rank feed' 'trend signal';
    grid-template-rows: 390px 370px auto;
  }
  .metrics {
    grid-template-columns: repeat(3, 1fr);
    row-gap: 18px;
  }
  .metrics div {
    padding: 0 3cqw;
  }
  .metrics div:nth-child(3) {
    border: none;
  }
}
@container (max-width:620px) {
  .grid,
  .full .grid {
    grid-template-columns: 1fr;
    grid-template-areas: 'scene' 'signal' 'trend' 'rank' 'feed';
    grid-template-rows: 310px auto auto 360px 360px;
  }
  .metrics span {
    font-size: 11px;
    gap: 4px;
  }
  .metrics span svg {
    width: 13px;
  }
  .metrics strong {
    font-size: 21px;
  }
  .metrics small {
    font-size: 10px;
    margin-left: 3px;
  }
  .controls time {
    font-size: 15px;
    margin: 0;
  }
  .controls {
    gap: 8px;
  }
  .controls button {
    padding: 8px;
    font-size: 12px;
  }
  .controls span {
    margin-left: 5px;
    font-size: 11px;
  }
  .location {
    top: 54px;
    left: 9px;
  }
  .legend {
    left: 7px;
    right: 7px;
    bottom: 8px;
    font-size: 10px;
    gap: 5px;
  }
  .scene-tools {
    top: 9px;
    right: 9px;
  }
  .axis {
    font-size: 10px;
  }
  .command header {
    margin-bottom: 14px;
  }
  .metrics div {
    padding: 0 1.5cqw;
  }
  .metrics span svg {
    display: none;
  }
}
@container (max-width:375px) {
  .controls time {
    display: none;
  }
  .metrics strong {
    font-size: 19px;
  }
  .metrics small {
    display: block;
    margin: 0;
  }
  .metrics span {
    font-size: 11px;
  }
  .axis span:nth-child(even) {
    display: none;
  }
}
</style>
