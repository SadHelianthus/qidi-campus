<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { MapPinned, ChevronRight, Navigation, PackageOpen } from '@lucide/vue'
import type { Network } from './network'
import { avenues, itinerary, lake, ponds, type Point } from './deliveryRoute'

const props = defineProps<{ site: number; info: Network }>()
const emit = defineEmits<{ change: [number]; locate: [string] }>()
const windowKey = ref(''),
  compare = ref(false),
  expanded = ref('')
const trips = computed(() =>
  [...new Set(props.info.route?.map((j) => j.window))].sort((a, b) =>
    a === '尽快送达' ? -1 : b === '尽快送达' ? 1 : a.localeCompare(b),
  ),
)
const current = computed(() => (trips.value.includes(windowKey.value) ? windowKey.value : trips.value[0]))
const items = computed(() => props.info.route?.filter((j) => j.window === current.value) || [])
const path = computed(() => itinerary(props.site, items.value))
watch([current, () => props.info.driver], () => {
  compare.value = false
  expanded.value = ''
})
const view = computed(() => {
  const points = path.value.points
  const xs = points.map((p) => p[0]),
    zs = points.map((p) => p[1])
  const x = Math.min(...xs),
    z = Math.min(...zs)
  const w = Math.max(...xs) - x,
    h = Math.max(...zs) - z
  const width = Math.max(180, w * 1.38, h * 2.4)
  return {
    box: [x + w / 2 - width / 2, z + h / 2 - width / 3.6, width, width / 1.8].join(' '),
    unit: width / 420,
  }
})
const points = (road: Point[]) => road.map((p) => p.join(',')).join(' ')
</script>
<template>
  <section class="route-card" v-if="items.length" aria-label="配送路线">
    <header>
      <h3><MapPinned :size="18" />配送路线</h3>
      <select
        v-if="info.drivers?.length"
        aria-label="选择配送员"
        :value="info.driver"
        @change="emit('change', Number(($event.target as HTMLSelectElement).value))"
      >
        <option v-for="d in info.drivers" :key="d.id" :value="d.id">{{ d.name }} · {{ d.count }} 件</option>
      </select>
      <select
        v-if="trips.length > 1"
        aria-label="路线时段"
        :value="current"
        @change="windowKey = ($event.target as HTMLSelectElement).value"
      >
        <option v-for="w in trips" :key="w" :value="w">{{ w }}</option>
      </select>
      <span v-else>{{ current }}</span>
    </header>
    <div class="panel">
      <div class="map-area" v-if="path.meters">
        <svg
          class="route-map"
          :viewBox="view.box"
          role="img"
          :aria-label="
            (compare ? '申请' : '建议') + '顺序路线，约 ' + (compare ? path.before : path.meters) + ' 米'
          "
        >
          <polygon v-for="(p, i) in ponds" :key="i" :points="points(p)" fill="#65bedd" opacity=".38" />
          <polygon :points="points(lake)" fill="#65bedd" opacity=".38" />
          <g class="roads"><polyline v-for="(r, i) in avenues" :key="i" :points="points(r)" /></g>
          <polyline
            class="line"
            :class="{ original: compare }"
            :key="Number(compare)"
            :points="points(compare ? path.initial : path.points)"
            pathLength="1"
          />
          <g v-for="(stop, i) in path.stops" :key="stop.label">
            <g v-if="stop.point" :transform="'translate(' + stop.point + ') scale(' + view.unit + ')'">
              <circle r="11" :class="{ active: expanded === stop.label }" />
              <text v-if="!compare" y="4">{{ i + 1 }}</text>
              <title>{{ stop.label }}</title>
            </g>
          </g>
          <g :transform="'translate(' + path.points[0] + ') scale(' + view.unit + ')'">
            <circle class="origin" r="13" />
            <text y="4">站</text>
          </g>
        </svg>
        <div class="comparison" role="group" aria-label="切换路线">
          <button :aria-pressed="!compare" @click="compare = false">建议 {{ path.meters }} m</button>
          <button :aria-pressed="compare" @click="compare = true">申请顺序 {{ path.before }} m</button>
        </div>
      </div>
      <div class="stops">
        <div class="highlight">
          <Navigation :size="17" />{{ items.length }} 件 · {{ path.stops.length }} 处
          <strong v-if="path.before > path.meters">少走约 {{ path.before - path.meters }} 米</strong>
        </div>
        <div v-for="(stop, i) in path.stops" :key="stop.label">
          <button
            class="stop"
            :aria-expanded="expanded === stop.label"
            @click="expanded = expanded === stop.label ? '' : stop.label"
          >
            <span>{{ stop.point ? i + 1 : '—' }}</span><b>{{ stop.label }}</b
            >{{ stop.jobs.length }} 件<ChevronRight :size="15" />
          </button>
          <div v-if="expanded === stop.label" class="stop-list">
            <button v-for="j in stop.jobs" :key="j.id" @click="emit('locate', j.tracking)">
              <PackageOpen :size="15" /><span
                >{{ j.address }}<small>{{ j.tracking }} · {{ j.shelf }}</small></span
              >
            </button>
          </div>
        </div>
        <p v-if="path.meters" class="hint">按湖北工程学院示意路网估算单程，不含返程。</p>
        <p v-if="path.unknown" class="hint">{{ path.unknown }} 处地址未匹配楼栋，单独列出，不计入里程。</p>
      </div>
    </div>
  </section>
