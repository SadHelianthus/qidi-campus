<script setup lang="ts">
import { useAmbience } from './ambience'
import CampusSky from './CampusSky.vue'
import SceneControl from './SceneControl.vue'
import RollingNumber from './RollingNumber.vue'
import { ref, computed, watch, onMounted, onUnmounted } from 'vue'
import {
  Footprints,
  Route,
  ClipboardCheck,
  SlidersHorizontal,
  LocateFixed,
  ScanBarcode,
  RotateCcw,
  Search,
  Minus,
  Plus,
  Boxes,
  CalendarClock,
  Sparkles,
  MapPin,
  ArrowUpRight,
  ChevronRight,
  Warehouse,
  Maximize,
  Minimize,
} from '@lucide/vue'
import { api, state, go, can, allowed, enterScene } from './store'
import { useLive, openBox, sizes, useBranches, siteLabel, type Warehouse as Data } from './station'
import RackTools from './RackTools.vue'
import { route } from './route'
import type { warehouseScene } from './warehouseScene'
const { site, sites, title, loadSites, ids } = useBranches()
const data = ref<Data>(),
  selected = ref('A03'),
  query = ref(''),
  flat = ref(false),
  unsupported = ref(false),
  host = ref<HTMLElement>(),
  detail = ref<HTMLElement>(),
  large = ref(false)
const { error, connected, sync } = useLive(async () => {
  await loadSites()
  const result = await api<Data>('/warehouse?site=' + site.value)
  if (!data.value) {
    // Keep parcel deep links usable even when the client falls back to the flat map.
    const parcel = ids.length === 1 && result.parcels.find((p) => p.id === ids[0])
    if (parcel) choose(parcel.rack, parcel.id)
    else if (site.value !== 1) {
      selected.value = result.racks.find((r) => r.capacity && r.used)?.code || result.racks[0]?.code || ''
    }
  }
  data.value = result
})
const racks = computed(() => data.value?.racks || [])
const rack = computed(() => racks.value.find((r) => r.code === selected.value))
const capacity = computed(() => racks.value.reduce((n, r) => n + r.capacity, 0))
const used = computed(() => racks.value.reduce((n, r) => n + (r.capacity ? r.used : 0), 0))
const utilization = computed(() => used.value / Math.max(capacity.value, 1))
const percent = computed(() => (utilization.value * 100).toFixed(1) + '%')
const pressure = computed(() =>
  utilization.value >= 0.85 ? 'warning' : utilization.value >= 0.65 ? 'busy' : '',
)
const extra = computed(() => (data.value?.parcels.length || 0) - used.value)
const list = computed(() => data.value?.parcels.filter((p) => p.rack === selected.value) || [])
const slotStock = computed(() => new Map(list.value.map((p) => [p.slot, p])))
const targetSlot = computed(() => {
  const r = rack.value
  if (!r || data.value?.target[r.size] !== r.code) return 0
  const label = data.value.recommended[r.size]
  return Number(label?.split('-').at(-1)) - r.first + 1
})
const free = computed(() => capacity.value - used.value)
function revealSuggestion(size: string) {
  const code = data.value?.target[size]
  if (!code) return
  choose(code)
  if (!flat.value) scene?.reset()
}
const term = computed(() => query.value.trim().toUpperCase())
const matchedRack = computed(() => term.value && racks.value.find((r) => r.capacity && r.code === term.value))
const hits = computed(() =>
  term.value
    ? data.value?.parcels
        .filter((p) => [p.shelf, p.tracking, p.rack].some((v) => v.toUpperCase().includes(term.value)))
        .slice(0, matchedRack.value ? 5 : 6)
    : [],
)
const walking = ref(false),
  tool = ref<'layout' | 'check'>(),
  focus = ref(0),
  planned = ref<number[]>(ids)
const pickList = computed(() => data.value?.parcels.filter((p) => planned.value.includes(p.id)) || [])
const path = computed(() =>
  route(
    racks.value,
    pickList.value.map((p) => p.rack),
  ),
)
const visual = computed(() => racks.value.find((r) => r.position !== null))
let scene: ReturnType<typeof warehouseScene> | undefined,
  make: typeof warehouseScene | undefined,
  revision = -1
