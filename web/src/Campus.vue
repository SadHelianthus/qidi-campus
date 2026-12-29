<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  Search,
  Footprints,
  MonitorDot,
  Layers,
  MapPinned,
  Waypoints,
  Sparkles,
  ArrowUpRight,
  ArrowRightLeft,
  MapPin,
  Boxes,
  ChartSpline,
  ChevronLeft,
  ChevronRight,
  Compass,
  Focus,
  Landmark,
  Maximize,
  Minimize,
  Minus,
  Pause,
  Play,
  Plus,
  Route,
  Store,
  Truck,
  UsersRound,
} from '@lucide/vue'
import { allowed, can, api, go, state, enterScene, type Page } from './store'
import { dark, reducedMotion } from './theme'
import { useLive } from './station'
import { stage } from './network'
import type { createCampus } from './campusScene'
import {
  loadCampusMap,
  activePlan,
  dormPoint,
  roadBetween,
  sitePoint,
  landmarks,
  destinations,
  nearby,
  pinPoint,
  streetLabels,
} from './deliveryRoute'
import CampusTime from './CampusTime.vue'
import {
  PanelLeftClose,
  PanelRightClose,
  PanelLeftOpen,
  PanelRightOpen,
  EyeOff,
  Eye,
  X,
  Building2,
  MoveUpRight,
  ChevronDown,
} from '@lucide/vue'
import CampusBoard from './CampusBoard.vue'
import CampusExplorer from './CampusExplorer.vue'
import CampusPhoto from './CampusPhoto.vue'
import CampusPilot from './CampusPilot.vue'
import {
  savedAnchors,
  geoFit,
  introduction,
  type Target,
  type SearchResult,
  type ViewKind,
} from './campusExplore'
import { load, locatePins, type CampusSite as Site } from './campusPins'
type Trip = {
  site: number
  dest: number | null
  building: string
  kind: string
  count: number
  stage: string
}
type Point = [number, number]
const root = ref<HTMLElement>(),
  surface = ref<HTMLCanvasElement>()
const sites = ref<Site[]>([]),
  trips = ref<Trip[]>([]),
  site = ref(Number(String(state.focus).split(':')[1]) || state.user.site || 1)
const selected = computed(() => sites.value.find((s) => s.id === site.value) || sites.value[0])
const jobs = computed(() =>
  trips.value.filter((t) => t.site === selected.value?.id || t.dest === selected.value?.id),
)
const otherJobs = computed(() => trips.value.filter((t) => !jobs.value.includes(t)))
const chosen = ref(0),
  mode = ref<'sites' | 'trips' | 'places' | 'nearby'>('sites')
const browsing = computed(() => mode.value === 'places' || mode.value === 'nearby')
const transfers = computed(() =>
  trips.value.filter((t) => t.kind === 'transfer').reduce((sum, t) => sum + t.count, 0),
)
const compact = ref(window.innerWidth <= 1050)
const listOpen = ref(!compact.value),
  detailsOpen = ref(!compact.value),
  pure = ref(false),
  timeOpen = ref(true)
const dial = ref<InstanceType<typeof CampusTime>>()
const resizePanel = new ResizeObserver(([entry]) => {
  const small = entry.contentRect.width <= 1050
  if (small === compact.value) return
  compact.value = small
  listOpen.value = detailsOpen.value = !small
  if (small && mode.value === 'trips') detailsOpen.value = true
})
function panel(which: 'left' | 'right', force?: boolean) {
  layerMenu.value = false
  const active = which === 'left' ? listOpen : detailsOpen
  active.value = force ?? !active.value
  if (compact.value && active.value) (which === 'left' ? detailsOpen : listOpen).value = false
}
function toggleLayers() {
  layerMenu.value = !layerMenu.value
  if (compact.value && layerMenu.value) listOpen.value = detailsOpen.value = false
}
function togglePure() {
  pure.value = !pure.value
  layerMenu.value = false
}
const explorer = ref<InstanceType<typeof CampusExplorer>>()
const pilot = ref<ViewKind>()
const dorm = ref<Target>()
const photoPreview = ref('')
const controls = ref(savedAnchors())
const place = computed<Target | undefined>(() => {
  if (dorm.value) return dorm.value
  void revision.value
  return focus.value < 0 ? destinations[-focus.value - 1] : undefined
})
const target = computed<Target>(() => {
  if (place.value) return place.value
  const s = selected.value
  if (!s || browsing.value) return landmarks[0]
  return { name: s.name, point: sitePoint(s.anchor || s.id), height: 7 }
})
const coords = computed(() =>
  geoFit(controls.value)
    ?.transform(target.value.point)
    .map((x) => x.toFixed(6))
    .join(' · '),
)
const closest = computed(() => {
  void revision.value
  const p = place.value?.point
  if (!p) return
  return sites.value
    .map((s) => {
      const [x, y] = sitePoint(s.id)
      return { s, meters: Math.round(Math.hypot(p[0] - x, p[1] - y)) }
    })
    .sort((a, b) => a.meters - b.meters)[0]
})

