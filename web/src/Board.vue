<script setup lang="ts">
import RollingNumber from './RollingNumber.vue'
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { PackagePlus, PackageCheck, Boxes, Truck, Maximize, Minimize, Radio, ChevronRight } from '@lucide/vue'
import { api, go, state, type Report } from './store'
import { useLive } from './station'
import Spark from './Spark.vue'
interface Live {
  capacities: Record<string, number>
  heat: number[][]
  inbound: number[]
  feed: { time: string; kind: string; name: string; shelf: string }[]
  issues: number
  zones: Record<string, number>
}
const report = ref<Report>(state.report!),
  live = ref<Live>(),
  screen = ref<HTMLElement>(),
  full = ref(false)
const { connected, error } = useLive(async () => {
  const [a, b] = await Promise.all([api<Report>('/dashboard'), api<Live>('/live')])
  report.value = a
  live.value = b
})
const stamp = ref(new Date()),
  clock = setInterval(() => (stamp.value = new Date()), 1000)
const max = computed(() => Math.max(...(live.value?.heat.flat() || []), 1))
const clockText = computed(() =>
  stamp.value.toLocaleTimeString('zh-CN', { timeZone: 'Asia/Shanghai', hour12: false }),
)
const metrics = computed(() => {
  const { stats: s, trend: t } = report.value
  return [
    [PackagePlus, '今日入库', s.receivedToday, '#5ab0ff', t.map((v) => v.received)],
    [PackageCheck, '今日取件', s.pickedToday, '#4edab4', t.map((v) => v.picked)],
    [Boxes, '在库待取', s.awaiting, '#ac92ff', null],
    [Truck, '今日寄件', s.todayOrders, '#ffae5c', t.map((v) => v.orders)],
  ] as const
})
const limit = computed(
  () => Math.ceil(Math.max(1, ...report.value.trend.flatMap((v) => [v.received, v.picked])) / 40) * 40,
)
const chart = computed(() =>
  (['received', 'picked'] as const).map((key, i) => {
    const dots = report.value.trend.map((v, n) => ({
      x: 46 + n * 97,
      y: 184 - (v[key] * 160) / limit.value,
      n: v[key],
    }))
    const line = dots
      .map((d, i) =>
        i
          ? 'C' + (d.x - 49) + ' ' + dots[i - 1].y + ' ' + (d.x - 49) + ' ' + d.y + ' ' + d.x + ' ' + d.y
          : 'M' + d.x + ' ' + d.y,
      )
      .join(' ')
    return { key, line, dots, tone: i ? '#56d9bb' : '#5ab0ff' }
  }),
)
async function toggle() {
  if (document.fullscreenElement) await document.exitFullscreen()
  else if (full.value) full.value = false
  else {
    try {
      await screen.value?.requestFullscreen()
    } catch {
      full.value = true
    }
  }
}
function fsChange() {
  full.value = !!document.fullscreenElement
}
function escape(e: KeyboardEvent) {
  if (e.key === 'Escape') full.value = false
}
onMounted(() => {
  document.addEventListener('fullscreenchange', fsChange)
  window.addEventListener('keydown', escape)
})
onUnmounted(() => {
  clearInterval(clock)
  document.removeEventListener('fullscreenchange', fsChange)
  window.removeEventListener('keydown', escape)
})
</script>
<template>
  <div class="screen" ref="screen" :class="{ full }">
    <header>
      <div class="logo"><Radio :size="22" /></div>
      <h2>全站 · 运营实况</h2>
      <small :class="{ ok: connected && !error }">{{
        error ? '同步失败' : connected ? '实时同步' : '定时同步'
      }}</small><time>{{ clockText }}</time>
      <button class="campus-link" @click="go('command')">指挥中心</button>
      <button class="campus-link" @click="go('campus')">校园全景</button>
      <button class="icon-btn" @click="toggle" :title="full ? '退出全屏' : '全屏展示'">
        <component :is="full ? Minimize : Maximize" :size="18" />
      </button>
    </header>
    <div class="counters">
      <div
        v-for="[icon, name, value, tone, trend] in metrics"
        :key="name"
        class="tile"
        :style="{ color: tone }"
      >
        <div><component :is="icon" :size="17" />{{ name }}</div>
        <strong><RollingNumber :value="value" /></strong> {{ name === '今日寄件' ? '单' : '件' }}
        <Spark v-if="trend" :values="[...trend]" class="micro" />
        <span v-else class="late">超期 {{ report.stats.overdue }}</span>
      </div>
    </div>
    <div class="panels">
      <section>
        <h3>
          近七天包裹流量 <span>●　入库　　<span>●　取件</span></span>
        </h3>
        <svg class="graph" viewBox="0 0 660 216">
          <g v-for="i in 5" :key="i">
            <path :d="'M46 ' + (i * 40 - 16) + ' H630'" stroke="#ffffff15" stroke-dasharray="4 4" />
            <text x="21" :y="i * 40 - 12">{{ (limit * (5 - i)) / 4 }}</text>
          </g>
          <g v-for="series in chart" :key="series.key">
            <defs>
              <linearGradient :id="series.key" x1="0" y1="0" x2="0" y2="1">
                <stop :stop-color="series.tone" stop-opacity=".22" />
                <stop offset="1" :stop-color="series.tone" stop-opacity="0" />
              </linearGradient>
            </defs>
            <path :d="series.line + ' V184 H46Z'" :fill="'url(#' + series.key + ')'" />
            <path :d="series.line" fill="none" :stroke="series.tone" stroke-width="3" />
            <circle
              v-for="d in series.dots"
              :key="d.x"
              :cx="d.x"
              :cy="d.y"
              r="4"
              fill="#151e31"
              :stroke="series.tone"
              stroke-width="2"
            >
              <title>{{ series.key === 'picked' ? '取件' : '入库' }} {{ d.n }} 件</title>
            </circle>
          </g>
          <text v-for="(v, i) in report.trend" :key="v.label" :x="46 + i * 97" y="209">{{ v.label }}</text>
        </svg>
      </section>
      <section>
        <h3>
          库区负载 <button @click="go('warehouse')">查看仓库<ChevronRight :size="14" /></button>
        </h3>
        <div class="capacity">
          <div v-for="(z, i) in Object.keys(live?.capacities || {})" :key="z" class="zone">
            <b>{{ z }} 区</b>
            <div>
              <i
                :style="{
                  width: Math.min(100, ((live?.zones[z] || 0) / (live?.capacities[z] || 1)) * 100) + '%',
                  background: ['#58acfc', '#ffd085', '#56d9bb', '#f095a7', '#a889ff', '#65cbff'][i],
                }"
              ></i>
            </div>
            <span>{{ live?.zones[z] || 0 }} / {{ live?.capacities[z] }}</span>
          </div>
        </div>
      </section>
      <section class="thermal">
        <h3>取件热力图 <small>近 7 天 · 按小时</small></h3>
        <div class="heat">
          <div class="cells" v-for="(row, i) in live?.heat" :key="i">
            <label>{{ report.trend[i].label }}</label>
            <i
              v-for="(n, h) in row"
              :key="h"
              :title="report.trend[i].date + ' ' + h + ' 时 ' + n + ' 件'"
              :style="{
                background: n
                  ? 'rgba(255,142,78,' + (0.2 + 0.8 * Math.pow(n / max, 0.45)) + ')'
                  : '#ffffff0c',
              }"
            ></i>
          </div>
          <div class="cells hours">
            <label></label
            ><span v-for="i in 24" :key="i">{{
              (i - 1) % 3 === 0 ? String(i - 1).padStart(2, '0') : ''
            }}</span>
          </div>
        </div>
      </section>
      <section>
        <h3>
          站点动态
          <button @click="go('issues')">未结异常 {{ live?.issues || 0 }}<ChevronRight :size="14" /></button>
        </h3>
        <div v-for="(e, i) in live?.feed.slice(0, 5)" :key="i" class="event">
          <em :class="{ out: e.kind === '取件' }">{{ e.kind }}</em><b>{{ e.name }}</b
          ><span>{{ e.shelf }}</span
          ><time>{{ e.time.slice(11, 19) }}</time>
        </div>
        <div v-if="!live?.feed.length" class="empty">暂无业务记录</div>
      </section>
    </div>
  </div>
