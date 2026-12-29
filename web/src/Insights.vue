<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  Sparkles,
  ArrowDownToLine,
  ArrowUpRight,
  BellRing,
  CalendarDays,
  ChartSpline,
  ChevronDown,
  CircleHelp,
  Clock3,
  FileText,
  MapPin,
  RefreshCw,
  Warehouse,
} from '@lucide/vue'
import { api, can, go, state } from './store'
import { useLive } from './station'
import OpsCenter from './OpsCenter.vue'
import Modal from './Modal.vue'
import RollingNumber from './RollingNumber.vue'

type Day = {
  date: string
  people: number
  received: number
  picked: number
  incoming: number
  outgoing: number
  closed: number
  net: number
}
type Forecast = {
  date: string
  day: number
  people: number | null
  hours: number[]
  peak: number | null
  baseline: number | null
  weekday: number | null
}
type Insight = {
  site: number
  name: string
  sites: { id: number; name: string }[]
  at: string
  today: string
  used: number
  capacity: number
  net: number | null
  daysToFull: number | null
  risk: 'high' | 'medium' | 'low' | 'unknown'
  outlook: string
  overdue: number
  eligible: number
  daily: Day[]
  sampleDays: number
  forecast: Forecast[]
  validation: { n: number; weekday: number | null; baseline: number | null; seasonal: boolean }
  actions: string[]
  report: string
  locker: number
  moving: number
  delivery: number
  issues: number
  open: number
  slow: number
  stale: number
  lateBoxes: number
  rating: number | null
  votes: number
}