function choose(code: string, id = 0) {
  selected.value = code
  query.value = ''
  focus.value = id
}
function runSearch() {
  if (matchedRack.value) {
    choose(matchedRack.value.code)
    reset()
  } else if (hits.value?.length) locate(hits.value[0].id)
}
function locate(id: number) {
  const p = data.value?.parcels.find((p) => p.id === id)
  if (!p) return
  choose(p.rack, id)
  if (!rack.value?.capacity) return
  if (!unsupported.value) flat.value = false
  walking.value = false
  scene?.fly(selected.value, id)
}
function stepWalk(on: boolean) {
  walking.value = on
  if (on) flat.value = false
  scene?.walk(on)
}
function view(mode: string) {
  stepWalk(false)
  flat.value = mode === 'flat'
}
function reset() {
  stepWalk(false)
  focus.value = 0
  scene?.reset()
}
function showRoute(ids: number[]) {
  planned.value = ids
  reset()
}
function render() {
  const store = data.value
  if (!store) return
  if (!rack.value && visual.value) selected.value = visual.value.code
  if (focus.value && !store.parcels.some((b) => b.id === focus.value)) focus.value = 0
  if (pickList.value.length < planned.value.length) planned.value = pickList.value.map((p) => p.id)
  if (!make || !host.value || unsupported.value) return
  const initial = !scene
  if (!scene || revision !== store.rev) {
    scene?.dispose()
    walking.value = false
    try {
      scene = make(host.value, choose, store.racks)
      scene.ambience(phase.value, weather.value)
      revision = store.rev
    } catch {
      unsupported.value = true
      flat.value = true
      return
    }
  }
  scene.update(store.racks, store.parcels, selected.value, focus.value, path.value.points)
  if (initial && focus.value && !flat.value) scene.fly(selected.value, focus.value)
}
watch([data, selected, focus, path], render)
// Reveal the result inside both scroll panels without moving the page or camera.
watch(
  [focus, selected, targetSlot],
  () => {
    for (const panel of detail.value?.querySelectorAll<HTMLElement>('.slots, .inventory') || []) {
      const item = panel.querySelector<HTMLElement>(focus.value ? '.focused, .found' : '.suggested')
      panel.scrollTop = item ? item.offsetTop - (panel.clientHeight - item.offsetHeight) / 2 : 0
    }
  },
  { flush: 'post' },
)
function key(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    if (walking.value) stepWalk(false)
    else large.value = false
  }
}
function saved() {
  tool.value = undefined
  void sync()
}
onMounted(async () => {
  window.addEventListener('keydown', key)
  try {
    // Paint the sky and controls before WebGL compiles its first shaders.
    const [module] = await Promise.all([
      import('./warehouseScene'),
      new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))),
    ])
    if (!host.value) return
    make = module.warehouseScene
    render()
  } catch {
    unsupported.value = true
    flat.value = true
  }
})
onUnmounted(() => {
  window.removeEventListener('keydown', key)
  scene?.dispose()
})
const { phase, weather } = useAmbience()
watch([phase, weather], ([p, w]) => scene?.ambience(p, w))
</script>
<template>
  <div class="page-heading">
    <div class="site-heading">
      <h1>智能仓库</h1>
      <select
        v-if="sites.length > 1"
        aria-label="选择仓库站点"
        :value="site"
        @change="go('warehouse', 'site:' + ($event.target as HTMLSelectElement).value)"
      >
        <option v-for="b in sites" :key="b.id" :value="b.id">{{ siteLabel(b) }}</option>
      </select>
      <span v-else-if="title" class="station-name">{{ title }}</span>
      <span v-if="capacity" class="occupancy" :class="pressure">
        {{ free <= 0 ? '已满' : pressure === 'warning' ? '容量预警' : '库位使用率' }} {{ percent }}
      </span>
      <button
        v-if="title && allowed('campus')"
        class="link campus-link"
        aria-label="在数字校园中查看本站"
        @click="enterScene('campus', 'site:' + site)"
      >
        <MapPin :size="14" />数字校园
      </button>
    </div>
    <div class="ops">
      <button class="btn" :disabled="!data" @click="tool = 'check'"><ClipboardCheck :size="16" />盘点</button>
      <button class="btn" :disabled="!data" @click="tool = 'layout'">
        <SlidersHorizontal :size="16" />编辑布局
      </button>
      <button v-if="state.admin && site === 1" class="btn primary" @click="go('intake')">
        <ScanBarcode :size="17" />扫码入库
      </button>
      <button
        v-else-if="site && can('manage_queue')"
        class="btn primary"
        @click="go('queue', 'site:' + site)"
      >
        <CalendarClock :size="17" />预约叫号
      </button>
    </div>
  </div>
  <RackTools
    v-if="tool && data"
    :mode="tool"
    :title="title"
    :warehouse="data"
    :code="selected"
    @close="tool = undefined"
    @saved="saved"
  />
  <div v-if="error" class="problem">{{ error }}</div>
  <div class="layout">
    <section class="map card" :class="{ large }" :data-phase="phase" :data-weather="weather">
      <CampusSky :phase="phase" :weather="weather" panorama v-if="!flat" />
      <div class="bar">
        <div class="finder">
          <form class="search-box" @submit.prevent="runSearch">
            <Search :size="16" /><input
              v-model="query"
              type="search"
              aria-label="搜索运单号、货架号"
              placeholder="搜索运单号、货架号"
              @keydown.esc="query = ''"
            />
          </form>
          <div class="matches" v-if="term">
            <button v-if="matchedRack" @click="runSearch">
              <b>定位货架 {{ matchedRack.code }}</b>
              <span>{{ matchedRack.used }} / {{ matchedRack.capacity }} 件</span>
            </button>
            <button v-for="p in hits" :key="p.id" @click="locate(p.id)">
              <b>{{ site === 1 ? p.shelf : p.rack + ' · ' + p.shelf }}</b><span class="truncate">{{
                p.tracking
              }}</span>
            </button>
            <div v-if="!matchedRack && !hits?.length" class="muted">本站未找到匹配的货架或包裹</div>
          </div>
        </div>
        <SceneControl :phase="phase" :weather="weather" v-if="!flat" />
        <div class="tabs">
          <button :class="{ active: !flat && !walking }" :disabled="unsupported" @click="view('3d')">
            3D
          </button>
          <button :class="{ active: flat }" @click="view('flat')">平面</button>
          <button :class="{ active: walking }" :disabled="unsupported" @click="stepWalk(!walking)">
            漫游
          </button>
        </div>
      </div>
      <div ref="host" class="stage" v-show="!flat"></div>
      <div v-if="flat" class="flat">
        <p class="muted" v-if="unsupported">当前设备无法启用 WebGL，已切换至平面图。</p>
        <div class="grid">
          <button
            v-for="r in racks.filter((r) => r.position !== null)"
            :style="{ gridRow: 6 - Math.floor(r.position! / 6), gridColumn: (r.position! % 6) + 1 }"
            :key="r.code"
            :class="{ selected: r.code === selected }"
            @click="choose(r.code)"
          >
            {{ r.code }}<small>{{ r.used }} / {{ r.capacity }}</small
            ><i><span :style="{ width: Math.min(100, (r.used / r.capacity) * 100) + '%' }"></span></i>
          </button>
        </div>
      </div>
      <div v-if="!walking && !flat" class="legend">
        <i></i>正常<i></i>超期<i></i>异常 <button v-if="focus" class="link" @click="reset">返回全景</button>
      </div>
      <div class="tools">
        <div v-if="walking" class="walk">
          <button class="btn small" @click="stepWalk(false)">退出漫游</button>
          <button
            class="icon-btn"
            v-for="(icon, key) in { left: '↶', forward: '↑', back: '↓', right: '↷' }"
            :key="key"
            @click="scene?.step(key)"
          >
            {{ icon }}</button><small>拖动环视 · WASD 行走</small>
        </div>
        <span v-else>{{ flat ? '选择货架查看在库包裹' : '拖动旋转 · 滚轮缩放 · 点击选架' }}</span>
        <template v-if="!flat && !walking">
          <button class="icon-btn" title="缩小" @click="scene?.zoom(0.83)"><Minus :size="17" /></button>
          <button class="icon-btn" title="放大" @click="scene?.zoom(1.2)"><Plus :size="17" /></button>
          <button class="icon-btn" title="重置视角" @click="reset">
            <RotateCcw :size="16" />
          </button>
        </template>
        <button class="icon-btn" :title="large ? '退出放大' : '放大画布'" @click="large = !large">
          <component :is="large ? Minimize : Maximize" :size="16" />
        </button>
      </div>
    </section>
    <section ref="detail" class="card detail">
      <header>
        <div>
          <MapPin :size="18" />
          <h2>货架详情</h2>
        </div>
        <select @change="reset" v-model="selected" aria-label="选择货架">
          <option v-for="r in racks" :key="r.code">{{ r.code }}</option>
        </select>
      </header>
      <div v-if="rack" class="rack-info">
        <b
          >{{ rack.code }} <small>{{ sizes[rack.size] }}区</small></b
        >
        <span
          >{{ rack.used }} <span class="muted">/ {{ rack.capacity || '—' }} 件</span></span
        >
      </div>
      <p class="rack-activity" v-if="rack?.capacity">
        近 14 天取件 {{ rack.turns }} 次
        <span v-if="targetSlot"><Sparkles :size="13" /> 推荐 {{ data?.recommended[rack.size] }}</span>
      </p>
      <div v-if="rack?.capacity" class="slots">
        <button
          v-for="n in rack.capacity"
          :key="n"
          :class="{
            filled: slotStock.has(n),
            suggested: targetSlot === n,
            focused: focus && slotStock.get(n)?.id === focus,
          }"
          :title="slotStock.get(n)?.tracking || (targetSlot === n ? '推荐货位' : '空闲')"
          :disabled="!slotStock.has(n)"
          @click="locate(slotStock.get(n)!.id)"
        >
          {{ n + rack.first - 1 }}
        </button>
      </div>
      <button
        class="plan"
        v-if="rack?.capacity"
        :disabled="!list.length && !planned.length"
        @click="showRoute(planned.length ? [] : list.map((p) => p.id))"
      >
        <Route :size="15" />{{ planned.length ? '清除拣货路线' : '规划到此架的路线' }}
      </button>
      <div class="inventory">
        <div class="item" v-for="p in list" :key="p.id" :class="{ found: p.id === focus }">
          <input
            v-if="rack?.capacity"
            type="checkbox"
            v-model="planned"
            :value="p.id"
            :aria-label="'加入拣货 ' + p.tracking"
          />
          <button @click="state.admin ? openBox(p.id) : locate(p.id)">
            <strong>{{ site === 1 ? p.shelf.slice(4) || p.shelf : p.shelf }}</strong>
            <div>
              <b class="truncate">{{ p.tracking }}</b>
              <p>
                {{ p.carrier
                }}<template v-if="p.recipientId">
                  · {{ state.users.find((u) => u.id === p.recipientId)?.name }}</template
                >
                <span v-if="p.blocked"> · 异常</span><span v-else-if="p.reserved"> · 服务中</span>
              </p>
            </div>
            <ChevronRight v-if="state.admin" :size="16" />
          </button>
          <button
            v-if="rack?.capacity"
            class="locate icon-btn"
            :aria-label="'定位 ' + p.tracking"
            @click="locate(p.id)"
          >
            <LocateFixed :size="16" />
          </button>
        </div>
        <p class="empty" v-if="!list.length">该货架为空</p>
      </div>
    </section>
  </div>
  <div class="card trail" v-if="planned.length">
    <Footprints :size="18" /><b>拣货 {{ planned.length }} 件</b> <span>服务台</span
    ><button class="link" v-for="c in path.order" :key="c" @click="choose(c)">
      <ChevronRight :size="14" />{{ c }}
    </button>
    <span v-if="path.order.length"
      >约 {{ path.meters.toFixed(1) }} 米 · {{ Math.ceil(path.meters / 1.2) }} 秒</span
    >
    <span v-if="path.order.length > 1" class="comparison"
      >就近路线 {{ path.before.toFixed(1) }} 米 / {{ Math.ceil(path.before / 1.2) }} 秒 ·
      {{ path.order.length <= 12 ? '最短路线' : '优化路线' }}省
      {{ (path.before - path.meters).toFixed(1) }} 米，约
      {{ Math.ceil(path.before / 1.2) - Math.ceil(path.meters / 1.2) }} 秒（步速 1.2 米/秒，不含折返）</span
    >
    <span v-if="path.excluded.length">以下货架未计入路线，请人工查找 {{ path.excluded.join('、') }}</span
    ><button class="link" @click="showRoute([])">清空</button>
  </div>
  <section class="card bottom">
    <div class="overview">
      <header>
        <div>
          <Warehouse :size="18" />
          <h2>{{ title }}</h2>
        </div>
        <small>{{ connected ? '实时同步' : '定时同步' }}</small>
      </header>
      <b
        ><RollingNumber :value="used" /> <span>/ {{ capacity }} 件</span></b
      >
      <div
        class="usage"
        :class="pressure"
        role="meter"
        aria-label="本站库位使用量"
        :aria-valuenow="used"
        :aria-valuemax="capacity"
      >
        <i :style="{ width: percent }"></i>
      </div>
      <p class="muted">
        使用率 {{ percent }} · 空余 {{ free }} 位
        <span v-if="extra"> · 其他位置 {{ extra }} 件</span>
      </p>
    </div>
    <div class="recommend">
      <header>
        <div>
          <Boxes :size="18" />
          <h2>推荐空位</h2>
        </div>
      </header>
      <div class="row">
        <button
          v-for="s in ['S', 'M', 'L']"
          :key="s"
          :disabled="!data?.recommended[s]"
          @click="revealSuggestion(s)"
        >
          <span
            >{{ sizes[s]
            }}<template v-if="site !== 1 && data?.target[s]"> · {{ data.target[s] }}</template></span
          >
          <b>{{ data?.recommended[s] || (racks.some((r) => r.size === s) ? '已满' : '未设分区') }}</b>
          <ArrowUpRight v-if="data?.target[s]" :size="15" />
        </button>
      </div>
      <p v-if="data" class="basis">
        {{
          data.samples
            ? '本站近 28 天参考 ' + data.samples + ' 件，平均停留约 ' + data.hours + ' 小时'
            : '暂无历史记录，暂按停留 24 小时估算'
        }}。 结合尺寸、货架取件频率和空余量推荐。入库时会按收件人的取件记录调整。
      </p>
    </div>
  </section>