</template>
<style scoped>
.campus-link {
  color: var(--accent);
  font-size: 13px;
  white-space: nowrap;
}
@media (max-width: 740px) {
  .campus-link {
    display: none;
  }
}
.screen {
  --gap: clamp(12px, 1.25vw, 26px);
  border-radius: 20px;
  background: radial-gradient(ellipse at 22% 0, #253550, transparent 52%), #101624;
  color: #f6f8ff;
  padding: clamp(15px, 1.65vw, 30px);
  font-variant-numeric: tabular-nums;
  container-type: inline-size;
}
.screen.full {
  position: fixed;
  inset: 0;
  z-index: 60;
  overflow: auto;
  border-radius: 0;
  display: flex;
  flex-direction: column;
}
header,
.tile div,
h3,
h3 button,
.event,
.zone {
  display: flex;
  align-items: center;
  gap: 10px;
}
header {
  margin-bottom: 20px;
}
header time {
  font-size: 22px;
  font-weight: 580;
  margin-left: auto;
  letter-spacing: 0.035em;
}
header small {
  font-size: 11px;
  color: #ffb785;
}
header small.ok {
  color: #53d7b3;
}
header small:before {
  content: '';
  display: inline-block;
  background: currentColor;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  margin-right: 6px;
  box-shadow: 0 0 10px currentColor;
}
.logo {
  color: #71b8ff;
}
.icon-btn {
  background: #ffffff0a;
  color: #d8e0f4;
}
.counters,
.panels {
  display: grid;
  gap: var(--gap);
  grid-template-columns: repeat(4, minmax(0, 1fr));
}
.tile,
section {
  padding: clamp(15px, 1.8cqw, 34px);
  border-radius: 15px;
  border: 1px solid #ffffff13;
  background: #ffffff09;
  min-width: 0;
}
.tile {
  position: relative;
  font-size: 12px;
}
.tile div {
  margin-bottom: 10px;
  font-size: 14px;
  color: #c6d1e5;
}
.tile strong {
  color: white;
  font-size: clamp(26px, 2.9cqw, 52px);
  line-height: 1.2;
  letter-spacing: -0.04em;
  margin-right: 4px;
}
.micro,
.late {
  position: absolute;
  right: 8%;
  width: 31%;
  bottom: 18%;
  height: 35%;
}
.late {
  width: auto;
  height: auto;
  background: #ffffff0d;
  padding: 3px 8px;
  border-radius: 6px;
}
.panels {
  flex: 1;
  margin-top: var(--gap);
  grid-template-columns: minmax(0, 1.68fr) minmax(295px, 1fr);
}
section {
  display: flex;
  flex-direction: column;
}
h3 {
  justify-content: space-between;
  font-size: clamp(15px, 1.5cqw, 21px);
  margin-bottom: 15px;
}
h3 span {
  color: #5ab0ff;
  font-weight: 400;
  font-size: 12px;
}
h3 span span {
  color: #56d9bb;
}
h3 button,
h3 small {
  color: #aab7cf;
  gap: 3px;
  font-size: 12px;
  font-weight: 400;
}
.graph {
  width: 100%;
  margin: auto;
  max-height: 35vh;
}
.graph text {
  font-size: 13px;
  text-anchor: middle;
  fill: #9faec6;
}
.capacity,
.heat {
  display: flex;
  flex-direction: column;
  gap: 13px;
  flex: 1;
  justify-content: space-around;
}
.zone {
  gap: 16px;
  font-size: 13px;
}
.zone div {
  flex: 1;
  background: #ffffff0c;
  border-radius: 5px;
  height: 8px;
}
.zone i {
  display: block;
  height: 100%;
  border-radius: 5px;
}
.zone span,
.event time,
.event span {
  color: #aab6ce;
  font-size: 12px;
}
.zone span {
  min-width: 61px;
  text-align: right;
}
.heat {
  gap: 6px;
}
.cells {
  display: grid;
  grid-template-columns: 36px repeat(24, 1fr);
  gap: 5px;
  flex: 1;
  color: #aabbcf;
  align-items: center;
}
.cells label,
.hours {
  font-size: 11px;
}
.cells i {
  display: block;
  min-height: 16px;
  height: 100%;
  border-radius: 4px;
}
.cells i:hover {
  outline: 1px solid #fff;
}
.event {
  border-bottom: 1px solid #ffffff0f;
  padding: 9px 0;
  font-size: 13px;
  flex: 1;
}
.event:last-child {
  border: 0;
}
.event time {
  margin-left: auto;
}
.event b {
  font-weight: 450;
}
.event em {
  font-style: normal;
  background: #529fff22;
  color: #81c8ff;
  padding: 2px 7px;
  font-size: 12px;
  border-radius: 6px;
}
.event em.out {
  background: #5ad7bc20;
  color: #66dabb;
}
@container (max-width:760px) {
  .counters {
    grid-template-columns: 1fr 1fr;
  }
  .panels {
    grid-template-columns: 1fr;
  }
  header time {
    font-size: 14px;
  }
  .thermal {
    overflow: auto;
  }
  .heat {
    min-width: 415px;
  }
  .graph text {
    font-size: 17px;
  }
}
@container (max-width:480px) {
  header small,
  .logo {
    display: none;
  }
  header h2 {
    font-size: 14px;
  }
  .late {
    display: none;
  }
  .graph text {
    font-size: 20px;
  }
  .event span {
    display: none;
  }
  .tile div {
    font-size: 12px;
  }
  .tile {
    padding: 12px;
  }
  .tile strong {
    font-size: 23px;
  }
  .micro {
    width: 26%;
    height: 31%;
  }
}
</style>