const site = ref(
  Number(/^site:(\d+)/.exec(String(state.focus))?.[1]) || (state.admin ? 1 : state.user.site),
)
const studio = ref(state.admin && state.focus === 'studio')
function detail(id: number) {
  studio.value = false
  if (id && id !== site.value) site.value = id
  else void sync()
  window.scrollTo(0, 0)
}
const result = ref<Insight>()
const selected = ref(0)
const method = ref(false)
const day = computed(() => result.value?.forecast[selected.value])
const data = computed(() => (result.value?.site === site.value ? result.value : undefined))
const riskLabels = { high: '高风险', medium: '需关注', low: '平稳', unknown: '待观察' }
const weekdays = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']
const numeric = (x: number | null) => (x == null ? '—' : x.toLocaleString('zh-CN'))
const signed = (x: number | null) => (x != null && x > 0 ? '+' + numeric(x) : numeric(x))
const hr = (h: number) => String(h).padStart(2, '0') + ':00'
const shortDate = (d: string) => d.slice(5).replace('-', '/')
const ratio = computed(() => (data.value ? data.value.used / Math.max(1, data.value.capacity) : 0))
const stats = computed(() => {
  if (!data.value) return []
  const { received, picked, people, net } = data.value.daily[0]
  return [
    ['入库件数', numeric(received)],
    ['签收件数', numeric(picked)],
    ['到站人数', numeric(people)],
    ['库存变化', signed(net)],
  ]
})
const { error, sync } = useLive(async () => {
  if (studio.value) return
  const id = site.value
  try {
    const next = await api<Insight>('/insights?site=' + id)
    if (id === site.value) result.value = next
  } catch (e) {
    if (id === site.value) {
      result.value = undefined
      throw e
    }
  }
})
watch(site, () => {
  selected.value = 0
  error.value = ''
  void sync()
})
const inspected = ref<number>()
watch(selected, () => {
  inspected.value = undefined
})
const cursor = computed(() => inspected.value ?? day.value?.peak ?? 0)
const hourMarks = [0, 6, 12, 18, 23]
// Keep the first and last data points away from the chart edge. Interpolate
// only between neighbouring observations, without overshooting either point.
const plot = computed(() => {
  const hours = day.value?.hours ?? []
  const top = Math.max(1, ...hours)
  const points = hours.map((n, i) => ({ x: (1000 * i) / 23, y: 125 - (108 * n) / top }))
  const curve = points
    .map((p, i) => {
      if (!i) return 'M' + p.x + ' ' + p.y
      const prev = points[i - 1]
      const x = (prev.x + p.x) / 2
      return 'C' + x + ' ' + prev.y + ' ' + x + ' ' + p.y + ' ' + p.x + ' ' + p.y
    })
    .join(' ')
  return { points, curve }
})
function inspect(ev: PointerEvent) {
  const rect = (ev.currentTarget as HTMLElement).getBoundingClientRect()
  inspected.value = Math.max(0, Math.min(23, Math.round((23 * (ev.clientX - rect.left)) / rect.width)))
}
function download() {
  if (!data.value) return
  const link = document.createElement('a')
  const snapshot = data.value
  link.href = URL.createObjectURL(
    new Blob(['\uFEFF', snapshot.report.replaceAll('\n', '\r\n')], { type: 'text/plain;charset=utf-8' }),
  )
  link.download =
    '栖递-运营日报-' + snapshot.name.replace(/[\\/:*?"<>|]/g, '-') + '-' + snapshot.today + '.txt'
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 1500)
}
</script>

<template>
  <OpsCenter v-if="studio" @detail="detail" />
  <section class="insights" v-else>
    <div class="page-heading">
      <div class="insight-start">
        <h1>运营洞察</h1>
        <button class="enter-center" v-if="state.admin" @click="studio = true">
          <Sparkles :size="15" />智能运营
        </button>
      </div>
      <div class="tools">
        <label class="location" v-if="result && result.sites.length > 1">
          <MapPin :size="16" />
          <select v-model="site" aria-label="洞察站点">
            <option v-for="s in result.sites" :key="s.id" :value="s.id">{{ s.name }}</option>
          </select>
        </label>
        <span class="location" v-else-if="data"><MapPin :size="16" />{{ data.name }}</span>
        <button class="btn primary" @click="download" :disabled="!data">
          <ArrowDownToLine :size="16" />下载日报
        </button>
      </div>
    </div>
    <div class="card error-pane" v-if="error" role="alert">
      {{ error }} <button class="link" @click="sync"><RefreshCw :size="14" />重新加载</button>
      <button v-if="state.admin && site !== 1" class="link" @click="site = 1">返回主站</button>
    </div>
    <div v-else-if="!data || !day" class="loading-panel" aria-label="正在读取站点记录"></div>
    <div v-else class="layout" :key="site">
      <section class="card forecast">
        <div class="title">
          <h2><ChartSpline :size="19" />未来 7 天客流</h2>
          <button class="link" @click="method = true">预测依据<CircleHelp :size="15" /></button>
        </div>
        <template v-if="day.people !== null">
          <div class="forecast-lead">
            <div>
              <span
                >{{ selected === 0 ? '明天' : shortDate(day.date) }}预计到站
                <span class="estimate-method"
                  >· {{ data.validation.seasonal ? '同星期加权' : '14 日均值' }}</span
                ></span
              >
              <div class="display"><RollingNumber :value="numeric(day.people)" /><small>人</small></div>
            </div>
            <div class="peak" v-if="day.peak !== null">
              <span><Clock3 :size="14" />预计高峰</span>
              <strong>{{ hr(day.peak) }}–{{ hr(day.peak + 1) }}</strong>
            </div>
          </div>
          <div
            v-if="plot.points.length"
            class="plot"
            @pointermove="inspect"
            @pointerdown="inspect"
            @pointerleave="inspected = undefined"
          >
            <svg viewBox="0 0 1000 132" preserveAspectRatio="none" aria-hidden="true">
              <defs>
                <linearGradient id="traffic-line">
                  <stop stop-color="#55bdff" />
                  <stop offset=".48" stop-color="#007aff" />
                  <stop offset="1" stop-color="#9469ff" />
                </linearGradient>
                <linearGradient id="traffic-fill" x2="0" y2="1">
                  <stop stop-color="#359aff" stop-opacity=".3" />
                  <stop offset="1" stop-color="#649bff" stop-opacity=".01" />
                </linearGradient>
              </defs>
              <path
                v-for="y in [17, 71, 125]"
                :key="y"
                :d="'M0 ' + y + ' H1000'"
                stroke="var(--stroke)"
                stroke-opacity=".46"
                stroke-dasharray="4 7"
              />
              <path :d="plot.curve + ' L1000 132 L0 132 Z'" fill="url(#traffic-fill)" />
              <path
                :d="plot.curve"
                stroke="url(#traffic-line)"
                stroke-linecap="round"
                stroke-width="3"
                fill="none"
                vector-effect="non-scaling-stroke"
              />
            </svg>
            <i
              :style="{ left: (cursor / 23) * 100 + '%', top: (plot.points[cursor].y / 132) * 100 + '%' }"
            ></i>
            <output
              :style="{
                left: 'clamp(47px, ' + (cursor / 23) * 100 + '%, 100% - 47px)',
                top: (plot.points[cursor].y / 132) * 100 + '%',
              }"
              >{{ hr(cursor) }} · {{ day.hours[cursor] }} 人</output
            >
            <input
              type="range"
              min="0"
              max="23"
              step="1"
              :value="cursor"
              @input="inspected = +($event.target as HTMLInputElement).value"
              aria-label="查看分时预计到站人数"
              :aria-valuetext="hr(cursor) + ' 约 ' + day.hours[cursor] + ' 人'"
              @blur="inspected = undefined"
            />
          </div>
          <div class="ticks" v-if="plot.points.length">
            <small v-for="h in hourMarks" :key="h" :style="{ left: (h / 23) * 100 + '%' }">{{
              hr(h)
            }}</small>
          </div>
          <p v-else class="empty">预计到站人数不足 1 人，暂无明显高峰。</p>
          <div class="dates" role="group" aria-label="按日期查看客流">
            <button
              v-for="(d, i) in data.forecast"
              :key="d.date"
              :aria-pressed="selected === i"
              @click="selected = i"
              :aria-label="d.date + ' ' + weekdays[d.day] + ' 预计 ' + d.people + ' 人'"
            >
              <span>{{ i === 0 ? '明天' : weekdays[d.day] }}</span>
              <b>{{ numeric(d.people) }}</b>
              <small>{{ shortDate(d.date) }}</small>
            </button>
          </div>
        </template>
        <div v-else class="no-sample">
          <CalendarDays :size="35" />
          <h3>正在积累到站记录</h3>
          <p>
            已记录 {{ data.sampleDays }} 个完整自然日。预测需要至少 14 天数据，且近 14 天内有到站取件记录。
          </p>
        </div>
      </section>

      <section class="card capacity" :class="data.risk">
        <div class="title">
          <h2><Warehouse :size="19" />仓储容量</h2>
          <span class="status">{{ riskLabels[data.risk] }}</span>
        </div>
        <div class="gauge">
          <svg viewBox="0 0 210 172" aria-hidden="true">
            <defs>
              <linearGradient id="fill-arc" x2="1" y2=".55">
                <stop stop-color="var(--tone-start)" />
                <stop offset="1" stop-color="var(--tone)" />
              </linearGradient>
            </defs>
            <path
              v-for="active in [false, true]"
              :key="+active"
              d="M43.5 157 A87 87 0 1 1 166.5 157"
              fill="none"
              :stroke="active ? 'url(#fill-arc)' : 'var(--line)'"
              stroke-width="15"
              stroke-linecap="round"
              pathLength="100"
              :stroke-dasharray="active ? Math.min(100, ratio * 100) + ' 100' : undefined"
              :opacity="active && ratio === 0 ? 0 : 1"
            />
          </svg>
          <div>
            <b><RollingNumber :value="(ratio * 100).toFixed(1)" /><small>%</small></b
            ><span>货位占用率</span>
          </div>
        </div>
        <div class="stock">
          <div>
            <b>{{ numeric(data.used) }}</b>已占用
          </div>
          <div>
            <b>{{ numeric(Math.max(0, data.capacity - data.used)) }}</b>可用货位
          </div>
          <div>
            <b>{{ signed(data.net) }}</b>日均净增
          </div>
        </div>
        <div class="outlook">
          <p>{{ data.outlook }}。</p>
          <button v-if="can('manage_stock')" class="link" @click="go('warehouse', 'site:' + site)">
            查看仓库<ArrowUpRight :size="15" />
          </button>
        </div>
      </section>

      <section class="card daily">
        <div class="title">
          <h2><FileText :size="19" />运营日报</h2>
          <span>{{ shortDate(data.today) }} · {{ data.at.slice(11, 16) }} 更新</span>
        </div>
        <div class="readings">
          <div v-for="[name, value] in stats" :key="name">
            <span>{{ name }}</span><b>{{ value }}</b>
          </div>
        </div>
        <p class="movement">
          今日调入 {{ data.daily[0].incoming }} 件，调出 {{ data.daily[0].outgoing }} 件，异常出库
          {{ data.daily[0].closed }} 件。
        </p>
        <details>
          <summary>近 7 天出入库明细<ChevronDown :size="16" /></summary>
          <div class="ledger" tabindex="0">
            <table>
              <thead>
                <tr>
                  <th
                    v-for="label in ['日期', '到站', '入库', '签收', '调入', '调出', '异常出库', '净增']"
                    :key="label"
                  >
                    {{ label }}
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="d in data.daily" :key="d.date">
                  <td>{{ shortDate(d.date) }}</td>
                  <td>{{ d.people }}</td>
                  <td>{{ d.received }}</td>
                  <td>{{ d.picked }}</td>
                  <td>{{ d.incoming }}</td>
                  <td>{{ d.outgoing }}</td>
                  <td>{{ d.closed }}</td>
                  <td>{{ signed(d.net) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </details>
        <h3>值班建议</h3>
        <ul>
          <li v-for="action in data.actions" :key="action">{{ action }}</li>
        </ul>
        <button v-if="state.admin && data.eligible" class="link" @click="go('assistant', 'remind:' + site)">
          <BellRing :size="15" />拟定催取提醒 · {{ data.eligible }} 件<ArrowUpRight :size="15" />
        </button>
      </section>

      <section class="card service">
        <div class="title">
          <h2>服务跟进</h2>
          <button class="link" @click="go('network', 'site:' + site)">
            站点服务<ArrowUpRight :size="15" />
          </button>
        </div>
        <dl>
          <div>
            <dt>超期自取</dt>
            <dd>{{ data.overdue }} 件</dd>
          </div>
          <div>
            <dt>在库异常</dt>
            <dd>{{ data.issues }} 件</dd>
          </div>
          <div>
            <dt>配送 / 调拨</dt>
            <dd>{{ data.delivery }} / {{ data.moving }} 件</dd>
          </div>
          <div>
            <dt>柜内待取</dt>
            <dd>{{ data.locker }} 件</dd>
          </div>
          <div>
            <dt>
              工单待办<span v-if="data.slow"> · 超时 {{ data.slow }}</span>
            </dt>
            <dd>{{ data.open }} 张</dd>
          </div>
          <div>
            <dt>近 30 天工单评分</dt>
            <dd>
              {{ data.votes ? data.rating?.toFixed(1) + ' / 5 · ' + data.votes + ' 条' : '暂无评价' }}
            </dd>
          </div>
        </dl>
      </section>
      <Modal title="预测依据" v-if="method" @close="method = false" :width="540">
        <div class="basis">
          <p>
            以近 42 天内的
            {{ data.sampleDays }}
            个完整自然日为样本。每天和每小时分别按收件账号去重，排除宿舍配送。分时人数相加可能高于当日人数。
          </p>
          <h3>明日客流回测</h3>
          <div v-if="data.validation.n" class="validation">
            <div v-for="x in ['weekday', 'baseline'] as const" :key="x">
              {{ x === 'weekday' ? '同星期加权' : '14 日均值'
              }}<b>{{ data.validation[x]?.toFixed(1) }} 人</b>
            </div>
          </div>
          <p>
            {{
              data.validation.n
                ? '过去 ' + data.validation.n + ' 天逐日回测，以上为平均绝对误差（MAE），越小越好。'
                : '暂无可回测的完整记录。'
            }}回测达到 7 天后，采用误差较小的方案。此前使用同星期加权。
          </p>
          <p v-if="day.people !== null">
            当前采用{{
              data.validation.seasonal ? '同星期加权。' : '14 日均值，因此未来 7 天的总人数预测相同。'
            }}{{ shortDate(day.date) }} 两种方法分别预计 {{ day.weekday }} 人与 {{ day.baseline }} 人到站。
          </p>
          <p>
            同星期加权取最近 4 个相同星期几的记录，均值占 65%，其余 35% 按近 14 日均值
            计算。高峰以该方法按小时单独估算。请结合课表、假期和实际营业安排排班。
          </p>
          <h3>容量预警</h3>
          <p>
            过去 7 个完整自然日的库存日均净增包含调拨与异常出库。占用达到 75% 或预计 7
            天内满仓时需关注，达到 90% 或预计 3 天内满仓时为高风险。
          </p>
        </div>
      </Modal>
    </div>
  </section>
</template>
<style scoped>
.insights {
  container-type: inline-size;
  --gap: clamp(14px, 1.6vw, 22px);
  --pad: clamp(18px, 2.2vw, 32px);
}
.tools,
.location,
.title,
h2,
.peak span,
.error-pane,
.stock,
.forecast-lead,
.readings,
.validation,
summary,
dl div {
  display: flex;
  align-items: center;
  gap: 10px;
}
.tools {
  min-width: 0;
  max-width: 100%;
  justify-content: flex-end;
}
.location {
  min-width: 0;
  overflow-wrap: anywhere;
  color: var(--subtle);
}
.location select {
  border-radius: 13px;
  max-width: 300px;
  height: 38px;
}
.layout {
  display: grid;
  grid-template-columns: minmax(0, 1.9fr) minmax(300px, 1fr);
  gap: var(--gap);
}
.card {
  padding: var(--pad);
  overflow: hidden;
  display: flex;
  flex-direction: column;
  align-items: stretch;
}
.error-pane {
  gap: 14px;
}
.title,
.forecast-lead,
summary,
dl div {
  justify-content: space-between;
}
.title {
  margin-bottom: 22px;
}
h2 {
  letter-spacing: -0.02em;
  font-size: clamp(17px, 1.5vw, 21px);
  line-height: 1.3;
}
h2 svg {
  color: var(--accent);
}
.title > span,
.title button,
.daily .link,
.movement,
.outlook,
.ticks,
dt,
.stock > div,
.readings span,
.gauge span,
.forecast-lead span {
  font-size: 13px;
}
.title > span,
.movement,
.ticks,
dt,
.stock > div,
.readings span,
.gauge span,
.forecast-lead span {
  color: var(--muted);
}
.forecast {
  background:
    radial-gradient(
      ellipse 68% 83% at 2% 0%,
      color-mix(in srgb, var(--soft) 78%, transparent),
      transparent
    ),
    radial-gradient(ellipse 65% 83% at 95% 40%, light-dark(#ece5ff80, #553faa1c), transparent), var(--paper);
}
.forecast-lead {
  align-items: flex-end;
}
.display,
.peak strong,
.readings b,
.gauge b,
.stock b,
.validation b {
  display: block;
  line-height: 1.07;
  font-weight: 630;
  letter-spacing: -0.04em;
  color: var(--ink);
}
.display {
  font-size: clamp(46px, 5vw, 66px);
  margin-top: 2px;
  color: var(--blue);
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.display small,
.gauge small {
  font-size: 18px;
  font-weight: 550;
  letter-spacing: 0;
}
.peak {
  text-align: right;
  padding-bottom: 7px;
}
.peak span {
  justify-content: flex-end;
  gap: 5px;
}
.peak strong {
  margin-top: 8px;
  font-size: clamp(21px, 2vw, 30px);
}
.plot {
  position: relative;
  flex: 1;
  min-height: 132px;
  margin: 30px 16px 0;
  cursor: crosshair;
  touch-action: pan-y;
}
.plot svg {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: visible;
}
.plot i {
  width: 14px;
  height: 14px;
  transform: translate(-50%, -50%);
  position: absolute;
  background: #007aff;
  box-shadow:
    0 1px 5px #007aff58,
    0 0 0 5px #007aff18;
  border: 3px solid white;
  border-radius: 50%;
  pointer-events: none;
}
.plot output {
  position: absolute;
  display: block;
  transform: translate(-50%, calc(-100% - 13px));
  background: var(--ink);
  color: var(--paper);
  font-size: 11px;
  font-weight: 550;
  white-space: nowrap;
  padding: 4px 9px;
  border-radius: 10px;
  pointer-events: none;
}
.plot input {
  width: 100%;
  height: 100%;
  position: absolute;
  inset: 0;
  padding: 0;
  margin: 0;
  opacity: 0;
  cursor: crosshair;
}
.plot:has(input:focus-visible) {
  outline: 3px solid #77b9ff;
  outline-offset: 5px;
  border-radius: 8px;
}
.ticks {
  position: relative;
  margin: 3px 16px 22px;
  height: 18px;
}
.ticks small {
  position: absolute;
  transform: translateX(-50%);
}
.dates {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  gap: 4px;
  font-size: 12px;
}
.dates button {
  padding: 9px 0;
  border-radius: 15px;
  display: grid;
  justify-items: center;
  gap: 5px;
  color: var(--muted);
}
.dates button:hover {
  background: var(--soft);
}
.dates b {
  color: var(--ink);
  font-size: clamp(17px, 1.6vw, 22px);
  line-height: 1.2;
  letter-spacing: -0.03em;
}
.dates button[aria-pressed='true'] {
  color: white;
  background: #0071e3;
  box-shadow: 0 5px 14px #007aff28;
}
.dates button[aria-pressed='true'] b {
  color: white;
}
.dates small {
  font-size: 11px;
}
.no-sample {
  margin: auto;
  padding-block: 38px;
  text-align: center;
  color: var(--muted);
  line-height: 1.8;
  max-width: 310px;
}
.no-sample h3 {
  color: var(--ink);
  margin: 10px 0 4px;
}
.no-sample svg {
  margin: auto;
  color: var(--accent);
}
.capacity {
  --tone: light-dark(#008468, #46d59c);
  --tone-start: #52d8d7;
}
.capacity.high {
  --tone: light-dark(#cf3228, #ff7979);
  --tone-start: #ffaf55;
}
.capacity.medium {
  --tone: light-dark(#af5600, #ffb24e);
  --tone-start: #ffcf47;
}
.capacity.unknown {
  --tone: var(--muted);
  --tone-start: var(--stroke);
}
.title .status {
  color: var(--tone);
  background: color-mix(in srgb, var(--tone) 10%, transparent);
  border-radius: 20px;
  padding: 3px 11px;
  font-size: 12px;
  font-weight: 600;
}
.gauge {
  position: relative;
  width: min(226px, 92%);
  margin: auto;
  isolation: isolate;
}
.gauge svg {
  width: 100%;
  display: block;
}
.gauge path + path {
  transition: stroke-dasharray 0.5s;
}
.gauge > div {
  position: absolute;
  inset: 27% 0 0;
  display: grid;
  align-content: center;
  justify-items: center;
  gap: 7px;
}
.gauge b {
  font-size: clamp(37px, 3.6vw, 46px);
  display: flex;
  align-items: baseline;
  gap: 4px;
}
.stock,
.readings,
.validation {
  margin: 19px 0;
  align-items: stretch;
}
.stock > div,
.readings > div,
.validation > div {
  flex: 1;
}
.stock > div {
  text-align: center;
  font-size: 12px;
}
.stock b,
.readings b,
.validation b {
  font-size: clamp(21px, 1.9vw, 27px);
  margin-bottom: 6px;
}
.outlook {
  padding-top: 17px;
  border-top: 1px solid var(--line);
  color: var(--subtle);
}
.outlook .link {
  margin-top: 9px;
}
.readings {
  margin: 0 0 14px;
}
.readings b,
.validation b {
  margin: 7px 0 0;
}
.movement {
  margin-bottom: 14px;
}
.daily h3 {
  margin: 20px 0 8px;
}
.daily ul {
  padding: 0;
  list-style: none;
  line-height: 1.75;
  color: var(--subtle);
}
.daily li {
  position: relative;
  padding-left: 16px;
}
.daily li::before {
  content: '';
  position: absolute;
  width: 6px;
  height: 6px;
  border-radius: 6px;
  background: var(--accent);
  top: 0.65em;
  left: 0;
}
.daily > .link {
  align-self: flex-start;
  margin-top: 14px;
}
details {
  border-block: 1px solid var(--line);
}
summary {
  color: var(--accent);
  font-size: 13px;
  cursor: pointer;
  padding: 12px 0;
}
summary::-webkit-details-marker {
  display: none;
}
details[open] svg {
  transform: rotate(180deg);
}
.ledger {
  overflow-x: auto;
  padding-bottom: 10px;
}
.ledger table {
  min-width: 425px;
  border-spacing: 0;
  width: 100%;
}
.ledger td,
.ledger th {
  font-size: 12px;
  padding: 7px 5px;
  text-align: center;
  height: auto;
  white-space: nowrap;
}
.service dl {
  display: grid;
  flex: 1;
}
dl div {
  padding: 12px 0;
}
dl div + div {
  border-top: 1px solid var(--line);
}
dd {
  font-weight: 550;
}
dt span {
  color: light-dark(#b45200, #ffb963);
}
.basis {
  color: var(--subtle);
  line-height: 1.8;
}
.basis p + p,
.basis h3 {
  margin-top: 13px;
}
.basis h3 {
  color: var(--ink);
  margin-bottom: 5px;
}
.validation {
  background: var(--tint);
  padding: 16px;
  border-radius: 16px;
  margin: 10px 0 12px;
  font-size: 13px;
}
@container (max-width:805px) {
  .layout {
    grid-template-columns: minmax(0, 1fr);
  }
  .capacity {
    display: grid;
    grid-template-columns: 35% 1fr;
    column-gap: 12px;
    align-items: center;
  }
  .capacity .title {
    grid-column: 1/-1;
  }
  .gauge {
    grid-row: 2/4;
    width: min(210px, 100%);
  }
  .gauge b {
    font-size: clamp(25px, 5.6cqw, 39px);
  }
  .stock {
    margin: 0 0 14px;
  }
  .outlook {
    text-align: center;
  }
}
@container (max-width:600px) {
  .page-heading {
    flex-wrap: wrap;
  }
  .tools {
    width: 100%;
    justify-content: space-between;
    gap: 8px;
  }
  .tools .btn {
    font-size: 13px;
    padding-inline: 12px;
    gap: 5px;
  }
  .location {
    font-size: 13px;
    gap: 6px;
  }
  .location select {
    padding: 0 5px;
    max-width: 100%;
  }
  .title > span,
  .title button,
  .forecast-lead span {
    font-size: 12px;
  }
  .insights .title {
    margin-bottom: 18px;
  }
  .dates {
    gap: 2px;
    margin-inline: -9px;
  }
  .dates button {
    font-size: 11px;
    border-radius: 12px;
  }
  .dates small {
    font-size: 10px;
  }
  .plot {
    min-height: 110px;
  }
}
@container (max-width:435px) {
  .estimate-method {
    display: none;
  }
  .card {
    padding: 17px;
  }
  .capacity {
    display: flex;
    align-items: stretch;
  }
  .gauge {
    width: 183px;
  }
  .gauge b {
    font-size: 35px;
  }
  .stock {
    margin-top: 16px;
  }
  .outlook {
    text-align: left;
  }
  .display {
    font-size: 41px;
  }
  .peak strong {
    font-size: 19px;
  }
  .readings span {
    font-size: 12px;
  }
  .readings {
    gap: 5px;
  }
  .readings b {
    font-size: 22px;
  }
  .dates b {
    font-size: 16px;
  }
}
@container (max-width:330px) {
  .card {
    padding: 14px;
  }
  .title,
  h2 {
    gap: 5px;
  }
  .title > span {
    font-size: 11px;
  }
  .dates small {
    font-size: 9px;
  }
  .readings span {
    font-size: 11px;
  }
  .dates b {
    font-size: 14px;
  }
  .location svg {
    display: none;
  }
}

.insight-start,
.enter-center {
  display: flex;
  align-items: center;
  gap: 14px;
  flex-wrap: wrap;
}
.enter-center {
  gap: 6px;
  padding: 9px 14px;
  border-radius: 26px;
  background: var(--soft);
  font-size: 14px;
  font-weight: 570;
  color: var(--accent);
}
.enter-center:hover {
  background: var(--accent);
  color: var(--paper);
}
@container (max-width:850px) {
  .page-heading {
    flex-wrap: wrap;
  }
  .insight-start {
    width: 100%;
    justify-content: space-between;
    gap: 6px;
  }
  .tools {
    width: 100%;
    justify-content: space-between;
  }
  .location select {
    max-width: 100%;
  }
}
@container (max-width:350px) {
  .enter-center {
    font-size: 12px;
    padding: 8px 10px;
  }
}
</style>
