<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import {
  ArrowDownToLine,
  ArrowRight,
  ArrowRightLeft,
  ChartNoAxesCombined,
  CircleHelp,
  CloudRain,
  PackageOpen,
  Pause,
  Play,
  RefreshCw,
  SlidersHorizontal,
  Store,
  UsersRound,
} from '@lucide/vue'
import { api, carriers, go, notify, state } from './store'
import { useLive, type Warehouse } from './station'
import { loadCampusMap, roadBetween, sitePoint } from './deliveryRoute'
import {
  interval,
  overload,
  projected,
  recommend,
  routeKey,
  simulate,
  slots,
  throughput,
  type Distances,
  type LabSite,
  type Policy,
  type Scenario,
  type Shipment,
} from './dispatchLab'
import CampusLens from './CampusLens.vue'
import Modal from './Modal.vue'

type Candidate = Pick<Warehouse['parcels'][number], 'id' | 'tracking' | 'carrier' | 'shelf'>
interface Snapshot {
  sites: LabSite[]
  eligible: Record<number, Candidate[]>
  distances: Distances
  rev: number
  time: string
}
const modes = [
  { id: 'live', title: '库存调拨', icon: ArrowRightLeft },
  { id: 'peak', title: '高峰到件', icon: ChartNoAxesCombined },
  { id: 'closed', title: '临时停业', icon: Store },
  { id: 'absent', title: '人手不足', icon: UsersRound },
  { id: 'rain', title: '暴雨天气', icon: CloudRain },
  { id: 'custom', title: '自定义', icon: SlidersHorizontal },
] as const
type Mode = (typeof modes)[number]['id']
const mode = ref<Mode>('live')
const live = computed(() => mode.value === 'live')
const modeTitle = computed(() => modes.find((m) => m.id === mode.value)!.title)
const requested = Number(/^site:(\d+)$/.exec(String(state.focus))?.[1]) || 0
const suggested = ref(requested)
const snapshot = shallowRef<Snapshot>()
const sites = computed(() => snapshot.value?.sites ?? [])
const current = computed(() => sites.value.find((s) => s.id === suggested.value))
const labels = computed(() => new Map(sites.value.map((s) => [s.id, s.name])))
const label = (id: number) => labels.value.get(id) || '未知站点'
const money = (n: number) => '¥' + n.toFixed(2)
const percent = (n: number, total: number) => Math.round((n * 100) / Math.max(1, total)) + '%'
const pathsFor = (from: number, to: number) => roadBetween(sitePoint(from), sitePoint(to))

async function sample(): Promise<Snapshot> {
  const [campus, map] = await Promise.all([api<{ sites: LabSite[] }>('/campus'), loadCampusMap()])
  const eligible: Record<number, Candidate[]> = {}
  // Fetch candidate details only from overloaded stations. Never retain owner or pickup data.
  for (const s of campus.sites.filter((s) => overload(s) > 0)) {
    const warehouse = await api<Warehouse>('/warehouse?site=' + s.id)
    eligible[s.id] = warehouse.parcels
      .filter((p) => !p.blocked && !p.reserved && !p.booked)
      .map(({ id, tracking, carrier, shelf }) => ({ id, tracking, carrier, shelf }))
  }
  const distances: Distances = new Map()
  for (const from of campus.sites)
    for (const to of campus.sites) {
      if (to.id <= from.id) continue
      const path = pathsFor(from.id, to.id)
      if (path.length <= 1) continue
      const meters = Math.ceil(
        path.reduce(
          (sum, [x, y], i) => sum + (i ? Math.hypot(x - path[i - 1][0], y - path[i - 1][1]) : 0),
          0,
        ),
      )
      distances.set(routeKey(from.id, to.id), meters)
      distances.set(routeKey(to.id, from.id), meters)
    }
  return {
    sites: campus.sites,
    eligible,
    distances,
    rev: map.rev,
    time: new Date().toLocaleTimeString('zh-CN', { hour12: false }),
  }
}

const updating = ref(false)
const { connected, error, sync } = useLive(async () => {
  if (!live.value && snapshot.value) return
  updating.value = true
  try {
    const data = await sample()
    if (live.value || !snapshot.value) snapshot.value = data
  } finally {
    updating.value = false
  }
})
const baseline = (): Scenario => ({
  volume: 100,
  growth: 0,
  absence: 0,
  closed: 0,
  rain: false,
  carrier: '申通快递',
})
const scenario = ref(baseline())
const defaults = (): Policy => ({ sameArea: false, maxMeters: 2400, accepts: {} })
const policy = ref(defaults())
const editing = ref<Policy>()
const editingSite = ref(0)
const help = ref(false)
const brands = computed(() => [
  ...new Set([
    ...carriers,
    ...Object.values(snapshot.value?.eligible || {}).flatMap((boxes) => boxes.map((b) => b.carrier)),
  ]),
])
const accepted = computed(() => editing.value?.accepts[editingSite.value] ?? brands.value)
function openRules() {
  editingSite.value = after.value.paths[0]?.to || sites.value[0].id
  editing.value = JSON.parse(JSON.stringify(policy.value))
}
function updateCarrier(brand: string) {
  const chosen = accepted.value.includes(brand)
    ? accepted.value.filter((b) => b !== brand)
    : [...accepted.value, brand]
  if (chosen.length === brands.value.length) delete editing.value!.accepts[editingSite.value]
  else editing.value!.accepts[editingSite.value] = chosen
}
function selectBrands(all: boolean) {
  if (all) delete editing.value!.accepts[editingSite.value]
  else editing.value!.accepts[editingSite.value] = []
}
function saveRules() {
  policy.value = editing.value!
  editing.value = undefined
  rewind()
}