let requested = /^site:\d+:trip:(\d+):(\d+):([a-z]+):(.*)$/.exec(String(state.focus))
const unmatched = ref(false)
const shortNames = ['东苑', '邮政韵达', '菜鸟', '京东', '顺丰', '申通拼多多']
const visibleSites = computed(() =>
  sites.value.filter(
    (s) => s.id === from.value || (!focus.value && mode.value === 'sites' && (s.anchor || s.id <= 6)),
  ),
)

const trip = computed(() => jobs.value[chosen.value] || jobs.value[0])
const northUp = ref(false)
const preview = ref(false),
  focus = ref(0),
  percent = ref(0),
  tour = ref(false),
  expanded = ref(false),
  fallback = ref(false),
  ready = ref(false)
const revision = ref(0)
const layerMenu = ref(false),
  heat = ref(false),
  motion = ref(true)
const times = {
  theme: '外观',
  auto: '自动',
  dawn: '晨曦',
  day: '白天',
  dusk: '黄昏',
  night: '夜晚',
} as const
const weatherNames = { clear: '晴天', cloud: '阴天', rain: '雨天', snow: '飘雪' } as const
const light = ref<keyof typeof times>('auto'),
  weather = ref<keyof typeof weatherNames>('clear')
const nowMinutes = ref(720),
  previewTime = ref<number>()
const minute = computed(
  () =>
    previewTime.value ??
    (light.value === 'auto'
      ? nowMinutes.value
      : light.value === 'theme'
        ? dark.value
          ? 1260
          : 720
        : { dawn: 360, day: 720, dusk: 1080, night: 1260 }[light.value]),
)
const hour = computed(() => minute.value / 60)
function lighting(key: keyof typeof times) {
  dial.value?.pause()
  light.value = key
  previewTime.value = undefined
}
function seek(value: number) {
  previewTime.value = value
}
function tick() {
  const now = new Date(Date.now() + 8 * 3600000)
  nowMinutes.value = now.getUTCHours() * 60 + now.getUTCMinutes()
}
let clock = 0
const phase = computed(() =>
  previewTime.value !== undefined || light.value === 'auto'
    ? hour.value < 5 || hour.value >= 19
      ? 'night'
      : hour.value < 7
        ? 'dawn'
        : hour.value < 17
          ? 'day'
          : 'dusk'
    : light.value === 'theme'
      ? dark.value
        ? 'night'
        : 'day'
      : light.value,
)
function navigate(page: Page) {
  stop()
  if (document.fullscreenElement === root.value) void document.exitFullscreen()
  go(page, page === 'assistant' ? 'ops:' + site.value : 'site:' + site.value)
}
const { connected, error, sync } = useLive(async () => {
  const [data, plan] = await Promise.all([
    api<{ sites: Site[]; trips: Trip[] }>('/campus'),
    loadCampusMap(),
  ])
  if (revision.value !== plan.rev && -focus.value > landmarks.length + nearby.length) focus.value = 0
  revision.value = plan.rev
  sites.value = data.sites
  const last = trip.value
  trips.value = data.trips
  if (last)
    chosen.value = Math.max(
      0,
      jobs.value.findIndex(
        (t) =>
          t.site === last.site &&
          t.dest === last.dest &&
          t.kind === last.kind &&
          t.stage === last.stage &&
          t.building === last.building,
      ),
    )
  if (selected.value) site.value = selected.value.id
  if (requested) {
    const [, source, dest, stage, building] = requested
    requested = null
    const index = jobs.value.findIndex(
      (t) =>
        t.site === Number(source) &&
        (t.dest || 0) === Number(dest) &&
        t.stage === stage &&
        t.building === building,
    )
    if (index >= 0) {
      chosen.value = index
      showTrips()
    } else unmatched.value = true
  }
  if (trip.value) preview.value = false
})
const name = (id: number) => sites.value.find((s) => s.id === id)?.name || '调拨站点'
const to = (t: Trip) => (t.dest ? name(t.dest) : t.building || '楼栋未登记')
const from = computed(() => (mode.value === 'trips' && trip.value ? trip.value.site : site.value))
const endpoint = computed<Point | null>(() => {
  void revision.value
  return preview.value
    ? dormPoint('同大公寓4栋')
    : !trip.value
      ? null
      : trip.value.dest
        ? sitePoint(trip.value.dest)
        : dormPoint(trip.value.building)
})
const route = computed(() => {
  void revision.value
  if (mode.value !== 'trips' || !endpoint.value) return []
  return roadBetween(sitePoint(trip.value?.site || site.value), endpoint.value)
})
const distance = computed(() =>
  route.value.reduce((d, [x, z], i, a) => (i ? d + Math.hypot(x - a[i - 1][0], z - a[i - 1][1]) : 0), 0),
)
const active = computed(() => preview.value || ['moving', 'onway'].includes(trip.value?.stage || ''))
const streets = ref<HTMLElement[]>([])
const markers = new Map<number, HTMLElement>()
const places = landmarks.map(({ name }, i) => ({ name, id: -i - 1 }))
const references = nearby.map(({ name }, i) => ({ name, id: -i - landmarks.length - 1 }))
const locations = computed(() => {
  if (mode.value === 'nearby') return references
  void revision.value
  return [
    ...places,
    ...activePlan.buildings.map(({ name }, index) => ({
      name,
      id: -(places.length + references.length + index + 1),
    })),
  ]
})
watch(locations, () => checkScroll(), { flush: 'post' })
const placePins = computed(() =>
  dorm.value
    ? [{ id: 0, name: dorm.value.name }]
    : focus.value < 0
      ? locations.value.filter((place) => place.id === focus.value)
      : locations.value.slice(0, northUp.value ? 12 : 7),
)
const placeList = ref<HTMLElement>()
const moreLeft = ref(false),
  moreRight = ref(false)
