<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import {
  ArrowUpRight,
  Check,
  CircleAlert,
  Footprints,
  LocateFixed,
  ArrowUp,
  CornerUpLeft,
  CornerUpRight,
  Flag,
  ChevronLeft,
  ChevronRight,
  ChevronDown,
  ChevronUp,
  X,
  Navigation,
  MapPinned,
  SlidersHorizontal,
  Maximize2,
  Route,
  Undo2,
} from '@lucide/vue'
import { api, go, state, type Parcel } from './store'
import { useLive, clock, type Branch } from './station'
import {
  activePlan,
  avenues,
  dormPoint,
  landmarks,
  loadCampusMap,
  roadBetween,
  sitePoint,
  type Point,
} from './deliveryRoute'
import { entrance, maxStops, pickupCounts, walkingMinutes, walkingRoute } from './pickupRoute'
import model from './hbeu.json' with { type: 'json' }
import WalkMap from './WalkMap.vue'
import { usePlan } from './studentPlan'
import { cardinal, directions } from './walkDirections'

const student = state.user.id
const { plan: preferences } = usePlan()
const suggested = Number(String(state.focus).match(/^suggest:(\d+)$/)?.[1])
const sites = ref<Branch[]>([]),
  rev = ref(-1),
  now = ref(Date.now())
const counts = ref(new Map<number, number>())
const explicit = ref<number[] | null>(null),
  roundTrip = ref(false),
  shortest = ref(true),
  active = ref(-1)
const { error, sync } = useLive(async () => {
  if (state.user.role !== 'student' || state.user.id !== student) return
  const [branches, parcels, map] = await Promise.all([
    api<Branch[]>('/branches'),
    api<Parcel[]>('/parcels'),
    loadCampusMap(),
  ])
  if (state.user.id !== student) return
  counts.value = pickupCounts(parcels, student)
  if (rev.value < 0 && suggested && counts.value.has(suggested)) explicit.value = [suggested]
  sites.value = branches
  rev.value = map.rev
  now.value = Date.now()
})
// Resolve a building locally. Profile text and room numbers never go to the map.
const dorms = Object.entries(model.dorms).map(([area, points]) => ({
  area,
  buildings: points.map(([x, z], i) => ({ name: area + (i + 1) + '栋', point: [x, z] as Point })),
}))
const areaPoint = dormPoint((state.user.dorm || '').match(/^.*?[栋楼幢]/u)?.[0] || '')
const profile = dorms.flatMap((d) => d.buildings).find((b) => b.point.join(',') === areaPoint?.join(','))
const source = ref(preferences.value.source)
const additions = computed(() => {
  void rev.value
  return activePlan.buildings.map((b) => ({ ...b, key: 'building:' + JSON.stringify([b.name, b.point]) }))
})
const landmark = computed(
  () =>
    landmarks.find((p) => p.name === source.value) || additions.value.find((p) => p.key === source.value),
)
const startTitle = computed(() => landmark.value?.name || source.value)
const building = computed(() => dormPoint(source.value))
watch(additions, () => {
  if (source.value.startsWith('building:') && !landmark.value) source.value = profile?.name || '图书馆'
})
const origin = computed(() => {
  if (rev.value < 0) return null
  if (building.value) return building.value
  const place = landmark.value
  return place ? entrance(place.point, avenues) : null
})
const index = computed(() => new Map(sites.value.map((b) => [b.id, b])))
const mine = computed(() => sites.value.filter((b) => counts.value.has(b.id)).map((b) => b.id))
const selected = computed(() =>
  (explicit.value ?? mine.value).filter((id) => index.value.has(id)).slice(0, maxStops),
)
const packages = computed(() => selected.value.reduce((n, id) => n + (counts.value.get(id) || 0), 0))
const plan = computed(() => {
  void rev.value
  const stops = selected.value.map((id) => ({ id, point: sitePoint(id) }))
  return walkingRoute(origin.value, stops, roundTrip.value, shortest.value, roadBetween)
})
const time = computed(() => {
  const current = new Date(now.value + 8 * 3600000)
  return current.getUTCHours() * 60 + current.getUTCMinutes()
})
const steps = computed(() =>
  plan.value.legs.map((leg) => {
    const site = leg.id === null ? undefined : index.value.get(leg.id)
    const arrival = time.value + walkingMinutes(leg.cumulative)
    const minute = arrival % 1440
    return {
      ...leg,
      site,
      title: site?.name || startTitle.value,
      arrival: (arrival >= 1440 ? '次日 ' : '') + clock(minute),
      closed: site && (minute < site.opens || minute >= site.closes),
    }
  }),
)
const focused = computed(() => steps.value[active.value])
const key = computed(() =>
  [source.value, selected.value.join(','), roundTrip.value, shortest.value, rev.value].join('/'),
)
watch(key, () => {
  active.value = -1
  cueIndex.value = -1
})
function toggle(id: number) {
  const list = selected.value
  explicit.value = list.includes(id) ? list.filter((s) => s !== id) : [...list, id]
}
function selectAll() {
  const wanted = new Set([...mine.value, ...sites.value.map((b) => b.id)])
  explicit.value = [...wanted].slice(0, maxStops)
}