const recommended = computed(() =>
  recommend(
    sites.value,
    snapshot.value?.eligible || {},
    snapshot.value?.distances ?? new Map(),
    policy.value,
  ),
)
const simulation = computed(() =>
  simulate(sites.value, scenario.value, snapshot.value?.distances ?? new Map(), policy.value),
)
const cursor = ref(slots),
  optimized = ref(true),
  playing = ref(false)
const before = computed(() => (live.value ? recommended.value.before : simulation.value.before[cursor.value]))
const after = computed(() => (live.value ? recommended.value.after : simulation.value.after[cursor.value]))
const shown = computed(() => (optimized.value ? after.value : before.value))
const routes = computed(() => {
  const list = after.value.paths
  if (!current.value || !live.value) return list
  return [...list].sort((a, b) => Number(b.from === suggested.value) - Number(a.from === suggested.value))
})
const total = computed(() => sites.value.reduce((sum, s) => sum + s.used, 0))
const inTransit = computed(() => sites.value.reduce((sum, s) => sum + s.incoming, 0))
const comparisons = computed(() => [before.value, after.value])
const clock = computed(() => cursor.value * interval + ' 分钟')
const areaCount = computed(() => Object.keys(policy.value.accepts).length)
const presetTitle = computed(() => (live.value ? '建议调拨' : modeTitle.value + ' · 模拟'))
const hotspot = computed(
  () => [...sites.value].sort((a, b) => projected(b) / b.capacity - projected(a) / a.capacity)[0],
)
const missingRoads = computed(
  () => sites.value.length * (sites.value.length - 1) - (snapshot.value?.distances.size ?? 0),
)
let timer = 0
function pause() {
  window.clearInterval(timer)
  playing.value = false
}
function rewind() {
  pause()
  cursor.value = slots
  optimized.value = true
}
function play() {
  if (playing.value) return pause()
  if (cursor.value === slots) cursor.value = 0
  playing.value = true
  timer = window.setInterval(() => {
    if (document.hidden) return
    cursor.value++
    if (cursor.value >= slots) pause()
  }, 1800)
}
onBeforeUnmount(pause)
function choose(key: Mode) {
  rewind()
  const next = baseline()
  if (key === 'peak') next.growth = 300
  if (key === 'closed') next.closed = hotspot.value?.id || 0
  if (key === 'absent') {
    next.absence = 65
    next.growth = 150
  }
  if (key === 'rain') {
    next.rain = true
    next.growth = 150
  }
  if (key !== 'custom') scenario.value = next
  mode.value = key
  if (key === 'live') void sync()
}
watch(scenario, rewind, { deep: true })

const review = ref<Shipment>(),
  pick = ref(0),
  confirmed = ref(false),
  sending = ref(false),
  warning = ref('')