function checkScroll() {
  const list = placeList.value
  if (!list) return
  moreLeft.value = list.scrollLeft > 1
  moreRight.value = list.scrollLeft + list.clientWidth < list.scrollWidth - 1
}
function scrollPlaces(direction: number) {
  const list = placeList.value
  if (!list) return
  list.scrollBy({
    left: direction * Math.max(90, list.clientWidth - 70),
    behavior: reducedMotion.value ? 'instant' : 'smooth',
  })
}
function centerPlace() {
  const list = placeList.value
  const button = list?.querySelector<HTMLElement>('[aria-pressed="true"]')
  if (!list || !button) return
  list.scrollTo({
    left: button.offsetLeft + (button.offsetWidth - list.clientWidth) / 2,
    behavior: reducedMotion.value ? 'instant' : 'smooth',
  })
}
watch(placeList, (list, _, cleanup) => {
  if (!list) return
  const observer = new ResizeObserver(() => {
    checkScroll()
    centerPlace()
  })
  observer.observe(list)
  cleanup(() => observer.disconnect())
})
watch(
  focus,
  (id) => {
    if (id) northUp.value = false
    centerPlace()
  },
  { flush: 'post' },
)
function pin(id: number, el: unknown) {
  if (el instanceof HTMLElement) markers.set(id, el)
  else markers.delete(id)
}
// The strip keeps every landmark selectable when its label would obscure another label or a control.
function positionPlaces(project: (point: Point, height?: number) => number[]) {
  const canvas = surface.value!
  const bounds = canvas.getBoundingClientRect()
  const occupied = Array.from(
    canvas.parentElement!.querySelectorAll(
      '.mode,.camera,.place-dock,.caption,.lightbar,.edge-panel,.map-tools',
    ),
    (el) => el.getBoundingClientRect(),
  )
  function free(box: DOMRect) {
    return (
      box.left > bounds.left + 4 &&
      box.right < bounds.right - 4 &&
      box.top > bounds.top + 4 &&
      box.bottom < bounds.bottom - 4 &&
      !occupied.some(
        (other) =>
          box.left < other.right + 6 &&
          box.right > other.left - 6 &&
          box.top < other.bottom + 6 &&
          box.bottom > other.top - 6,
      )
    )
  }
  const pins = placePins.value.map(({ id }) => {
    const el = markers.get(id)
    if (!el) return
    const elevation = focus.value === id ? (place.value?.height ?? 2) : 2
    const [x, y] = project(dorm.value?.point || pinPoint(id), elevation)
    const w = el.offsetWidth,
      h = el.offsetHeight
    const box = new DOMRect(bounds.left + x - w / 2, bounds.top + y - h, w, h)
    const below = !free(box) && !focus.value
    if (below) box.y += h
    const visible = free(box)
    if (visible) occupied.push(box)
    return { el, x, y, visible, below }
  })
  for (const pin of pins) {
    if (!pin) continue
    pin.el.style.visibility = pin.visible ? 'visible' : 'hidden'
    pin.el.classList.toggle('below', pin.below)
    pin.el.style.transform = 'translate(' + pin.x + 'px,' + pin.y + 'px) translate(-50%,-100%)'
  }
  if (northUp.value) {
    for (const el of streets.value) {
      const { angle, point } = streetLabels[Number(el.dataset.street)]
      const [x, y] = project(point)
      const [w, h] = Math.abs(angle) > 45 ? [16, 52] : [60, 30]
      const rect = new DOMRect(bounds.left + x - w / 2, bounds.top + y - h / 2, w, h)
      el.style.visibility = free(rect) ? 'visible' : 'hidden'
      el.style.transform =
        'translate(' + x + 'px,' + y + 'px) translate(-50%,-50%) rotate(' + angle + 'deg)'
    }
  }
}
const abort = new AbortController()
let map: Awaited<ReturnType<typeof createCampus>> | undefined,
  interval = 0