const size = ref<'mini' | 'normal' | 'tall'>('normal')
const list = ref<HTMLElement>()
const chooser = ref<HTMLElement>()
const handle = ref<HTMLButtonElement>()
const cues = computed(() => directions(plan.value.legs))
const cueIndex = ref(-1)
const cue = computed(() => cues.value[cueIndex.value])
const nextStop = computed(() => cue.value && steps.value[cue.value.leg])
const actionIcon = {
  straight: ArrowUp,
  left: CornerUpLeft,
  right: CornerUpRight,
  back: Undo2,
  arrive: Flag,
}
const actionText = { straight: '向前走', left: '左转', right: '右转', back: '掉头', arrive: '到达' }
const end = computed(() => steps.value.at(-1))
const total = computed(() => Math.round(plan.value.meters).toLocaleString())
const caption = computed(() => {
  const c = cue.value
  if (!c) return ''
  if (c.action === 'arrive') return '到达' + (nextStop.value?.site ? nextStop.value.title : '起点')
  return (
    (c.action === 'straight' ? '朝' + cardinal(c.heading) + '走' : actionText[c.action] + '后走') +
    ' ' +
    Math.round(c.meters) +
    ' 米'
  )
})
const oldFocus = ref(-1)
const previous = ref<HTMLButtonElement>(),
  finish = ref<HTMLButtonElement>()