const completed = ref<Shipment>()
const candidates = computed(() =>
  review.value
    ? (snapshot.value?.eligible[review.value.from]?.filter((p) => p.carrier === review.value?.carrier) ?? [])
    : [],
)
const candidate = computed(() => candidates.value.find((p) => p.id === pick.value))
const remains = (a: Shipment, b: Shipment) => a.from === b.from && a.to === b.to && a.carrier === b.carrier
const activeReview = computed(() => !!review.value && routes.value.some((r) => remains(r, review.value!)))
function inspect(path: Shipment) {
  if (!live.value) return
  review.value = path
  pick.value = 0
  confirmed.value = false
  warning.value = ''
}
function cancelReview() {
  if (!sending.value) review.value = undefined
}
async function submit() {
  const plan = review.value
  const parcel = candidate.value
  if (
    sending.value ||
    !plan ||
    !live.value ||
    !parcel ||
    !confirmed.value ||
    !activeReview.value ||
    !state.admin
  )
    return
  sending.value = true
  warning.value = ''
  try {
    // Re-run the recommendation at confirmation time; the server remains authoritative.
    const latest = await sample()
    const valid = latest.eligible[plan.from]?.some(
      (p) => p.id === parcel.id && p.carrier === plan.carrier && p.tracking === parcel.tracking,
    )
    const stillSuggested = recommend(
      latest.sites,
      latest.eligible,
      latest.distances,
      policy.value,
    ).after.paths.some((r) => remains(r, plan))
    snapshot.value = latest
    if (!valid || !stillSuggested) throw Error('库存或路网已变化，请重新选择调拨件。')
    await api('/network', 'POST', { action: 'transfer', site: plan.from, dest: plan.to, id: parcel.id })
    completed.value = plan
    review.value = undefined
    notify('已发起 1 件调拨，等待接收站确认')
    void sync()
  } catch (e) {
    warning.value = (e as Error).message
    confirmed.value = false
    void sync()
  } finally {
    sending.value = false
  }
}
function download() {
  if (!snapshot.value) return
  const s = scenario.value
  const a = after.value,
    b = before.value
  const lines = [
    '栖递 · 调度实验室 / ' + presetTitle.value,
    '导出时间 ' +
      new Date().toLocaleString('zh-CN') +
      ' · 库存快照 ' +
      snapshot.value.time +
      ' · 路网版本 ' +
      snapshot.value.rev,
    '在库 ' + total.value + ' 件，已计入在途调拨 ' + inTransit.value + ' 件的预计落位。',
    '跨站距离上限 ' + policy.value.maxMeters + ' 米 · ' + (policy.value.sameArea ? '仅同片区' : '跨片区协作'),
    ...sites.value.map(
      (x) =>
        '  ' +
        x.campus +
        ' · ' +
        x.name +
        ' 接收 ' +
        ((policy.value.accepts[x.id]?.join('、') ?? '全部品牌') || '无'),
    ),
    '',
    ...(live.value
      ? [
          '库存预案 · 未执行',
          '整站预计使用率达到 85% 时，目标回落至 78%。',
          '仍缺调出额度 ' + recommended.value.unmatched + ' 件。',
        ]
      : [
          '模拟至第 ' + clock.value + '，全程 120 分钟，不修改业务数据。',
          '常态 ' +
            s.volume +
            ' 件，增加 ' +
            s.growth +
            '%，模拟总量 ' +
            Math.round(s.volume * (1 + s.growth / 100)) +
            ' 件，' +
            s.carrier,
          '缺员 ' +
            s.absence +
            '%，' +
            (s.rain ? '暴雨' : '常规天气') +
            '，停业 ' +
            (s.closed ? label(s.closed) : '无'),
          '到件 ' +
            b.arrived +
            '，已入库 ' +
            b.processed +
            ' → ' +
            a.processed +
            '，待入库 ' +
            b.pending +
            ' → ' +
            a.pending,
          '额外处置费 ' + money(b.cost) + ' → ' + money(a.cost) + '，其中分流运费 ' + money(a.freight),
          '每 30 分钟模拟一轮，各站按容量平方根分配到件。每名员工每轮处理 24 件，暴雨按 65% 效率。模拟期间不计取件。',
          '待入库每件计 3 元，分流每件计 0.4 元加每公里 ' +
            (s.rain ? '0.8' : '0.5') +
            ' 元。以上均为实验假设。',
        ]),
    '预警站 ' + b.pressure + ' → ' + a.pressure + ' · 建议跨站 ' + a.redistributed + ' 件',
    '',
    '各站占用（分流前 → 分流后）',
    ...sites.value.map(
      (x, i) =>
        x.campus +
        ' · ' +
        x.name +
        '  ' +
        b.loads[i].used +
        ' → ' +
        a.loads[i].used +
        ' / ' +
        x.capacity +
        (live.value ? '' : ' · 待入库 ' + b.loads[i].pending + ' → ' + a.loads[i].pending),
    ),
    '',
    '建议路线',
    ...routes.value.map(
      (r) =>
        label(r.from) +
        ' → ' +
        label(r.to) +
        '  ' +
        r.carrier +
        '  ' +
        r.count +
        ' 件 · 约 ' +
        r.meters +
        ' 米',
    ),
    ...(routes.value.length ? [] : ['暂无匹配路线']),
    '距离来自校园示意路网。接收规则仅为本次推演参数，实际转站前需核实品牌合作与取件便利性。',
  ]
  const url = URL.createObjectURL(
    new Blob(['\ufeff', lines.join('\n')], { type: 'text/plain;charset=utf-8' }),
  )
  const link = document.createElement('a')
  link.href = url
  link.download = '栖递-' + modeTitle.value + '-' + Date.now() + '.txt'
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(url), 3000)
}
</script>
<template>
  <div class="lab">
    <header class="head">
      <div>
        <div class="eyebrow">
          <span :class="{ online: live && connected && !error }"></span
          >{{ live ? (connected ? '实时库存' : '定时同步') : '模拟快照' }} ·
          {{ snapshot?.time || '正在加载' }}
        </div>
        <h1>调度实验室</h1>
      </div>
      <div class="actions">
        <button aria-label="计算说明" class="round" @click="help = true"><CircleHelp :size="18" /></button>
        <button class="pill" :disabled="!sites.length" @click="openRules">
          <SlidersHorizontal :size="16" />协作规则
        </button>
        <button class="pill" :disabled="!sites.length" @click="download">
          <ArrowDownToLine :size="16" />导出报告
        </button>
      </div>
    </header>
    <p v-if="error" role="alert" class="warning">
      {{ error }} <button class="link" @click="choose('live')">重新加载</button>
    </p>
    <p v-else-if="!snapshot" class="empty">正在核对各站库存和路网…</p>
    <p v-else-if="!sites.length" class="empty">请先在站点服务中建立站点。</p>
    <template v-if="sites.length">
      <div class="modes" role="group" aria-label="调度场景">
        <button v-for="m in modes" :key="m.id" :aria-pressed="mode === m.id" @click="choose(m.id)">
          <component :is="m.icon" :size="16" />{{ m.title }}
        </button>
      </div>
      <div class="hero">
        <section class="panel lens">
          <header>
            <h2>{{ live ? '站点负荷' : '分流推演' }}</h2>
            <div class="switch" role="group" aria-label="对比方案">
              <button :aria-pressed="!optimized" @click="optimized = false">
                {{ live ? '预计落位' : '原站处理' }}
              </button>
              <button :aria-pressed="optimized" @click="optimized = true">
                {{ live ? '建议方案' : '跨站分流' }}
              </button>
            </div>
          </header>
          <div class="world">
            <CampusLens :key="snapshot?.rev" :loads="shown.loads" :paths="shown.paths" />
          </div>
          <div v-if="live" class="caption">
            <span>{{ sites.length }} 站 · 在库 {{ total }} 件 · 调拨在途 {{ inTransit }} 件</span>
            <button class="link" @click="go('campus')">校园全景 <ArrowRight :size="14" /></button>
          </div>
          <div v-else class="scrubber">
            <button class="round" :aria-label="playing ? '暂停推演' : '播放推演'" @click="play">
              <component :is="playing ? Pause : Play" :size="14" fill="currentColor" />
            </button>
            <input
              v-model.number="cursor"
              aria-label="推演进度"
              type="range"
              min="0"
              :max="slots"
              step="1"
              @input="pause"
            />
            <b>{{ clock }}</b>
          </div>
        </section>
        <aside class="panel options">
          <header>
            <h2>{{ live ? '调拨建议' : '推演参数' }}</h2>
            <button v-if="live" class="link" :disabled="updating" @click="sync">
              <RefreshCw :size="14" />刷新
            </button>
            <button v-else class="link" @click="choose(mode === 'custom' ? 'peak' : mode)">恢复预设</button>
          </header>
          <template v-if="live">
            <div class="display">
              <p>预计可调出</p>
              <strong>{{ after.redistributed }}</strong> 件
              <p>在途件按接收后的站点计算，预警站 {{ before.pressure }} → {{ after.pressure }} 个。</p>
            </div>
            <div class="rules">
              <span>调拨目标 <b>85% 预警 · 回落至 78%</b></span>
              <span
                >单程上限 <b>{{ policy.maxMeters }} 米 · {{ policy.sameArea ? '同片区' : '全校' }}</b></span
              >
              <span
                >品牌接收 <b>{{ areaCount ? areaCount + ' 站自定义' : '假设全品牌协作' }}</b></span
              >
            </div>
            <p v-if="recommended.unmatched" class="notice">
              仍有 {{ recommended.unmatched }} 件未匹配，检查可调库存、接收规则和可用路网。
            </p>
            <button class="simulate" @click="choose('peak')">
              模拟到件量增加 300% <ArrowRight :size="16" />
            </button>
          </template>
          <template v-else>
            <div class="knobs" @input="mode = 'custom'">
              <label
                >常态两小时到件 <b>{{ scenario.volume }} 件</b>
                <input
                  type="range"
                  aria-label="常态两小时到件"
                  v-model.number="scenario.volume"
                  min="10"
                  max="500"
                  step="10"
                />
              </label>
              <label
                >到件增长
                <b
                  >+{{ scenario.growth }}% · 合计
                  {{ Math.round(scenario.volume * (1 + scenario.growth / 100)) }} 件</b
                >
                <input
                  type="range"
                  aria-label="到件增长"
                  v-model.number="scenario.growth"
                  min="0"
                  max="500"
                  step="25"
                />
              </label>
              <label
                >缺员比例 <b>{{ scenario.absence }}%</b>
                <input
                  type="range"
                  aria-label="缺员比例"
                  v-model.number="scenario.absence"
                  min="0"
                  max="100"
                  step="5"
                />
              </label>
              <label
                >停业站点
                <select v-model="scenario.closed" aria-label="停业站点">
                  <option :value="0">全部营业</option>
                  <option v-for="s of sites" :key="s.id" :value="s.id">{{ s.campus }} · {{ s.name }}</option>
                </select>
              </label>
              <label
                >新到品牌
                <select aria-label="新到品牌" v-model="scenario.carrier">
                  <option v-for="brand of brands" :key="brand">{{ brand }}</option>
                </select>
              </label>
              <label class="check"
                ><input type="checkbox" v-model="scenario.rain" />暴雨模式
                <span>分拣效率降至 65%</span></label
              >
            </div>
            <p class="notice">只读推演 · 以进入场景时的库存为起点。切回库存调拨可获取最新数据。</p>
          </template>
        </aside>
      </div>
      <section v-if="!live" class="panel delta">
        <header>
          <h2>
            方案对比 <small>第 {{ clock }}</small>
          </h2>
          <span>到件按模拟参数生成 · 累计 {{ after.arrived }} 件</span>
        </header>
        <div class="compare">
          <div
            v-for="metric of [
              { title: '已入库', values: comparisons.map((f) => f.processed + ' 件') },
              { title: '待入库', values: comparisons.map((f) => f.pending + ' 件') },
              {
                title: '处理完成率',
                values: comparisons.map((f) => (f.arrived ? percent(f.processed, f.arrived) : '—')),
              },
              { title: '额外处置费', values: comparisons.map((f) => money(f.cost)) },
            ]"
            :key="metric.title"
          >
            <small>{{ metric.title }}</small>
            <div>
              <span>{{ metric.values[0] }}</span
              ><ArrowRight :size="15" /><b>{{ metric.values[1] }}</b>
            </div>
          </div>
        </div>
        <p>
          原站处理 → 跨站分流 · 本轮累计多入库 {{ after.processed - before.processed }} 件，含分流费用
          {{ money(after.freight) }}，{{ after.cost <= before.cost ? '预计节省' : '预计增加' }}
          {{ money(Math.abs(before.cost - after.cost)) }}。
        </p>
      </section>
      <div class="details">
        <section class="panel list">
          <header>
            <h2>
              {{ live ? '推荐路线' : '模拟分流路线' }}
              <small>{{ routes.length }} 组 · {{ after.redistributed }} 件</small>
            </h2>
            <button class="link" @click="openRules">调整规则</button>
          </header>
          <p v-if="completed && live" class="notice success">
            已向{{ label(completed.to) }}发起调拨。
            <button class="link" @click="go('network', 'site:' + completed.to + ':transfer')">
              查看调拨单
            </button>
          </p>
          <p v-if="current && live" class="notice">
            关注站点 · {{ current.name }}，预计落位 {{ projected(current) }} / {{ current.capacity }} 件。
            <button class="link" @click="go('network', 'site:' + current!.id + ':stock')">查看库存</button>
          </p>
          <div v-if="routes.length" class="paths">
            <article v-for="r of routes" :key="r.from + '-' + r.to + '-' + r.carrier">
              <div class="record">
                <h3>
                  <span>{{ label(r.from) }}</span
                  ><ArrowRight :size="15" /><span>{{ label(r.to) }}</span>
                </h3>
                <small
                  >{{ r.carrier }} · {{ r.meters }} 米 ·
                  {{
                    sites.find((s) => s.id === r.from)?.campus === sites.find((s) => s.id === r.to)?.campus
                      ? '同片区'
                      : '跨片区'
                  }}</small
                >
              </div>
              <b>{{ r.count }} 件</b>
              <button v-if="live" class="btn small" :disabled="!!error || sending" @click="inspect(r)">
                选件调拨
              </button>
            </article>
          </div>
          <div v-else class="nothing">
            <PackageOpen :size="30" />
            <p v-if="live">
              {{ before.pressure ? '当前规则下暂无可调路线。' : '各站预计库存均低于 85%，暂无调拨需求。' }}
            </p>
            <p v-else>
              {{
                before.pending
                  ? '当前时段没有合适的分流路线。检查合作范围、余量和人手。'
                  : '当前时段无需分流。'
              }}
            </p>
          </div>
          <p v-if="missingRoads" class="notice">已排除 {{ missingRoads / 2 }} 对断路或位置重合的站点。</p>
          <p class="note">
            {{
              live
                ? '按路网距离、同片区便利性、排队人数与接收站负荷排序。发起前请核实品牌合作关系。'
                : '仅分流模拟新件，按原站预计未处理量推荐，保留各站本地后续到件所需的货位。'
            }}
          </p>
        </section>
        <section class="panel meters">
          <header>
            <h2>{{ live ? '预计货位变化' : '各站处理情况' }}</h2>
            <small>{{ live ? '调拨前 → 调拨后' : optimized ? '分流后' : '原站处理' }}</small>
          </header>
          <article v-for="(s, i) in sites" :key="s.id">
            <header>
              <b>{{ s.name }}</b>
              <span v-if="live"
                >{{ before.loads[i].used }} → <b>{{ after.loads[i].used }}</b> / {{ s.capacity }}</span
              >
              <span v-else
                >{{ s.id === scenario.closed ? '停业' : shown.loads[i].processed + ' 件入库' }} · 待处理
                {{ shown.loads[i].pending }} 件</span
              >
            </header>
            <div class="bar">
              <i
                :class="{ hot: shown.loads[i].used >= s.capacity * 0.85 }"
                :style="{ width: Math.min(100, (shown.loads[i].used * 100) / Math.max(1, s.capacity)) + '%' }"
              ></i>
              <em
                v-if="optimized"
                :style="{ left: Math.min(100, (before.loads[i].used * 100) / Math.max(1, s.capacity)) + '%' }"
              ></em>
            </div>
            <small v-if="!live"
              >每轮处理上限 {{ throughput(s, scenario) }} 件 · 占用 {{ shown.loads[i].used }} /
              {{ s.capacity }}</small
            >
          </article>
          <p class="note">橙色表示货位使用率达到 85%。{{ optimized ? '刻线表示原方案的占用量。' : '' }}</p>
        </section>
      </div>
    </template>
  </div>

  <Modal v-if="editing" title="协作规则" :width="510" @close="editing = undefined">
    <div class="config">
      <p>仅用于本页建议与试算，关闭页面后不保留。按实际合作范围设置各站可接收的快递品牌。</p>
      <label class="range"
        >最大单程距离 <b>{{ editing.maxMeters }} 米</b>
        <input
          type="range"
          aria-label="最大单程距离"
          v-model.number="editing.maxMeters"
          min="100"
          max="3000"
          step="100"
        />
      </label>
      <label class="check"><input type="checkbox" v-model="editing.sameArea" />仅允许同片区协作</label>
      <label class="field"
        >接收站
        <select aria-label="接收站" v-model="editingSite">
          <option v-for="s of sites" :key="s.id" :value="s.id">{{ s.campus }} · {{ s.name }}</option>
        </select>
      </label>
      <header>
        <b>接收品牌</b>
        <div class="actions">
          <button class="link" @click="selectBrands(true)">全选</button
          ><button class="link" @click="selectBrands(false)">清空</button>
        </div>
      </header>
      <div class="brands">
        <label class="check" v-for="brand in brands" :key="brand">
          <input type="checkbox" :checked="accepted.includes(brand)" @change="updateCarrier(brand)" />{{
            brand
          }}
        </label>
      </div>
      <p v-if="!accepted.length">此站将不再接收其他站点的调入件。</p>
    </div>
    <template #footer>
      <button class="link reset" @click="editing = defaults()">恢复全部默认</button>
      <button class="btn" @click="editing = undefined">取消</button>
      <button class="btn primary" @click="saveRules">应用规则</button>
    </template>
  </Modal>
  <Modal v-if="help" title="计算说明" :width="552" @close="help = false">
    <div class="config">
      <h3>在库调拨</h3>
      <p>
        先扣除调出在途，再加上调入在途。预计使用率达到 85% 时，尝试降到容量的 78%
        以内。接收站额外预留全部在途调入货位。冻结及在办服务件不参加推荐，预约和库位由业务系统再次核验。
      </p>
      <p>
        按校园道路最短距离排序，跨片区加 250 米权重，接收站每排队一人加 20 米权重（最多 20 人），占用率再乘以
        120 米计入权重。路线标注的里程只含路网距离。
      </p>
      <h3>两小时模拟</h3>
      <p>
        四轮各 30
        分钟。各站按容量的平方根分摊新增包裹，停业站保留原有库存，由其他站分流新件。按启用员工数和缺员率估算参与人数，每人每轮可处理
        24 件。暴雨时按 65% 效率处理。期间不模拟取件。
      </p>
      <p>
        每轮先处理本站包裹，再按评分依次分流，为后续到件预留空间。运输速度按每分钟 160 米、暴雨 85
        米，交接预留 3 分钟。超过 30 分钟的路线不参与分流。
      </p>
      <p>
        待入库的处置费按每件 3 元估算。每件分流费为 0.4 元加每公里 0.5 元，暴雨时每公里 0.8
        元。数值为实验假设，未接入实际定价。
      </p>
    </div>
  </Modal>
  <Modal v-if="review" title="核对调拨" :width="510" @close="cancelReview">
    <div class="config">
      <h3>{{ label(review.from) }} → {{ label(review.to) }}</h3>
      <p>
        {{ review.carrier }} · 约 {{ review.meters }} 米。一次仅发起一件，接收站核验后才会切换货位和取件码。
      </p>
      <label class="field"
        >选择调拨件
        <select v-model="pick" :disabled="sending" aria-label="选择调拨件" @change="confirmed = false">
          <option :value="0" disabled>按运单号与原货位核对</option>
          <option v-for="p in candidates" :value="p.id" :key="p.id">{{ p.tracking }} · {{ p.shelf }}</option>
        </select>
      </label>
      <label class="check"
        ><input
          v-model="confirmed"
          :disabled="!candidate || sending"
          type="checkbox"
        />已确认接收站可承接该品牌，且收件人同意转站</label
      >
      <p v-if="!activeReview" role="alert" class="warning">本站建议已变化，请返回列表重新选择。</p>
      <p v-if="warning" role="alert" class="warning">{{ warning }}</p>
    </div>
    <template #footer>
      <button class="btn" :disabled="sending" @click="cancelReview">取消</button>
      <button
        class="btn primary"
        :disabled="!activeReview || !candidate || !confirmed || sending || !!error"
        @click="submit"
      >
        {{ sending ? '正在提交…' : '确认发起 1 件调拨' }}
      </button>
    </template>
  </Modal>