function explore(section: 'find' | 'explore') {
  stop()
  layerMenu.value = false
  explorer.value?.open(section)
}
function searchSelect(row: SearchResult) {
  if (row.group === '驿站') return choose(row.id)
  showPlaces(row.group === '校外' ? 'nearby' : 'places')
  if (row.group === '宿舍') {
    dorm.value = row
    panel('right', true)
  } else visitPlace(row.id)
}
function travel(kind: ViewKind) {
  if (!map || fallback.value) return
  stop()
  layerMenu.value = false
  pilot.value = kind
  pure.value = true
  map.explore.set(kind, target.value)
}
function leavePilot() {
  map?.explore.set()
  pilot.value = undefined
  pure.value = false
}
function update() {
  map?.update({
    viewTarget: dorm.value,
    sheetOffset: !pure.value && detailsOpen.value && (focus.value !== 0 || !!dorm.value),
    focus: focus.value,
    night: phase.value === 'night',
    phase: phase.value,
    timeOfDay: minute.value,
    wheelZoom: true,
    weather: weather.value,
    animate: motion.value,
    loads: heat.value ? sites.value : [],
    tour: tour.value,
    rev: revision.value,
    quiet: reducedMotion.value,
    moving: active.value,
    transfer: trip.value?.kind === 'transfer',
    road: route.value,
  })
}
watch(
  [
    pure,
    dorm,
    listOpen,
    detailsOpen,
    timeOpen,
    compact,
    minute,
    ready,
    mode,
    focus,
    phase,
    weather,
    heat,
    tour,
    motion,
    revision,
    reducedMotion,
    route,
    active,
    sites,
  ],
  update,
  { flush: 'post' },
)
watch(
  [place, ready, phase],
  ([value, loaded]) => {
    photoPreview.value = ''
    map?.picture(
      value && loaded
        ? (url) => {
            if (value === place.value) photoPreview.value = url
          }
        : undefined,
    )
  },
  { flush: 'post' },
)
watch([mode, focus], () => {
  if (mode.value === 'trips') panel('right', true)
  if (focus.value < 0) panel('right', true)
})
function stop() {
  tour.value = false
  clearInterval(interval)
}
function reset() {
  dorm.value = undefined
  if (compact.value) listOpen.value = detailsOpen.value = false
  stop()
  northUp.value = false
  focus.value = 0
  map?.reset()
}
async function overhead() {
  dorm.value = undefined
  stop()
  focus.value = 0
  if (browsing) detailsOpen.value = false
  await nextTick()
  northUp.value = true
  map?.overhead()
}
function selectStation(id: number) {
  if (mode.value === 'trips') {
    site.value = id
    preview.value = false
    chosen.value = 0
    reset()
  } else choose(id)
}
function visitSite(id: number) {
  choose(id)
}
function track(kind: 'transfer' | 'delivery') {
  const t =
    trips.value.find((t) => t.kind === kind && ['moving', 'onway'].includes(t.stage)) ||
    trips.value.find((t) => t.kind === kind)
  if (t) trackJob(t)
}
function trackJob(t: Trip) {
  site.value = state.user.site || t.site
  chosen.value = jobs.value.indexOf(t)
  preview.value = false
  showTrips()
}
function choose(id: number) {
  dorm.value = undefined
  stop()
  site.value = id
  focus.value = id
  mode.value = 'sites'
  panel('right', true)
  preview.value = false
  chosen.value = 0
}
function toggleTour() {
  if (tour.value) {
    stop()
    return
  }
  reset()
  tour.value = true
  mode.value = 'sites'
  let index = 0
  function step() {
    const s = sites.value[index++ % (sites.value.length + 1)]
    if (s) {
      preview.value = false
      focus.value = site.value = s.id
      chosen.value = 0
    } else {
      focus.value = 0
      map?.reset()
    }
  }
  step()
  interval = window.setInterval(() => {
    if (!document.hidden) step()
  }, 6500)
}
function zoom(factor: number) {
  stop()
  map?.zoom(factor)
}
function showSites() {
  mode.value = 'sites'
  if (!compact.value) listOpen.value = detailsOpen.value = true
  reset()
}
function showPlaces(kind: 'places' | 'nearby') {
  reset()
  layerMenu.value = false
  if (compact.value) listOpen.value = detailsOpen.value = false
  mode.value = kind
  nextTick(() => {
    placeList.value?.scrollTo(0, 0)
    checkScroll()
  })
}
function visitReference(i: number) {
  visitPlace(references[i].id)
}
function visitPlace(id: number) {
  dorm.value = undefined
  stop()
  if (focus.value === id) reset()
  else focus.value = id
}
function showTrips() {
  layerMenu.value = false
  unmatched.value = false
  reset()
  mode.value = 'trips'
  panel('right', true)
}
function fallbackView() {
  if (pilot.value) leavePilot()
  if (mode.value === 'places') mode.value = 'sites'
  fallback.value = true
  if (compact.value) panel('left', true)
  abort.abort()
  stop()
}
function fullscreenChanged() {
  expanded.value = document.fullscreenElement === root.value
}
function escape(e: KeyboardEvent) {
  if (e.key === 'Escape' && pilot.value) return leavePilot()
  if (document.querySelector('dialog[open]')) return
  if (e.key === 'Escape' && pure.value) {
    togglePure()
    return
  }
  if (e.key === 'Escape' && layerMenu.value) {
    layerMenu.value = false
    return
  }
  if (compact.value && e.key === 'Escape') {
    listOpen.value = detailsOpen.value = false
  }
  if (e.key === 'Escape' && expanded.value && !document.fullscreenElement) expanded.value = false
}
async function fullscreen() {
  if (document.fullscreenElement === root.value) {
    await document.exitFullscreen()
    return
  }
  if (expanded.value) {
    expanded.value = false
    return
  }
  try {
    await root.value!.requestFullscreen()
  } catch {
    expanded.value = true
  }
}
let timeout = 0
function open(page: Page, tab = '', id = site.value) {
  stop()
  if (document.fullscreenElement === root.value) void document.exitFullscreen()
  if (page === 'warehouse' && !fallback.value && !reducedMotion.value) {
    focus.value = id
    map?.zoom(1.48)
    clearTimeout(timeout)
    timeout = window.setTimeout(() => enterScene('warehouse', 'site:' + id), 400)
  } else go(page, 'site:' + id + (tab ? ':' + tab : ''))
}
onMounted(async () => {
  if (root.value) resizePanel.observe(root.value)
  tick()
  clock = window.setInterval(tick, 60000)
  document.addEventListener('fullscreenchange', fullscreenChanged)
  window.addEventListener('keydown', escape)
  try {
    const { createCampus } = await import('./campusScene')
    if (!surface.value || abort.signal.aborted) return
    map = await createCampus(
      surface.value,
      abort.signal,
      (project, p) => {
        ready.value = true
        percent.value = Math.floor(p * 100)
        if (mode.value === 'places') return positionPlaces(project)
        const pins =
          mode.value === 'nearby'
            ? placePins.value.map(({ id }, i) => ({
                id,
                point: pinPoint(id),
                below: !focus.value && i % 2 === 0,
              }))
            : visibleSites.value.map((s) => ({
                id: s.id,
                point: sitePoint(s.anchor || s.id),
                below: mode.value === 'sites' && !focus.value && [4, 6].includes(s.anchor || s.id),
              }))
        if (mode.value === 'trips') {
          if (!pins.length) pins.push({ id: from.value, point: sitePoint(from.value), below: false })
          if (endpoint.value) pins.push({ id: 0, point: endpoint.value, below: true })
        }
        if (surface.value)
          locatePins(
            surface.value,
            pins.flatMap(({ id, point, below }) => {
              const el = markers.get(id)
              return el ? [{ el, point: project(point) as Point, below }] : []
            }),
          )
      },
      stop,
    )
    update()
  } catch {
    if (!abort.signal.aborted) fallbackView()
  }
})
onBeforeUnmount(() => {
  stop()
  resizePanel.disconnect()
  clearTimeout(timeout)
  clearInterval(clock)
  abort.abort()
  document.removeEventListener('fullscreenchange', fullscreenChanged)
  window.removeEventListener('keydown', escape)
})
</script>
<template>
  <div class="campus" ref="root" :class="{ expanded, pure }">
    <CampusExplorer
      ref="explorer"
      v-if="ready && !fallback"
      :sites="sites"
      :revision="revision"
      :target="target"
      :stats="() => map?.stats()"
      @select="searchSelect"
      @travel="travel"
      @calibrated="controls = $event"
    />
    <CampusPilot
      v-if="pilot"
      :mode="pilot"
      :name="target.name"
      :quiet="reducedMotion"
      @close="leavePilot"
      @hold="(code, down) => map?.explore.key(code, down)"
      @reset="travel(pilot)"
      @pause="(v) => map?.explore.pause(v)"
    />
    <section
      class="atlas"
      :class="{ zoomed: !!dorm || focus !== 0 || (mode === 'trips' && distance > 0), browsing, compact }"
      :data-phase="phase"
    >
      <div class="map-tools glass left-tools">
        <button
          :aria-label="listOpen ? '收起站点列表' : '展开站点列表'"
          :title="listOpen ? '收起列表' : '展开列表'"
          :aria-pressed="listOpen"
          @click="panel('left')"
        >
          <component :is="listOpen ? PanelLeftClose : PanelLeftOpen" :size="18" />
        </button>
        <button
          :disabled="!ready || fallback || !sites.length"
          :aria-label="tour ? '停止巡览' : '自动巡览'"
          :aria-pressed="tour"
          @click="toggleTour"
        >
          <component :is="tour ? Pause : Play" :size="15" fill="currentColor" /><span>{{
            tour ? '停止巡览' : '自动巡览'
          }}</span>
        </button>
        <button v-if="state.admin" aria-label="指挥中心" title="指挥中心" @click="navigate('command')">
          <MonitorDot :size="17" />
        </button>
      </div>
      <div class="map-tools glass right-tools">
        <button
          :aria-label="expanded ? '退出全屏' : '全屏展示'"
          :title="expanded ? '退出全屏' : '全屏展示'"
          @click="fullscreen"
        >
          <component :is="expanded ? Minimize : Maximize" :size="17" />
        </button>
        <button aria-label="隐藏所有面板" title="隐藏所有面板" @click="togglePure">
          <EyeOff :size="17" />
        </button>
        <button
          :aria-label="detailsOpen ? '收起详情' : '展开详情'"
          :aria-pressed="detailsOpen"
          title="站点与地标详情"
          @click="panel('right')"
        >
          <component :is="detailsOpen ? PanelRightClose : PanelRightOpen" :size="18" />
        </button>
      </div>
      <button
        v-if="pure && !pilot"
        class="restore glass"
        aria-label="显示所有面板"
        title="显示所有面板"
        @click="togglePure"
      >
        <Eye :size="18" />
      </button>
      <div class="mode glass">
        <button :class="{ on: mode === 'sites' }" @click="showSites"><Store :size="15" /> 驿站分布</button
        ><button v-if="!fallback" :class="{ on: mode === 'places' }" @click="showPlaces('places')">
          <Landmark :size="15" /> 校园地标</button
        ><button :class="{ on: mode === 'nearby' }" @click="showPlaces('nearby')">
          <MapPin :size="15" /> 周边网点</button
        ><button :class="{ on: mode === 'trips' }" @click="showTrips"><Route :size="15" /> 配送路线</button>
      </div>
      <canvas
        v-show="!fallback"
        ref="surface"
        aria-label="湖北工程学院三维校园示意，拖动旋转视角"
        @webglcontextlost.prevent="fallbackView"
      ></canvas>
      <div v-if="!ready && !fallback" class="loading">正在载入校园模型…</div>
      <img
        v-if="fallback || !ready"
        src="/campus-view.webp?hbeu5"
        class="still"
        :class="{ waiting: !fallback }"
        :alt="fallback ? '校园全景静态图' : ''"
      />
      <template v-if="!fallback">
        <button
          v-for="s in visibleSites"
          :key="s.id"
          :ref="(el) => pin(s.id, el)"
          class="marker callout"
          :class="{ chosen: s.id === from }"
          :data-level="load(s).level"
          :aria-label="s.campus + ' · ' + s.name + '，在库 ' + s.used + ' 件，' + load(s).label"
          :title="s.name + ' · ' + load(s).label + ' · 使用率 ' + load(s).percent + '%'"
          v-show="ready && !browsing"
          @click="choose(s.id)"
        >
          <span
            ><u /><strong>{{ s.name }}</strong
            ><strong class="short">{{ s.anchor ? shortNames[s.anchor - 1] : s.name }}</strong
            ><b>{{ s.used }}</b></span
          ><i></i>
        </button>
        <div
          v-if="mode === 'trips' && !sites.some((s) => s.id === from)"
          :ref="(el) => pin(from, el)"
          class="marker chosen callout"
        >
          <span>调出站</span><i></i>
        </div>
        <div
          v-if="mode === 'trips' && endpoint"
          :ref="(el) => pin(0, el)"
          class="marker destination callout"
          :class="{ transfer: trip?.kind === 'transfer' }"
        >
          <span
            >{{ preview ? '同大公寓 4 栋 · 演示' : trip && to(trip)
            }}<b v-if="!preview && trip">{{ trip.count }} 件</b></span
          ><i></i>
        </div>
        <template v-if="browsing && ready">
          <template v-if="northUp && mode === 'places'">
            <span
              class="street-name"
              v-for="(street, i) in streetLabels"
              :key="street.name"
              :data-street="i"
              ref="streets"
              >{{ street.name }}</span
            >
          </template>
          <div
            class="place-dock glass"
            role="group"
            :aria-label="mode === 'places' ? '选择校园地标' : '选择周边网点'"
          >
            <button class="pan" aria-label="上一组地标" :disabled="!moreLeft" @click="scrollPlaces(-1)">
              <ChevronLeft :size="16" />
            </button>
            <div ref="placeList" class="place-list" @scroll.passive="checkScroll">
              <button
                v-for="place in locations"
                :key="place.id"
                :aria-pressed="focus === place.id"
                @click="visitPlace(place.id)"
              >
                {{ place.name }}
              </button>
            </div>
            <button class="pan" aria-label="下一组地标" :disabled="!moreRight" @click="scrollPlaces(1)">
              <ChevronRight :size="16" />
            </button>
          </div>
          <div
            v-for="place in placePins"
            :key="place.id"
            :ref="(el) => pin(place.id, el)"
            class="marker"
            :class="{ place: mode === 'places', callout: mode === 'nearby', chosen: focus === place.id }"
            aria-hidden="true"
            @click="visitPlace(place.id)"
          >
            <span>{{ place.name }}</span><i></i>
          </div>
        </template>
        <div class="camera glass" v-if="ready">
          <button title="搜索地点" aria-label="搜索地点" @click="explore('find')"><Search /></button>
          <button title="校园漫游" aria-label="校园漫游" @click="explore('explore')"><Footprints /></button>
          <button
            aria-label="正北俯视"
            :aria-pressed="northUp"
            :title="northUp ? '返回立体视图' : '正北俯视'"
            @click="northUp ? reset() : overhead()"
          >
            <Compass /></button
          ><button aria-label="放大" title="放大" @click="zoom(1.25)">
            <Plus /></button
          ><button aria-label="缩小" title="缩小" @click="zoom(0.8)">
            <Minus /></button
          ><button aria-label="恢复全景" title="恢复全景" @click="reset"><Focus /></button>
        </div>
      </template>

      <section v-show="listOpen" class="edge-panel glass left-panel">
        <header class="identity">
          <div>
            <small>湖北工程学院</small>
            <h1>校园全景</h1>
          </div>
          <button class="close" aria-label="关闭列表" @click="panel('left', false)">
            <X :size="14" />
          </button>
        </header>
        <div class="indicator">
          <span class="live" :class="{ ok: connected && !error }">{{
            error ? '同步中断' : connected ? '实时同步' : '定时同步'
          }}</span><span>物流示意图</span>
        </div>
        <section v-if="mode === 'nearby'" class="references">
          <h2>
            周边网点 <small>{{ nearby.length }} 处参考位置</small>
          </h2>
          <p>根据公开取件指引估算位置，营业状态请以取件通知为准。周边网点不计入校内库存、配送或调拨。</p>
          <div>
            <button
              v-for="(item, i) of nearby"
              :key="item.name"
              :aria-pressed="focus === references[i].id"
              :disabled="fallback"
              @click="visitReference(i)"
            >
              <MapPin :size="16" /><span
                >{{ item.name
                }}<small>{{ item.area }}{{ item.uncertain ? ' · 营业待核实' : '' }}</small></span
              >
            </button>
          </div>
        </section>

        <section v-else-if="mode === 'places'" class="place-index">
          <h2>校园地标 · {{ locations.length }}</h2>
          <button
            v-for="p in locations"
            :key="p.id"
            :aria-label="'定位到' + p.name"
            :aria-pressed="focus === p.id"
            @click="visitPlace(p.id)"
          >
            <Landmark :size="15" />{{ p.name }}
          </button>
        </section>
        <CampusBoard
          v-else-if="sites.length"
          :sites="sites"
          :selected="site"
          :admin="state.admin"
          :transfers="transfers"
          @choose="visitSite"
          @jobs="track"
        />
      </section>
      <section v-show="detailsOpen" class="edge-panel glass right-panel">
        <button class="close" aria-label="关闭详情" @click="panel('right', false)"><X :size="14" /></button>
        <section v-if="browsing" class="place-info">
          <small>{{ mode === 'nearby' ? '周边网点' : '校园地标' }}</small>
          <h2>{{ place?.name || (mode === 'places' ? '探索校园' : '周边取件服务') }}</h2>
          <template v-if="place">
            <CampusPhoto :name="place.name" :preview="photoPreview" />
            <p v-if="mode === 'places'" class="description">{{ introduction(place.name) }}</p>
            <small v-if="coords" class="gps">估算经纬度 · {{ coords }}</small>
            <button class="roam-link" @click="explore('explore')">
              <Footprints :size="15" /> 从这里漫游
            </button>
            <div class="miniature">
              <Building2 :size="26" />
              <div>
                <b>{{
                  mode === 'nearby'
                    ? nearby[-focus - landmarks.length - 1]?.area
                    : place.name.includes('湖')
                      ? '校园水域'
                      : place.name.includes('操场')
                        ? '运动场地'
                        : place.name.includes('门')
                          ? '校园出入口'
                          : '校园建筑'
                }}</b>
                <small v-if="mode === 'nearby'">校外参考点 · 请核实营业状态</small
                ><small v-else-if="place.height > 2">模型高度约 {{ Math.round(place.height) }} 米</small
                ><small v-else>校园模型示意</small>
              </div>
            </div>
            <template v-if="closest">
              <p>离此处最近的{{ state.admin ? '校内驿站' : '可见驿站' }}</p>
              <button class="near-station" @click="choose(closest.s.id)">
                <span
                  >{{ closest.s.name }} <small>直线约 {{ closest.meters }} 米</small></span
                ><MoveUpRight :size="18" />
              </button>
            </template>
            <button class="anchor" @click="reset">返回全景</button>
          </template>
          <p v-else>在地图上选一个{{ mode === 'places' ? '地标' : '网点' }}，查看近景和附近的驿站。</p>
        </section>
        <section v-else-if="selected" class="bottom">
          <div class="readout">
            <div class="site">
              <div class="site-meta" :data-level="load(selected).level">
                <small>{{ selected.campus }}</small><span
                  >{{ load(selected).label }} · {{ load(selected).percent }}%</span
                >
              </div>
              <select
                v-if="sites.length > 1"
                aria-label="查看站点"
                :value="site"
                @change="selectStation(Number(($event.target as HTMLSelectElement).value))"
              >
                <option v-for="s in sites" :value="s.id" :key="s.id">
                  {{ s.id === site ? s.name : s.campus + ' · ' + s.name }}
                </option>
              </select>
              <h2 v-else>{{ selected.name }}</h2>
              <small v-if="coords" class="gps">估算经纬度 · {{ coords }}</small>
              <div class="meter">
                <i
                  :style="{ width: Math.min(100, load(selected).percent) + '%' }"
                  :data-level="load(selected).level"
                />
              </div>
            </div>
            <div
              v-for="metric in [
                { label: '在库包裹', value: selected.used, hint: ' / ' + selected.capacity },
                { label: '排队人数', value: selected.waiting },
                { label: '占用柜门', value: selected.lockers, hint: ' / 12' },
                { label: '宿舍配送', value: selected.delivery },
                { label: '未结工单', value: selected.issues },
                { label: '在岗员工', value: selected.onDuty, hint: ' / ' + selected.staff },
              ]"
              :key="metric.label"
              class="stat"
            >
              <small>{{ metric.label }}</small><b>{{ metric.value }}</b
              ><em>{{ 'hint' in metric ? metric.hint : '' }}</em>
            </div>
          </div>
          <div v-if="mode === 'trips'" class="journey">
            <div>
              <component :is="trip?.kind === 'transfer' ? ArrowRightLeft : Truck" :size="22" /><b>{{
                preview ? '演示路线' : jobs.length ? jobs.length + ' 组在办任务' : '本站暂无在办配送和调拨'
              }}</b>
            </div>
            <select aria-label="选择路线" v-if="jobs.length" v-model="chosen">
              <option v-for="(t, i) in jobs" :key="i" :value="i">
                {{ name(t.site) }} → {{ to(t) }} · {{ t.count }} 件 · {{ stage[t.stage] || t.stage }}
              </option>
            </select>
            <button v-else class="link" @click="preview = !preview">
              {{ preview ? '结束演示' : '预览配送路线' }}
            </button>
            <select
              v-if="state.admin && otherJobs.length"
              :key="site"
              aria-label="查看其他站点路线"
              value=""
              @change="trackJob(otherJobs[Number(($event.target as HTMLSelectElement).value)])"
            >
              <option disabled value="">其他站点 · {{ otherJobs.length }} 组路线</option>
              <option v-for="(t, i) in otherJobs" :key="i" :value="i">
                {{ name(t.site) }} → {{ to(t) }} · {{ t.count }} 件 · {{ stage[t.stage] || t.stage }}
              </option>
            </select>
            <span v-if="distance"
              >{{ Math.round(distance) }} 米 ·
              {{
                active && !fallback
                  ? '模拟剩余约 ' + Math.max(1, Math.ceil((distance * (1 - percent / 100)) / 160)) + ' 分钟'
                  : '预计行驶 ' + Math.ceil(distance / 160) + ' 分钟'
              }}</span
            >
            <span v-else-if="trip">缺少可匹配的楼栋，暂不估算距离</span>
            <button
              v-if="trip && can('manage_jobs')"
              class="link"
              @click="open('network', trip.kind, state.admin ? trip.dest || trip.site : site)"
            >
              {{ trip.kind === 'transfer' ? '查看调拨单' : '查看配送单' }}
            </button>
          </div>
          <div v-if="state.admin" class="tools-extra">
            <button @click="navigate('mapedit')"><MapPinned :size="16" />地图编辑</button>
            <button @click="navigate('lab')"><Waypoints :size="16" />调度实验室</button>
            <button @click="navigate('assistant')"><Sparkles :size="16" />本站简报</button>
          </div>
          <div class="links">
            <button v-if="allowed('warehouse')" class="enter" @click="open('warehouse')">
              <Boxes :size="17" />进入仓库<ChevronRight :size="16" />
            </button>
            <button v-if="can('manage_stock') && can('manage_jobs')" @click="open('network', 'stock')">
              <ArrowRightLeft :size="17" />选件调拨
            </button>
            <button @click="open('insights')"><ChartSpline :size="17" />运营洞察</button>
            <button @click="open('team')"><UsersRound :size="17" />排班绩效</button>
            <button @click="open('network')">站点服务<ArrowUpRight :size="16" /></button>
          </div>
        </section>
      </section>
      <div class="caption glass" v-if="!browsing">
        <div class="legend" v-if="mode === 'sites' && !focus && !fallback && sites.length > 1">
          <b data-level="normal">正常</b><b data-level="busy">繁忙</b><b data-level="alert">容量预警</b>
        </div>
        <template v-else>{{
          fallback
            ? '静态预览'
            : mode === 'trips'
              ? '路线与车速为模拟'
              : northUp
                ? '上北下南 · 拖动平移'
                : '拖动旋转 · 滚动缩放'
        }}</template>
      </div>
      <div class="lightbar glass" :class="{ folded: !timeOpen }">
        <CampusTime
          v-if="timeOpen"
          ref="dial"
          :minute="minute"
          :phase="phase"
          :auto="previewTime === undefined && light === 'auto'"
          @seek="seek"
          @follow="lighting('auto')"
        />
        <button class="layer-toggle" aria-label="地图图层" :aria-expanded="layerMenu" @click="toggleLayers">
          <Layers :size="17" /><span>图层</span>
        </button>
        <button
          class="fold"
          :aria-label="timeOpen ? '收起时间轴' : '展开时间轴'"
          @click="timeOpen = !timeOpen"
        >
          <ChevronDown :size="17" />
        </button>
      </div>
      <div v-if="layerMenu" class="settings glass">
        <button class="close" aria-label="关闭图层" @click="layerMenu = false"><X :size="14" /></button>
        <div>
          <small>校园光线</small>
          <div>
            <button
              v-for="(label, key) in times"
              :key="key"
              :aria-pressed="previewTime === undefined && light === key"
              @click="lighting(key)"
            >
              {{ label }}
            </button>
          </div>
        </div>
        <div>
          <small>模拟天气</small>
          <div>
            <button
              v-for="(label, key) in weatherNames"
              :key="key"
              :aria-pressed="weather === key"
              @click="weather = key"
            >
              {{ label }}
            </button>
          </div>
        </div>
        <div>
          <small>图层</small>
          <div>
            <button :aria-pressed="heat" @click="heat = !heat">运营热力</button
            ><button :aria-pressed="motion" @click="motion = !motion">校园动态</button>
          </div>
        </div>
        <p v-if="fallback">设备正在使用静态预览，动态图层不可用。</p>
        <p v-else>
          时间轴仅预览光照，业务数据保持实时。热力颜色反映库位使用率和排队压力。放大可见模拟行人和单车。{{
            reducedMotion ? '减少动效已开启，动画暂停。' : ''
          }}
        </p>
      </div>
      <p v-if="error" role="alert">{{ error }} <button class="link" @click="sync">重新加载</button></p>
      <p v-if="unmatched" role="status">该路线已结束或状态已变化，请重新选择。</p>
    </section>
  </div>
</template>
<style scoped src="./campusGlass.css"></style>