function preview() {
  const i = active.value < 0 ? 0 : cues.value.findIndex((c) => c.leg === active.value)
  if (!cues.value[i]) return
  oldFocus.value = active.value
  active.value = -1
  cueIndex.value = i
  nextTick(() => finish.value?.focus({ preventScroll: true }))
}
function stopPreview() {
  cueIndex.value = -1
  active.value = oldFocus.value
  nextTick(() => previous.value?.focus({ preventScroll: true }))
}
function focus(i: number, fromList = false) {
  cueIndex.value = -1
  active.value = i
  if (fromList) size.value = 'normal'
  if (i >= 0 && list.value) list.value.scrollTop = 0
}
function collapse() {
  size.value = size.value === 'mini' ? 'normal' : 'mini'
}
function edit() {
  if (size.value === 'mini') size.value = 'normal'
  if (matchMedia('(max-width: 840px)').matches) size.value = 'tall'
  nextTick(() => {
    if (list.value && chooser.value) list.value.scrollTop = chooser.value.offsetTop
  })
}
function complete() {
  size.value = 'normal'
  if (list.value) list.value.scrollTop = 0
}
let down: number | undefined
function dragBegin(e: PointerEvent) {
  if (e.button !== 0) return
  down = e.clientY
  handle.value?.setPointerCapture(e.pointerId)
}
function dragEnd(e: PointerEvent) {
  if (down === undefined) return
  const dy = e.clientY - down
  down = undefined
  if (Math.abs(dy) < 20)
    size.value = size.value === 'tall' ? 'normal' : size.value === 'mini' ? 'normal' : 'tall'
  else if (dy < 0) size.value = size.value === 'mini' && dy > -120 ? 'normal' : 'tall'
  else size.value = size.value === 'tall' && dy < 120 ? 'normal' : 'mini'
}
</script>
<template>
  <div class="walk" :class="[size, { previewing: cue }]" @keydown.esc="cue ? stopPreview() : complete()">
    <p v-if="error" class="error" role="alert">
      {{ error }} <button class="link" @click="sync">重试</button>
    </p>
    <p v-else-if="rev < 0" class="pending">正在读取校园路网和待取包裹…</p>
    <template v-else>
      <WalkMap
        :rev="rev"
        :start="origin"
        :origin-title="startTitle"
        :legs="plan.legs"
        :titles="steps.map((s) => s.title)"
        :active="active"
        :cue="cue"
        @focus="focus"
      />
      <template v-if="cue && nextStop">
        <section class="guidance" aria-label="步行预览" aria-live="polite">
          <component
            :is="actionIcon[cue.action]"
            :size="34"
            :stroke-width="2.5"
            :style="{ transform: cue.action === 'straight' ? 'rotate(' + cue.heading + 'deg)' : undefined }"
          />
          <div>
            <small>路线预览 · 第 {{ cue.leg + 1 }} 段</small>
            <h2>{{ caption }}</h2>
          </div>
          <button aria-label="退出预览" @click="stopPreview" ref="finish"><X :size="19" /></button>
        </section>
        <section class="playback">
          <div>
            <strong>{{ nextStop.title }}</strong><span>{{ nextStop.arrival }} 预计到达</span>
          </div>
          <div class="advance">
            <button aria-label="上一步" @click="cueIndex--" :disabled="cueIndex === 0">
              <ChevronLeft :size="20" />
            </button>
            <div>
              <b
                >{{ cueIndex + 1 }} <em>/ {{ cues.length }}</em></b
              ><progress :value="cueIndex + 1" :max="cues.length" />
            </div>
            <button v-if="cueIndex + 1 < cues.length" aria-label="下一步" @click="cueIndex++">
              <ChevronRight :size="20" />
            </button>
            <button v-else aria-label="完成预览" @click="stopPreview"><Check :size="20" /></button>
          </div>
          <small>{{ nextStop.closed ? '预计到站未营业 · ' : '' }}路线预览未使用实时定位</small>
        </section>
      </template>
      <aside class="route-panel" aria-label="步行取件" v-else>
        <button
          class="grip"
          ref="handle"
          aria-label="调整行程卡片高度"
          :aria-expanded="size === 'tall'"
          @pointerdown="dragBegin"
          @pointerup="dragEnd"
          @pointercancel="down = undefined"
          @click="$event.detail === 0 && (size = size === 'tall' ? 'normal' : 'tall')"
        ></button>
        <header class="walk-title">
          <div>
            <MapPinned :size="18" />
            <h1>步行取件</h1>
            <small>{{
              size === 'mini' && end ? walkingMinutes(plan.meters) + ' 分钟' : '湖北工程学院'
            }}</small>
          </div>
          <button class="home" @click="go('parcels')">我的包裹<ArrowUpRight :size="14" /></button>
          <button
            class="collapse"
            :aria-label="size === 'mini' ? '展开行程' : '收起行程'"
            @click="collapse"
          >
            <component :is="size === 'mini' ? ChevronUp : ChevronDown" :size="18" />
          </button>
        </header>
        <template v-if="size !== 'mini'">
          <div v-if="end && !plan.blocked" class="summary" aria-live="polite">
            <div>
              <strong>{{ walkingMinutes(plan.meters) }}<span> 分钟</span></strong>
              <p>{{ end.arrival }} 到达 · {{ total }} 米</p>
              <p>{{ selected.length }} 站 · {{ packages }} 件待取</p>
            </div>
            <button class="go" @click="preview" ref="previous">
              <Navigation :size="16" fill="currentColor" />路线预览
            </button>
          </div>
          <div ref="list" class="scroll">
            <div v-if="focused" class="segment-summary">
              <Route :size="15" /><span>{{ focused.site?.name || '返回起点' }}</span> ·
              {{ Math.round(focused.meters) }} 米 · {{ walkingMinutes(focused.meters) }} 分钟
            </div>
            <div class="controls">
              <div class="origin">
                <span class="dot"></span>
                <select v-model="source" aria-label="步行起点">
                  <optgroup v-if="preferences.favorites.length" label="常用地点">
                    <option v-for="p in preferences.favorites" :key="p" :value="p">{{ p }}</option>
                  </optgroup>
                  <optgroup label="校园地标附近">
                    <option v-for="place in landmarks" :key="place.name" :value="place.name">
                      {{ place.name }}
                    </option>
                  </optgroup>
                  <optgroup v-if="additions.length" label="新增建筑附近">
                    <option v-for="b in additions" :key="b.key" :value="b.key">{{ b.name }}</option>
                  </optgroup>
                  <optgroup v-for="d in dorms" :key="d.area" :label="d.area">
                    <option v-for="b in d.buildings" :key="b.name" :value="b.name">{{ b.name }}</option>
                  </optgroup>
                </select>

                <button
                  v-if="profile"
                  :disabled="source === profile.name"
                  aria-label="设为我的宿舍"
                  title="设为我的宿舍"
                  @click.prevent="source = profile.name"
                >
                  <LocateFixed :size="17" />
                </button>
              </div>
              <div class="switch" role="group" aria-label="行程类型">
                <button :aria-pressed="!roundTrip" @click="roundTrip = false">单程</button>
                <button :aria-pressed="roundTrip" @click="roundTrip = true">返回起点</button>
              </div>
            </div>
            <div class="subhead">
              <h2>路线详情</h2>
              <button @click="edit"><SlidersHorizontal :size="14" />选择站点</button>
            </div>
            <section class="itinerary" aria-label="取件行程">
              <div v-if="plan.blocked" class="empty-route" role="alert">
                <CircleAlert :size="28" />
                <h2>路网未连通</h2>
                <p>当前起点和站点无法连成完整路线。请更换起点或移除部分站点。</p>
              </div>
              <div v-else-if="!selected.length" class="empty-route">
                <Footprints :size="29" />
                <h2>从哪里开始取件？</h2>
                <p>选择一个或多个校内站点，沿路网规划步行顺序。</p>
                <button class="link" @click="selectAll">
                  预览{{ Math.min(sites.length, maxStops) }}站路线
                </button>
              </div>
              <template v-else>
                <div class="switch compare" role="group" aria-label="路线顺序">
                  <button :aria-pressed="shortest" @click="shortest = true">最短路线</button>
                  <button :aria-pressed="!shortest" @click="shortest = false">选站顺序</button>
                </div>
                <p class="saving" v-if="selected.length > 1 && shortest">
                  {{
                    plan.saved >= 1
                      ? '比选站顺序少走约 ' + Math.round(plan.saved) + ' 米'
                      : '选站顺序已是最短路线'
                  }}
                </p>
                <div class="timeline">
                  <div class="depart">
                    <b>起</b><span>{{ startTitle }}{{ building ? '' : '附近路口' }}</span
                    ><time>{{ clock(time) }}</time>
                  </div>
                  <div
                    class="leg"
                    :class="{ selected: active === i }"
                    v-for="(step, i) in steps"
                    :key="step.id ?? 'return'"
                  >
                    <button
                      class="zoom"
                      :aria-label="'查看第 ' + (i + 1) + ' 段路线'"
                      :aria-pressed="active === i"
                      @click="focus(active === i ? -1 : i, true)"
                    >
                      <b v-if="step.site" :class="{ final: i === steps.length - 1 }">{{ i + 1 }}</b><b
                        v-else
                        ><Undo2 :size="14"
                      /></b>
                      <span
                        >{{ step.site ? step.title : '返回起点'
                        }}<small
                          >{{ Math.round(step.meters) }} 米 · 步行
                          {{ walkingMinutes(step.meters) }} 分钟</small
                        ></span
                      >
                      <time>{{ step.arrival }}</time><Maximize2 :size="13" />
                    </button>
                    <div v-if="step.site" class="details">
                      <span :class="{ warn: step.closed }"
                        >{{ step.closed ? '预计到站未营业 · ' : '' }}{{ clock(step.site.opens) }}–{{
                          clock(step.site.closes)
                        }}</span
                      >
                      <button
                        v-if="counts.get(step.site.id) || step.site.active"
                        @click="go('queue', 'site:' + step.site.id)"
                      >
                        {{ step.site.active ? '查看取号' : counts.get(step.site.id) + ' 件 · 去预约'
                        }}<ArrowUpRight :size="13" />
                      </button>
                    </div>
                  </div>
                </div>
              </template>
            </section>
            <section class="choose" ref="chooser">
              <div class="choose-header">
                <h2>途经站点</h2>
                <div class="tools">
                  <button :aria-pressed="explicit === null" @click="explicit = null">我的待取</button>
                  <button @click="selectAll">
                    {{ sites.length > maxStops ? '选前 ' + maxStops + ' 站' : '全选' }}
                  </button>
                  <button :disabled="!selected.length" @click="explicit = []">清空</button>
                </div>
              </div>
              <div class="chips">
                <button
                  v-for="b in sites"
                  :key="b.id"
                  :aria-pressed="selected.includes(b.id)"
                  :disabled="!selected.includes(b.id) && selected.length >= maxStops"
                  @click="toggle(b.id)"
                >
                  <span class="check"
                    ><Check v-if="selected.includes(b.id)" :size="13" :stroke-width="3"
                  /></span>
                  <span
                    ><strong>{{ b.name }}</strong
                    ><small
                      >{{ b.campus }} ·
                      {{ counts.get(b.id) ? counts.get(b.id) + ' 件待取' : '无自取件' }}</small
                    ></span
                  >
                </button>
              </div>
              <p v-if="sites.length > maxStops">
                一次最多规划 {{ maxStops }} 站，待取站点超出时请分批选择。
              </p>
              <p v-if="!mine.length">目前没有可自取的包裹，可选择感兴趣的站点预览路线。</p>
              <button class="apply" @click="complete">查看行程<ChevronUp :size="15" /></button>
            </section>
            <p class="note">
              按校园示意路网和每秒 1.2
              米估算，仅含步行时间。地标从附近路口起算，实际通行和营业时间以现场为准。
            </p>
          </div>
        </template>
      </aside>
    </template>
  </div>