</template>
<style scoped>
.route-card {
  padding: 18px;
  margin-bottom: 20px;
  border-radius: 22px;
  background: var(--tint);
  font-size: 13px;
}
header,
h3,
.highlight,
.stop,
.stop-list button,
.comparison {
  display: flex;
  gap: 8px;
  align-items: center;
}
header {
  flex-wrap: wrap;
  margin: 0 0 14px;
  color: var(--subtle);
}
h3 {
  margin-right: auto;
  color: var(--ink);
}
select {
  max-width: 100%;
  border-radius: 20px;
  height: 33px;
  font-size: 13px;
}
.panel {
  display: flex;
  gap: 20px;
  align-items: center;
  flex-wrap: wrap;
}
.map-area {
  position: relative;
  border-radius: 16px;
  flex: 1.55 1 320px;
  overflow: hidden;
  background:
    radial-gradient(circle at 74% 23%, light-dark(#c5e8d6, #20453d), transparent 44%),
    linear-gradient(131deg, light-dark(#d5e7fc, #183456), light-dark(#edf4ff, #213245));
}
.route-map {
  display: block;
  width: 100%;
  height: clamp(155px, 18vw, 235px);
}
polyline {
  fill: none;
  stroke-linecap: round;
  stroke-linejoin: round;
  vector-effect: non-scaling-stroke;
}
.roads {
  stroke: light-dark(#ffffffcc, #8195ae33);
  stroke-width: 6px;
}
.line {
  stroke: #0075ea;
  stroke-width: 4px;
  stroke-dasharray: 1;
  animation: trace 0.78s ease-out;
}
.line.original {
  stroke: light-dark(#6957d6, #ac99ff);
}
@keyframes trace {
  from {
    stroke-dashoffset: 1;
  }
}
circle {
  fill: #006edc;
  stroke: #fff;
  stroke-width: 2;
}
circle.origin {
  fill: #202636;
}
circle.active {
  fill: #178650;
}
text {
  text-anchor: middle;
  fill: #fff;
  font-size: 12px;
  font-weight: 650;
}
.comparison {
  justify-content: center;
  padding: 0 6px 10px;
  gap: 3px;
}
.comparison button {
  padding: 7px 10px;
  color: var(--subtle);
  font-size: 12px;
  border-radius: 20px;
}
.comparison button[aria-pressed='true'] {
  background: var(--paper);
  color: var(--accent);
  box-shadow: 0 2px 9px #16365b12;
}
.stops {
  flex: 1 1 245px;
  min-width: 0;
  max-height: 305px;
  overflow-y: auto;
}
.highlight {
  padding-bottom: 9px;
  color: var(--subtle);
  font-size: 14px;
  flex-wrap: wrap;
}
.highlight strong {
  margin-left: auto;
  color: var(--green);
  font-size: 13px;
}
.stop {
  width: 100%;
  padding: 10px 0;
  border-top: 1px solid var(--line);
  color: var(--muted);
  text-align: left;
}
.stop b {
  flex: 1;
  color: var(--ink);
  overflow-wrap: anywhere;
  font-weight: 550;
}
.stop span {
  width: 23px;
  border-radius: 50%;
  background: var(--soft);
  color: var(--accent);
  text-align: center;
  line-height: 23px;
  font-size: 12px;
}
.stop[aria-expanded='true'] svg {
  transform: rotate(90deg);
}
.stop-list button {
  width: 100%;
  text-align: left;
  margin-bottom: 5px;
  color: var(--subtle);
  padding: 8px;
  background: var(--paper);
  border-radius: 12px;
  overflow-wrap: anywhere;
}
.stop-list small {
  display: block;
  color: var(--muted);
}
.hint {
  font-size: 12px;
  color: var(--muted);
  margin-top: 6px;
}
@media (max-width: 560px) {
  .route-card {
    padding: 12px;
    margin-inline: -7px;
  }
  .panel {
    gap: 10px;
  }
  .route-map {
    height: auto;
  }
  .comparison button {
    padding: 6px 7px;
    font-size: 11px;
  }
}
</style>