</template>
<style scoped>
.lab {
  display: grid;
  gap: 18px;
  container-type: inline-size;
  min-width: 0;
  grid-template-columns: minmax(0, 1fr);
  font-variant-numeric: tabular-nums;
}
.lab header,
.actions,
.pill,
.round,
.eyebrow,
.modes,
.modes button,
.switch,
.caption,
.scrubber,
.rules span,
.simulate,
.knobs label,
.compare > div > div,
.paths article,
.paths h3,
.config header,
.check,
.range {
  display: flex;
  align-items: center;
  gap: 9px;
}
.lab header,
.caption,
.rules span,
.knobs label,
.config header,
.range {
  justify-content: space-between;
}
.head,
.caption,
.delta header {
  flex-wrap: wrap;
}
h1 {
  font-size: clamp(25px, 3cqw, 39px);
  letter-spacing: -0.045em;
  margin-top: 3px;
}
.eyebrow {
  font-size: 12px;
  font-weight: 540;
  letter-spacing: 0.02em;
  color: var(--muted);
}
.eyebrow span {
  height: 7px;
  width: 7px;
  border-radius: 100%;
  background: #f7a835;
}
.eyebrow .online {
  background: #2eb57a;
  box-shadow: 0 0 0 4px #2eb57a18;
}
.pill,
.round,
.modes button,
.panel {
  background: var(--paper);
  box-shadow:
    0 6px 20px #21344c06,
    0 1px 4px #22314806;
}
.pill,
.round,
.modes button {
  height: 39px;
  justify-content: center;
  padding: 0 15px;
  border-radius: 30px;
  white-space: nowrap;
  font-weight: 550;
  font-size: 13px;
}
.round {
  width: 39px;
  padding: 0;
}
.pill:hover,
.round:hover,
.modes button:hover {
  color: var(--accent);
}
.modes {
  flex-wrap: wrap;
  gap: 8px;
}
.modes button {
  font-size: 14px;
  height: 41px;
  padding-inline: 18px;
}
.modes button[aria-pressed='true'] {
  background: var(--ink);
  color: var(--paper);
}
.hero,
.details {
  display: grid;
  gap: 18px;
  grid-template-columns: minmax(0, 1.75fr) minmax(323px, 1fr);
}
.details {
  grid-template-columns: minmax(0, 1.32fr) minmax(305px, 1fr);
  align-items: start;
}
.panel {
  --pad: clamp(17px, 2.1cqw, 29px);
  border-radius: 26px;
  padding: var(--pad);
  min-width: 0;
}
.panel h2 {
  font-size: clamp(17px, 1.6cqw, 21px);
  font-weight: 640;
  letter-spacing: -0.03em;
}
.lens {
  display: flex;
  flex-direction: column;
  gap: 15px;
}
.switch {
  padding: 3px;
  gap: 2px;
  background: var(--tint);
  border-radius: 30px;
}
.switch button {
  padding: 6px 14px;
  font-size: 13px;
  white-space: nowrap;
  color: var(--muted);
  border-radius: 24px;
}
.switch button[aria-pressed='true'] {
  background: var(--paper);
  color: var(--accent);
  box-shadow: 0 1px 6px #21385318;
  font-weight: 600;
}
.world {
  width: 100%;
  height: clamp(295px, 27cqw, 400px);
  position: relative;
  flex: auto;
  overflow: hidden;
  border-radius: 18px;
  background: linear-gradient(155deg, light-dark(#f4f9ff, #202e45), light-dark(#daeafa, #0c1e34));
}
.caption,
.note,
small,
.knobs label span,
.notice,
.delta header > span,
.delta p,
.meters header > span,
.config p {
  font-size: 13px;
  color: var(--muted);
  font-weight: 400;
  line-height: 1.6;
}
h2 small {
  margin-left: 5px;
  letter-spacing: 0;
}
.caption,
.scrubber {
  min-height: 33px;
}
.scrubber {
  padding-right: 7px;
  gap: 14px;
  color: var(--muted);
  font-size: 13px;
}
.scrubber b {
  white-space: nowrap;
  text-align: right;
  min-width: 65px;
}
.scrubber .round {
  background: var(--soft);
  color: var(--accent);
  height: 33px;
  width: 33px;
  flex-shrink: 0;
}
input[type='range'] {
  box-shadow: none;
  height: 19px;
  accent-color: var(--brand);
  cursor: pointer;
  margin: 0;
  padding: 0;
}
input[type='range']:focus-visible,
input[type='checkbox']:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.options {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.display {
  padding: 18px 20px;
  border-radius: 19px;
  background:
    radial-gradient(ellipse at 100% 100%, light-dark(#dcf3f6, #143439), transparent 75%),
    linear-gradient(136deg, light-dark(#ecf5ff, #112745), light-dark(#e6eaff, #1c2f4d));
  color: var(--accent);
}
.display strong {
  font-size: clamp(47px, 5cqw, 68px);
  letter-spacing: -0.06em;
  line-height: 1.27;
  font-weight: 630;
}
.display p {
  font-size: 13px;
  color: var(--subtle);
}
.rules,
.knobs,
.config {
  display: grid;
  gap: 13px;
  min-width: 0;
}
.rules span {
  font-size: 13px;
  color: var(--muted);
}
.rules b,
.knobs b {
  color: var(--ink);
  font-weight: 550;
}
.simulate {
  margin-top: auto;
  justify-content: center;
  border-radius: 40px;
  background: #0071e3;
  color: white;
  height: 42px;
  flex-shrink: 0;
  font-weight: 550;
}
.simulate:hover {
  background: #087eec;
}
.warn,
.warning {
  color: light-dark(#b52d18, #ff9a8c);
}
.notice {
  padding: 10px 13px;
  background: var(--tint);
  border-radius: 12px;
}
.success {
  color: var(--green);
}
.knobs {
  gap: 12px;
}
.knobs label,
.range {
  font-size: 13px;
  color: var(--subtle);
  flex-wrap: wrap;
  gap: 5px;
}
.knobs b,
.range b {
  color: var(--accent);
}
.knobs select {
  font-size: 13px;
  height: 33px;
  max-width: 68%;
  text-overflow: ellipsis;
}
.knobs label.check {
  justify-content: flex-start;
  gap: 8px;
}
input[type='checkbox'] {
  width: 17px;
  height: 17px;
  margin: 0;
  flex: none;
  accent-color: var(--brand);
}
.check {
  cursor: pointer;
}
.compare {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 15px;
  margin: 17px 0;
}
.compare > div > div {
  font-size: clamp(14px, 1.6cqw, 23px);
  margin-top: 5px;
  gap: 7px;
  color: var(--muted);
  letter-spacing: -0.02em;
  flex-wrap: wrap;
}
.compare b {
  color: var(--ink);
}
.delta p {
  padding-top: 13px;
  border-top: 1px solid var(--line);
}
.list,
.meters {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 16px;
}
.paths {
  max-height: 425px;
  overflow: auto;
  scrollbar-width: thin;
}
.paths article {
  gap: 14px;
  padding: 14px 0;
  border-top: 1px solid var(--line);
}
.paths article:first-child {
  padding-top: 0;
  border-top: 0;
}
.paths article:last-child {
  padding-bottom: 0;
}
.record {
  min-width: 0;
  margin-right: auto;
}
.paths h3 {
  gap: 7px;
  line-height: 1.5;
  font-weight: 575;
  overflow-wrap: anywhere;
}
.paths h3 svg {
  color: var(--accent);
}
.paths article > b {
  white-space: nowrap;
}
.paths small {
  display: block;
  margin-top: 5px;
}
.paths button.btn {
  border-radius: 30px;
  background: var(--soft);
  border-color: transparent;
  color: var(--accent);
}
.nothing {
  display: grid;
  justify-items: center;
  gap: 10px;
  padding: 24px 10px;
  text-align: center;
  color: var(--muted);
}
.meters header span {
  white-space: nowrap;
}
.meters article header > b {
  font-weight: 545;
  overflow-wrap: anywhere;
}
.meters article header span > b {
  color: var(--ink);
}
.bar {
  height: 6px;
  margin: 7px 0 2px;
  position: relative;
  background: var(--line);
  border-radius: 8px;
}
.bar i {
  display: block;
  background: linear-gradient(90deg, #42a0f8, #157cf6);
  height: 100%;
  border-radius: 8px;
  transition: width 0.4s;
}
.bar .hot {
  background: #f3983b;
}
.bar em {
  position: absolute;
  width: 2px;
  top: -2px;
  height: 10px;
  border-radius: 1px;
  background: var(--ink);
  transform: translateX(-1px);
}
.note {
  border-top: 1px solid var(--line);
  padding-top: 12px;
}
.config {
  gap: 17px;
}
.config .warning {
  color: light-dark(#b52d18, #ff9a8c);
}
.brands {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  font-size: 13px;
}
.brands label {
  overflow-wrap: anywhere;
}
.config select {
  max-width: 100%;
  text-overflow: ellipsis;
}
.reset {
  margin-right: auto;
}
@container (max-width:960px) {
  .hero {
    grid-template-columns: minmax(0, 1.3fr) minmax(295px, 1fr);
  }
  .modes button {
    font-size: 13px;
    padding-inline: 12px;
  }
  .compare {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .paths article {
    flex-wrap: wrap;
  }
  .paths .record {
    width: 100%;
  }
}
@container (max-width:765px) {
  .hero,
  .details {
    grid-template-columns: minmax(0, 1fr);
  }
  .world {
    height: clamp(206px, 50cqw, 328px);
  }
  .modes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .modes button {
    gap: 5px;
    padding-inline: 4px;
  }
  .knobs select {
    width: 59%;
  }
  .paths .record {
    width: auto;
  }
}
@container (max-width:520px) {
  .head .actions {
    gap: 6px;
  }
  .pill {
    padding-inline: 11px;
    font-size: 12px;
    gap: 4px;
  }
  .modes button {
    font-size: 12px;
    height: 36px;
  }
  .lens {
    gap: 11px;
  }
  .switch button {
    padding: 6px 8px;
    font-size: 12px;
  }
  .lens header {
    flex-wrap: wrap;
  }
  .caption,
  .caption .link,
  .notice,
  .meters article header span,
  .note,
  .delta header > span,
  .delta p,
  small {
    font-size: 12px;
  }
  .panel {
    border-radius: 20px;
  }
  .paths .record {
    width: 100%;
  }
  .paths h3 {
    font-size: 14px;
  }
  .delta header {
    justify-content: flex-start;
  }
  .compare {
    gap: 12px 7px;
  }
  .compare > div > div {
    gap: 4px;
    font-size: 14px;
  }
  .compare > div:last-child {
    grid-column: 1/-1;
  }
  .compare > div:nth-child(3) {
    grid-column: 1/-1;
  }
  .actions {
    width: 100%;
    justify-content: flex-end;
  }
  .head .actions {
    justify-content: flex-start;
  }
  .list > header {
    flex-wrap: wrap;
  }
}
@container (max-width:355px) {
  .modes button svg {
    display: none;
  }
  .switch button {
    padding-inline: 6px;
  }
  .list > header h2 small {
    display: block;
    margin-left: 0;
  }
}
</style>