</template>
<style scoped>
.walk {
  --glass: light-dark(#ffffffdc, #19232fdc);
  --rim: light-dark(#ffffffe6, #ffffff21);
  --blur: blur(28px) saturate(170%);
  --shadow: 0 9px 28px #1627411a, 0 1px 4px #15253a12;
  --card: clamp(346px, 28vw, 385px);
  --safe-top: calc(var(--top) + 25px + env(safe-area-inset-top, 0px));
  --safe-bottom: calc(19px + env(safe-area-inset-bottom, 0px));
  --map-left: calc(var(--card) + 30px);
  --map-right: 10px;
  --map-top: var(--safe-top);
  --map-bottom: var(--safe-bottom);
  --gap: 20px;
  position: fixed;
  inset: 0 0 0 var(--side);
  isolation: isolate;
  background: var(--canvas);
  color: var(--ink);
}
.mini,
.previewing {
  --map-left: 0px;
}
.mini {
  --map-top: calc(var(--safe-top) + 76px);
}
.previewing {
  --map-top: calc(var(--safe-top) + 92px);
  --map-bottom: calc(var(--safe-bottom) + 137px);
}
.route-panel,
.playback,
.guidance,
.pending,
.error {
  position: absolute;
  box-shadow: var(--shadow);
  border: 1px solid var(--rim);
  background: var(--glass);
  backdrop-filter: var(--blur);
  border-radius: 28px;
}
.pending,
.error {
  top: var(--safe-top);
  left: 18px;
  padding: 18px;
}
.route-panel {
  left: 20px;
  top: var(--safe-top);
  max-height: calc(100% - var(--safe-top) - var(--safe-bottom));
  display: flex;
  flex-direction: column;
  width: var(--card);
  overflow: hidden;
  transition: max-height 0.25s var(--ease-out);
}
.walk-title,
.walk-title > div,
.home,
.collapse,
.summary,
.go,
.origin,
.switch,
.choose-header,
.tools,
.check,
.chips button,
.zoom,
.depart,
.details,
.details button,
.segment-summary,
.apply,
.guidance,
.advance,
.subhead,
.subhead button,
.playback > div {
  display: flex;
  align-items: center;
  gap: 8px;
}
.walk-title,
.summary,
.subhead,
.choose-header,
.details,
.advance,
.playback > div {
  justify-content: space-between;
}
.walk-title {
  padding: 18px var(--gap) 0;
  flex: none;
}
.walk-title svg,
.origin svg {
  color: var(--accent);
}
.mini .walk-title {
  padding-bottom: 18px;
}
h1 {
  font-size: 19px;
  letter-spacing: -0.035em;
}
.walk-title small,
.note,
.choose p,
.zoom small,
.details,
.playback small,
.playback span {
  font-size: 12px;
  line-height: 1.5;
  color: var(--muted);
  font-weight: 460;
}
.home {
  margin-left: auto;
  font-size: 12px;
  gap: 1px;
  font-weight: 560;
  color: var(--accent);
  min-height: 30px;
}
.collapse,
.guidance button,
.advance button {
  border-radius: 50%;
  width: 32px;
  height: 32px;
  justify-content: center;
  background: light-dark(#62627912, #ffffff1c);
  flex-shrink: 0;
  display: grid;
  place-items: center;
}
.collapse svg {
  color: var(--muted);
}
.grip {
  display: none;
}
.summary {
  padding: 16px var(--gap);
  flex: none;
}
.summary strong {
  font-size: 36px;
  letter-spacing: -1.5px;
  line-height: 1.2;
  font-weight: 690;
}
.summary strong span {
  font-size: 18px;
  letter-spacing: -0.5px;
}
.summary p {
  font-size: 13px;
  color: var(--subtle);
  margin-top: 3px;
  line-height: 1.4;
}
.summary p + p {
  font-size: 12px;
  color: var(--muted);
}
.go,
.apply {
  background: #0075ed;
  color: white;
  border-radius: 24px;
  padding: 13px 18px;
  font-size: 14px;
  font-weight: 610;
  gap: 6px;
  min-height: 45px;
  box-shadow: 0 4px 10px #0066df22;
}
.go:hover,
.apply:hover {
  background: #0064d5;
}
.go:active,
.apply:active {
  transform: scale(0.96);
}
.scroll {
  padding: 0 var(--gap) 18px;
  overflow-y: auto;
  scrollbar-width: thin;
  scrollbar-color: var(--stroke) transparent;
  overscroll-behavior: contain;
  position: relative;
  scroll-padding-block: 10px;
  border-top: 1px solid var(--line);
}
.origin {
  margin-top: 12px;
  border-radius: 17px;
  gap: 10px;
  padding-inline: 10px;
  background: light-dark(#a1a5ad14, #ced9e514);
}
.origin select {
  flex: 1;
  border: 0;
  background: transparent;
  appearance: auto;
  padding: 0 3px;
  color: var(--ink);
  font-size: 14px;
  font-weight: 570;
  cursor: pointer;
  height: 43px;
}
.origin button {
  padding: 7px;
  border-left: 1px solid var(--line);
}
.dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: #0c82f7;
  box-shadow: 0 0 0 4px #268bff20;
  margin: 0 2px;
}
.switch {
  margin-top: 10px;
  padding: 3px;
  border-radius: 17px;
  gap: 1px;
  background: light-dark(#7e808e19, #a7aec224);
}
.switch button {
  flex: 1;
  padding: 7px 3px;
  border-radius: 15px;
  font-size: 13px;
  color: var(--subtle);
  font-weight: 520;
}
.switch button[aria-pressed='true'] {
  background: light-dark(white, #565963);
  box-shadow: 0 1px 4px #1d325124;
  color: var(--ink);
  font-weight: 600;
}
h2 {
  font-size: 17px;
  letter-spacing: -0.025em;
}
.subhead {
  margin-top: 18px;
}
.subhead button,
.details button,
.tools button {
  color: var(--accent);
  font-size: 13px;
  font-weight: 550;
  gap: 4px;
  min-height: 32px;
}
.saving {
  margin: 10px 0 0;
  font-size: 12px;
  color: var(--green);
  text-align: center;
}
.timeline {
  margin-top: 20px;
}
.timeline b {
  display: grid;
  place-items: center;
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: 50%;
  font-size: 12px;
  background: #007aff;
  color: white;
}
.depart b {
  background: #364768;
}
.timeline .final {
  background: #f44348;
}
.depart,
.zoom {
  width: 100%;
  gap: 11px;
  font-weight: 615;
  text-align: left;
}
.depart span,
.zoom span {
  overflow-wrap: anywhere;
  flex: 1;
}
.leg {
  position: relative;
  padding-top: 20px;
}
.leg:before {
  content: '';
  position: absolute;
  top: 3px;
  left: 11px;
  height: 20px;
  border-left: 2px dotted light-dark(#91afce, #83a5cd);
}
.leg + .leg:before {
  top: -32px;
  height: 54px;
}
.zoom small {
  display: block;
  margin-top: 2px;
}
.zoom svg {
  color: var(--muted);
}
.zoom b svg {
  color: white;
}
.zoom:hover,
.selected .zoom,
.selected .zoom > svg {
  color: var(--accent);
}
.selected .zoom b {
  box-shadow: 0 0 0 4px #157dff23;
}
time {
  font-size: 13px;
  color: var(--subtle);
  font-weight: 520;
}
.details {
  margin: 5px 0 0 35px;
  flex-wrap: wrap;
  gap: 2px;
  min-height: 28px;
}
.details button {
  font-size: 12px;
  min-height: 28px;
  white-space: nowrap;
}
.warn {
  color: light-dark(#a55505, #ffbd69);
  font-size: 11px;
}
.segment-summary {
  padding-top: 10px;
  font-size: 12px;
  color: var(--accent);
  line-height: 1.4;
  white-space: nowrap;
}
.segment-summary span {
  overflow: hidden;
  text-overflow: ellipsis;
}
.choose {
  margin-top: 15px;
  padding-top: 15px;
  border-top: 1px solid var(--line);
}
.choose-header {
  flex-wrap: wrap;
  margin-bottom: 10px;
}
.tools {
  gap: 12px;
}
.tools button {
  color: var(--muted);
  font-size: 12px;
}
.tools button:hover,
.tools button[aria-pressed='true'] {
  color: var(--accent);
}
.chips {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px;
}
.chips button {
  padding: 9px 8px;
  text-align: left;
  border-radius: 16px;
  border: 1px solid var(--line);
  gap: 7px;
  min-width: 0;
}
.chips button[aria-pressed='true'] {
  background: color-mix(in srgb, var(--soft) 72%, transparent);
  border-color: color-mix(in srgb, var(--accent) 35%, transparent);
}
.chips button:hover {
  border-color: var(--accent);
}
.chips strong,
.chips small {
  display: block;
  overflow-wrap: anywhere;
}
.chips strong {
  font-size: 13px;
  font-weight: 580;
}
.chips small {
  font-size: 11px;
  color: var(--muted);
}
.check {
  height: 17px;
  width: 17px;
  flex: none;
  justify-content: center;
  border-radius: 50%;
  border: 1px solid var(--stroke);
}
.chips button[aria-pressed='true'] .check {
  background: #0879e9;
  color: white;
  border-color: transparent;
}
.apply {
  width: 100%;
  margin: 12px 0;
  justify-content: center;
  min-height: 39px;
  padding: 10px;
}
.note,
.choose p {
  margin-top: 12px;
}
.note {
  padding: 2px 0 5px;
  font-size: 11px;
}
.empty-route {
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 10px;
  padding: 20px 10px;
  text-align: center;
}
.empty-route p {
  font-size: 13px;
  color: var(--muted);
}
.empty-route svg {
  color: var(--accent);
}
.guidance,
.playback {
  width: min(365px, calc(100% - 28px));
  left: 50%;
  transform: translateX(-50%);
}
.guidance {
  padding: 14px 16px;
  gap: 14px;
  top: var(--safe-top);
  background: #172638ec;
  color: white;
  border-color: #ffffff20;
}
.guidance small {
  color: #b9c7dc;
  font-weight: 570;
}
.guidance h2 {
  font-size: 21px;
  overflow-wrap: anywhere;
}
.guidance button {
  margin-left: auto;
  background: #ffffff22;
}
.playback {
  padding: 13px var(--gap);
  bottom: var(--safe-bottom);
}
.playback strong {
  font-size: 16px;
  overflow-wrap: anywhere;
}
.playback span {
  flex: none;
  color: var(--ink);
  font-size: 13px;
}
.playback small {
  font-size: 11px;
  display: block;
  text-align: center;
}
.advance {
  margin: 6px 0 8px;
}
.advance button {
  background: var(--brand);
  color: white;
  width: 38px;
  height: 38px;
}
.advance div {
  width: 55%;
  text-align: center;
}
.advance em {
  font-style: normal;
  color: var(--muted);
}
.advance progress {
  display: block;
  width: 100%;
  height: 7px;
  accent-color: #0877ff;
}
@media (max-width: 840px) {
  .walk {
    --map-left: 0px;
    --map-right: 0px;
    --sheet-h: clamp(248px, 38dvh, 342px);
    --map-bottom: calc(var(--safe-bottom) + var(--sheet-h) + 7px);
    --gap: 17px;
  }
  .mini {
    --sheet-h: 74px;
    --map-top: var(--safe-top);
  }
  .previewing {
    --map-bottom: calc(var(--safe-bottom) + 143px);
    --map-top: calc(var(--safe-top) + 95px);
  }
  .route-panel {
    top: auto;
    bottom: var(--safe-bottom);
    left: 50%;
    transform: translateX(-50%);
    width: min(480px, calc(100% - 24px));
    height: var(--sheet-h);
    transition: height 0.28s var(--ease-out);
    border-radius: 27px;
  }
  .tall .route-panel {
    height: calc(100% - var(--safe-top) - var(--safe-bottom) - 74px);
  }
  .walk-title {
    padding: 0 var(--gap);
  }
  .mini .walk-title {
    padding: 0 var(--gap);
  }
  .summary {
    padding: 9px var(--gap) 12px;
  }
  .grip {
    display: grid;
    width: 100%;
    height: 22px;
    place-items: center;
    flex: none;
    touch-action: none;
    cursor: ns-resize;
  }
  .grip:before {
    content: '';
    height: 5px;
    border-radius: 9px;
    width: 39px;
    background: light-dark(#bfc3c8, #79818d);
  }
  .summary strong {
    font-size: 31px;
  }
  .go {
    min-height: 42px;
    padding: 10px 16px;
  }
  .scroll {
    padding-bottom: 25px;
  }
  .segment-summary {
    padding-top: 7px;
  }
  .chips button {
    padding: 11px 8px;
  }
  .origin select {
    font-size: 16px;
  }
}
@media (max-width: 735px) {
  .walk {
    --safe-bottom: calc(89px + env(safe-area-inset-bottom, 0px));
  }
}
@media (max-width: 375px) {
  .walk {
    --gap: 13px;
  }
  .walk-title small {
    display: none;
  }
  .go {
    font-size: 13px;
    padding: 10px 12px;
  }
  .summary p {
    font-size: 12px;
  }

  .summary strong {
    font-size: 28px;
  }
  .home {
    gap: 1px;
  }
  .chips strong {
    font-size: 12px;
  }
  .chips button {
    gap: 5px;
    padding: 10px 6px;
  }
  .choose-header {
    gap: 4px;
  }
  .guidance h2 {
    font-size: 18px;
  }
  .guidance {
    gap: 8px;
  }
}
@media (max-width: 840px) and (max-height: 640px) {
  .walk {
    --sheet-h: 211px;
  }
  .mini {
    --sheet-h: 64px;
  }
  .summary div p + p {
    display: none;
  }
  .summary {
    padding-block: 3px;
  }
  .summary p {
    margin: 0;
  }
  .summary strong {
    font-size: 26px;
  }
  .grip {
    height: 18px;
  }
}
/* Short landscape screens keep the route and the sheet side by side. */
@media (min-width: 545px) and (max-height: 550px) {
  .walk {
    --gap: 14px;
    --card: clamp(242px, 35vw, 320px);
    --map-left: calc(var(--card) + 15px);
    --map-bottom: var(--safe-bottom);
    --map-top: var(--safe-top);
    --map-right: 0px;
  }
  .walk.mini {
    --map-left: 0px;
    --map-top: calc(var(--safe-top) + 58px);
  }
  .route-panel,
  .tall .route-panel {
    left: 10px;
    top: var(--safe-top);
    bottom: auto;
    transform: none;
    width: var(--card);
    height: auto;
    max-height: calc(100% - var(--safe-top) - var(--safe-bottom));
    border-radius: 22px;
  }
  .walk-title,
  .mini .walk-title {
    padding: 10px var(--gap) 0;
  }
  .walk-title small,
  .walk-title > div > svg,
  .grip,
  .summary div p + p {
    display: none;
  }
  .walk-title h1 {
    font-size: 16px;
  }
  .summary {
    padding-block: 6px 10px;
  }
  .summary p {
    font-size: 11px;
    margin: 0;
  }
  .summary strong {
    font-size: 23px;
  }
  .summary strong span {
    font-size: 14px;
  }
  .go {
    font-size: 12px;
    padding: 8px 10px;
    min-height: 36px;
  }
  .go svg {
    display: none;
  }
  .mini .walk-title {
    padding-bottom: 10px;
  }
  .chips {
    grid-template-columns: 1fr;
  }
  .guidance,
  .playback {
    left: 10px;
    transform: none;
    width: var(--card);
    border-radius: 20px;
  }
  .guidance {
    padding: 9px 12px;
    gap: 10px;
  }
  .guidance h2 {
    font-size: 16px;
  }
  .guidance svg {
    width: 23px;
  }
  .guidance button svg {
    width: 18px;
  }
  .playback {
    padding: 10px 12px;
  }
  .playback strong {
    font-size: 13px;
  }
  .playback span {
    font-size: 11px;
  }
  .advance button {
    width: 32px;
    height: 32px;
  }
}
</style>