</template>
<style scoped>
.site-heading,
.rack-activity,
.rack-activity span {
  display: flex;
  align-items: center;
  gap: 8px;
}
.site-heading {
  flex-wrap: wrap;
  gap: 14px;
  min-width: 0;
}
.page-heading {
  flex-wrap: wrap;
}
.site-heading select {
  max-width: min(265px, 100%);
  height: 36px;
  border-radius: 99px;
  padding-inline: 14px;
  font-size: 13px;
  font-weight: 500;
  border: 0;
  box-shadow: var(--elevation);
}
.station-name {
  font-size: 14px;
  color: var(--subtle);
}
.campus-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 13px;
}
.occupancy {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  border-radius: 99px;
  font-size: 12px;
  font-weight: 550;
  font-variant-numeric: tabular-nums;
  color: var(--green);
  background: color-mix(in srgb, currentColor 9%, transparent);
}
.occupancy::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}
.busy {
  color: light-dark(#985900, #ffb65d);
}
.warning {
  color: light-dark(#b8303b, #ff8691);
}
.usage:is(.busy, .warning) i {
  background: currentColor;
}
.rack-activity {
  justify-content: space-between;
  font-size: 11px;
  color: var(--muted);
  margin: -4px 0 13px;
  flex-wrap: wrap;
}
.rack-activity span {
  color: var(--green);
  gap: 4px;
}
.slots .suggested {
  background: color-mix(in srgb, var(--green) 12%, transparent);
  color: var(--green);
  font-weight: 650;
  box-shadow: inset 0 0 0 1px currentColor;
}
.slots button.focused,
.slots button:hover:enabled {
  color: white;
  background: var(--brand);
}
.usage {
  height: 5px;
  overflow: hidden;
  background: var(--line);
  border-radius: 99px;
  margin: 12px 0;
}
.usage i {
  height: 100%;
  border-radius: 99px;
  display: block;
  background: linear-gradient(90deg, var(--brand), #5ba7f5);
  transition: width 0.32s var(--ease-out);
}
.overview h2 {
  overflow-wrap: anywhere;
}
.overview small {
  white-space: nowrap;
}
.recommend .basis {
  margin-top: 12px;
}
.recommend .row button {
  min-width: 0;
  gap: 6px;
  flex-wrap: wrap;
  background: var(--tint);
  border-radius: 14px;
}
.recommend .row button:hover:enabled {
  background: var(--soft);
  transform: translateY(-2px);
}
.recommend .row button:hover:enabled b {
  color: var(--accent);
}
.matches b {
  white-space: nowrap;
}
@media (max-width: 600px) {
  .site-heading {
    gap: 8px;
  }
  .site-heading select {
    max-width: min(53vw, 210px);
  }
  .recommend .row button {
    font-size: 12px;
  }
  .recommend .row b {
    font-size: 13px;
  }
}

.layout {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(288px, 27%);
  gap: 18px;
  --height: clamp(530px, 43vw, 775px);
}
.map,
.detail {
  height: var(--height);
  display: flex;
  flex-direction: column;
}
.map {
  background: var(--tint);
  container-type: inline-size;
  position: relative;
  overflow: hidden;
  border-color: light-dark(#dfe5ec, var(--stroke));
}
.map.large {
  position: fixed;
  inset: 12px;
  height: auto;
  z-index: 40;
  box-shadow: 0 0 0 20px #2c3444aa;
}
.bar,
.tools,
header,
header div,
.rack-info,
.inventory button,
.row,
.row button {
  display: flex;
  align-items: center;
  gap: 10px;
}
.bar,
header,
.rack-info {
  justify-content: space-between;
}
.bar {
  padding: 18px 18px 0;
}
.bar .tabs {
  background: light-dark(#e5eaf0, var(--tint));
}
.finder {
  position: relative;
  min-width: 0;
}
.search-box {
  width: min(225px, 100%);
  font-size: 13px;
}
.matches {
  position: absolute;
  top: 44px;
  left: 0;
  width: min(280px, 90cqw);
  max-height: 245px;
  overflow: auto;
  background: light-dark(white, var(--paper));
  padding: 9px;
  box-shadow: 0 8px 36px #15254320;
  border-radius: 13px;
  z-index: 2;
}
.matches button {
  display: flex;
  gap: 14px;
  padding: 10px;
  width: 100%;
  font-size: 13px;
}
.matches button:hover {
  background: var(--soft);
}
.matches b {
  color: var(--accent);
}
.stage {
  flex: 1;
  min-height: 0;
  overflow: hidden;
}
.stage :deep(canvas) {
  display: block;
  animation: reveal-racks 0.36s var(--ease-out);
}
@keyframes reveal-racks {
  from {
    opacity: 0;
    transform: translateY(6px);
  }
}
.tools {
  padding: 0 17px 17px;
  gap: 6px;
}
.tools span {
  margin-right: auto;
  color: light-dark(#7b8494, var(--muted));
  font-size: 12px;
}
.icon-btn {
  background: light-dark(white, var(--paper));
  box-shadow: 0 2px 4px #374c670a;
}
.flat {
  margin: auto;
  width: 100%;
  padding: 16px;
}
.grid {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 8px;
  direction: ltr;
}
.grid button {
  background: light-dark(white, var(--paper));
  border: 1px solid transparent;
  color: light-dark(#3f5268, var(--secondary));
  border-radius: 9px;
  padding: 11px 0;
  font-weight: 650;
  direction: ltr;
}
.grid button.selected,
.grid button:hover {
  border-color: var(--accent);
  color: var(--accent);
}
.grid small {
  display: block;
  font-size: 11px;
  font-weight: 450;
}
.grid i {
  display: block;
  height: 4px;
  width: 72%;
  background: var(--line);
  margin: 6px auto 0;
}
.grid i span {
  display: block;
  background: var(--accent);
  height: 100%;
}
.detail {
  padding: 20px;
}
header svg {
  color: var(--accent);
}
header small {
  color: var(--green);
}
header select {
  max-width: 108px;
  font-size: 13px;
  height: 32px;
  padding: 0 8px;
}
.rack-info {
  margin: 18px 0 13px;
}
.rack-info b,
.overview b {
  font-size: 25px;
  font-weight: 670;
}
.rack-info small,
.overview span {
  font-weight: 400;
  font-size: 13px;
  color: var(--muted);
}
.slots {
  position: relative;
  display: grid;
  gap: 5px;
  grid-template-columns: repeat(6, 1fr);
  margin-bottom: 17px;
  max-height: 130px;
  overflow: auto;
  scrollbar-width: thin;
  flex-shrink: 0;
}
.slots button {
  min-width: 0;
  opacity: 1;
  font-variant-numeric: tabular-nums;
  line-height: 27px;
  background: light-dark(#f4f6f9, var(--tint));
  text-align: center;
  color: var(--muted);
  border-radius: 6px;
  font-size: 11px;
}
.slots .filled {
  background: var(--soft);
  color: var(--accent);
  font-weight: 600;
}
.inventory {
  position: relative;
  overflow: auto;
  scrollbar-width: thin;
  flex: 1;
}
.inventory button {
  text-align: left;
  width: 100%;
  border-top: 1px solid var(--line);
  padding: 12px 0;
}
.inventory strong {
  background: var(--canvas);
  font-size: 12px;
  border-radius: 9px;
  min-width: 32px;
  padding-inline: 6px;
  white-space: nowrap;
  text-align: center;
  line-height: 32px;
}
.inventory button:hover {
  color: var(--accent);
}
.inventory svg {
  color: light-dark(#a7afbd, var(--muted));
  margin-left: auto;
}
.inventory div {
  min-width: 0;
}
.inventory b {
  display: block;
  font-size: 13px;
  font-weight: 550;
}
.inventory p,
.bottom p {
  font-size: 12px;
  color: var(--muted);
  margin-top: 3px;
}
.bottom {
  display: grid;
  grid-template-columns: 1fr 2fr;
  padding: 20px 24px;
  gap: 27px;
  margin-top: 18px;
}
.bottom header {
  margin-bottom: 12px;
}
.recommend {
  padding-left: 26px;
  border-left: 1px solid var(--line);
}
.row button {
  background: var(--canvas);
  justify-content: space-between;
  padding: 14px 12px;
  border-radius: 12px;
  flex: 1;
  font-size: 13px;
  color: var(--muted);
}
.row button:hover {
  background: var(--soft);
}
.row b {
  font-size: 16px;
  color: var(--ink);
  white-space: nowrap;
}
@media (max-width: 1240px) {
  .bottom {
    grid-template-columns: 1fr 1.7fr;
  }
  .row button {
    flex-direction: column;
    gap: 4px;
    padding: 8px;
  }
  .row svg {
    display: none;
  }
}
@media (max-width: 900px) {
  .layout {
    grid-template-columns: 1fr;
    --height: clamp(375px, 74vw, 540px);
  }
  .inventory {
    max-height: 270px;
  }
  .detail {
    height: auto;
  }
  .bottom {
    grid-template-columns: 1fr;
    gap: 16px;
    padding: 18px;
  }
  .recommend {
    padding: 0;
    border: 0;
  }
  .row b {
    font-size: 14px;
  }
  .tools span {
    font-size: 10px;
  }
  .tools {
    padding: 0 10px 10px;
  }
  .grid {
    gap: 3px;
  }
  .grid button {
    font-size: 12px;
    padding: 6px 0;
  }
  .grid small {
    font-size: 9px;
  }
  .flat,
  .bar {
    padding: 10px;
  }
  .tabs {
    flex-shrink: 0;
  }
}

.ops,
.legend,
.walk,
.item,
.plan,
.trail {
  display: flex;
  align-items: center;
  gap: 9px;
}
.ops,
.walk,
.trail {
  flex-wrap: wrap;
}
.legend {
  position: absolute;
  bottom: 61px;
  left: 19px;
  font-size: 11px;
  padding: 6px 9px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: color-mix(in srgb, var(--paper) 86%, transparent);
  color: var(--muted);
}
.legend i {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #dfa158;
}
.legend i + i {
  background: #478ff8;
}
.legend i + i + i {
  background: #d6485a;
}
.trail {
  padding: 16px 20px;
  margin-top: 14px;
}
.trail > span {
  color: var(--muted);
}
.trail button:last-child {
  margin-left: auto;
}
.walk {
  margin-right: auto;
}
.walk small {
  color: var(--muted);
}
.item {
  gap: 7px;
  border-top: 1px solid var(--line);
}
.item input {
  width: 14px;
  height: 14px;
  accent-color: var(--accent);
  flex-shrink: 0;
}
.item button {
  min-width: 0;
  flex: 1;
  border: none;
}
.item button > div {
  min-width: 0;
}
.item .locate {
  flex: 0 0 26px;
  padding: 0;
  color: var(--muted);
}
.item.found {
  background: var(--soft);
}
.plan {
  padding: 9px 10px;
  background: var(--canvas);
  border-radius: 10px;
  font-size: 12px;
  justify-content: center;
  margin-bottom: 10px;
  color: var(--accent);
}
.map .bar .tabs {
  background: var(--line);
}
.map .bar .tabs button {
  padding: 0 12px;
}
@media (max-width: 720px) {
  .page-heading {
    flex-wrap: wrap;
  }
  .ops .btn {
    height: 34px;
    padding-inline: 10px;
    font-size: 12px;
  }
  .bar .tabs button {
    font-size: 11px;
  }
  .map .bar .tabs button {
    padding: 0 7px;
  }
  .legend {
    left: 10px;
    bottom: 51px;
    font-size: 10px;
  }
  .bar {
    gap: 6px;
  }
  .tools .walk small {
    display: none;
  }
  .tools .walk {
    gap: 4px;
  }
  .walk .icon-btn {
    width: 30px;
  }
  .search-box {
    padding: 0 6px;
  }
  .search-box input {
    font-size: 11px;
  }
}
.bar,
.stage,
.tools {
  position: relative;
}
.bar {
  z-index: 2;
}
.finder {
  margin-right: auto;
}
.map .bar .tabs,
.map .tools,
.map .legend,
.map .search-box {
  background: var(--glass);
  backdrop-filter: var(--frost);
  box-shadow: var(--glass-shadow);
  border: 0;
  border-radius: 24px;
  color: var(--ink);
}
.map .bar .tabs button {
  border-radius: 24px;
  color: var(--subtle);
}
.map .bar .tabs button.active {
  color: var(--accent);
}
.map .tools {
  padding: 4px;
  align-self: flex-end;
  margin: 0 16px 14px;
  max-width: calc(100% - 32px);
}
.map .tools span {
  padding-inline: 12px 6px;
  color: var(--subtle);
}
.map .tools .icon-btn {
  box-shadow: none;
  background: transparent;
  color: var(--ink);
}
.map .tools .icon-btn:hover {
  background: var(--paper);
}
.map .legend {
  left: 18px;
  bottom: 20px;
  padding-inline: 12px;
}
.map .search-box:focus-within {
  outline: 2px solid var(--brand);
}
@container (max-width:660px) {
  .map .legend {
    bottom: 69px;
  }
}
.map .search-box input::placeholder {
  color: light-dark(#535868, #cacdd5);
}
.map .bar .tabs button.active {
  background: var(--paper);
}
@media (max-width: 720px) {
  .map .tools {
    margin: 0 8px 8px;
    max-width: calc(100% - 16px);
  }
  .map .tools span {
    display: none;
  }
  .map .legend {
    left: 10px;
    bottom: 55px;
  }
  .map .legend:not(:has(button)) {
    bottom: 15px;
  }
  .map .tools .walk .btn {
    padding-inline: 9px;
  }
  .map .bar .tabs button {
    padding-inline: 6px;
  }
}
@media (max-width: 365px) {
  .map .legend {
    bottom: 55px !important;
  }
  .map .bar .tabs button {
    padding-inline: 5px;
  }
  .map .search-box input::placeholder {
    color: transparent;
  }
}
</style>
