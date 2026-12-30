<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Sun, Sunset, MoonStar, Footprints, ChevronDown } from '@lucide/vue'
import { sites } from '../demo/fixtures'
import { reducedMotion } from '../demo/theme'
import { dormPoint, sitePoint, roadBetween } from '../deliveryRoute'
import { walkingMinutes, walkingRoute } from '../pickupRoute'
import type { createCampus } from '../campusScene'

const lights = [
  { id: 'day', name: '白昼', time: 630, icon: Sun },
  { id: 'dusk', name: '黄昏', time: 1050, icon: Sunset },
  { id: 'night', name: '夜晚', time: 1210, icon: MoonStar },
] as const
const light = ref(matchMedia('(prefers-color-scheme: dark)').matches ? 2 : 0)
const station = ref(1)
const origin = '同大公寓3栋'
const start = dormPoint(origin)
const route = computed(() =>
  walkingRoute(start, [{ id: station.value, point: sitePoint(station.value) }], false, false, roadBetween),
)
const road = computed(() => route.value.legs[0]?.points ?? [])
const canvas = ref<HTMLCanvasElement>()
const from = ref<HTMLElement>()
const to = ref<HTMLElement>()
const ready = ref(false)
const failed = ref(false)
const abort = new AbortController()
let scene: Awaited<ReturnType<typeof createCampus>> | undefined
let observer: IntersectionObserver
function render() {
  const time = lights[light.value]
  scene?.update({
    focus: 0,
    phase: time.id,
    timeOfDay: time.time,
    night: time.id === 'night',
    quiet: reducedMotion.value,
    animate: !reducedMotion.value,
    moving: false,
    transfer: false,
    road: road.value,
  })
}
watch([light, station, reducedMotion], render)

function unavailable() {
  ready.value = false
  failed.value = true
  abort.abort()
  scene = undefined
}
async function load() {
  const { signal } = abort
  try {
    const { createCampus } = await import('../campusScene')
    if (signal.aborted || !canvas.value) return
    canvas.value.addEventListener('webglcontextlost', unavailable, { signal })
    scene = await createCampus(
      canvas.value,
      signal,
      (project) => {
        ready.value = true
        if (!road.value.length || !from.value || !to.value) return
        const [x, y] = project(road.value[0])
        const [u, v] = project(road.value.at(-1)!)
        from.value.style.transform = 'translate(' + x + 'px,' + y + 'px)'
        to.value.style.transform = 'translate(' + u + 'px,' + v + 'px)'
      },
      () => {},
    )
    render()
  } catch {
    if (!signal.aborted) unavailable()
  }
}
onMounted(() => {
  observer = new IntersectionObserver(
    ([entry]) => {
      if (!entry.isIntersecting) return
      observer.disconnect()
      void load()
    },
    { rootMargin: '400px' },
  )
  observer.observe(canvas.value!)
})
onBeforeUnmount(() => {
  observer.disconnect()
  abort.abort()
})
</script>
<template>
  <div class="map" :data-time="lights[light].id">
    <img
      v-if="!ready"
      class="poster"
      loading="lazy"
      :src="'./campus-view.webp'"
      alt="湖北工程学院三维校园预览"
    />
    <canvas aria-label="取件路线三维预览，可拖动浏览" ref="canvas" :class="{ shown: ready }"></canvas>
    <div v-show="ready && !route.blocked" aria-hidden="true">
      <span class="pin start" ref="from">起</span>
      <span class="pin end" ref="to">终</span>
    </div>
    <div class="route-control">
      <div class="path">
        <span>{{ origin }}</span> →
        <label>
          <select v-model="station" aria-label="选择取件驿站">
            <option v-for="item in sites" :key="item.id" :value="item.id">{{ item.name }}</option>
          </select>
          <ChevronDown :size="14" />
        </label>
      </div>
      <div class="distance" aria-live="polite">
        <Footprints :size="16" />
        <span v-if="route.blocked">当前道路不通</span>
        <span v-else
          >约 {{ Math.round(route.meters) }} 米 · 步行 {{ walkingMinutes(route.meters) }} 分钟</span
        >
      </div>
    </div>
    <div v-if="ready" class="light" role="group" aria-label="校园光照">
      <button v-for="(item, i) in lights" :key="item.id" :aria-pressed="light === i" @click="light = i">
        <component :is="item.icon" :size="16" />{{ item.name }}
      </button>
    </div>
    <span v-else class="status" role="status">{{
      failed ? '当前仅显示校园静态图，可切换驿站比较步行用时' : '正在载入校园…'
    }}</span>
  </div>
</template>

<style scoped>
.map {
  background: #dff0fb;
  position: relative;
  isolation: isolate;
  margin-top: 32px;
  border-radius: var(--radius);
  overflow: hidden;
  height: clamp(420px, 41vw, 540px);
}
.poster,
canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: 72% center;
}
canvas {
  opacity: 0;
  transition: opacity 0.4s;
  touch-action: pan-y;
  cursor: grab;
}
canvas.shown {
  opacity: 1;
}
canvas:active {
  cursor: grabbing;
}
.pin {
  position: absolute;
  top: 0;
  left: 0;
  pointer-events: none;
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  margin: -38px 0 0 -16px;
  color: white;
  background: #006cea;
  border: 2px solid white;
  border-radius: 50%;
  box-shadow: 0 2px 8px #0f2a5855;
  font-size: 14px;
  font-weight: 700;
}
.pin::after {
  content: '';
  position: absolute;
  bottom: -7px;
  border: 4px solid transparent;
  border-top: 6px solid white;
  border-bottom: 0;
}
.start {
  background: #00815e;
}
.route-control,
.light,
.status {
  position: absolute;
  background: #fffffff0;
  backdrop-filter: blur(18px);
  box-shadow: 0 3px 20px #192d5422;
}
.route-control {
  top: 22px;
  left: 22px;
  border-radius: 19px;
  padding: 14px 18px;
}
.path,
label,
.distance,
.light,
button {
  display: flex;
  align-items: center;
  gap: 7px;
}
.path {
  font-weight: 600;
  font-size: 15px;
}
label {
  position: relative;
  color: #005fc8;
}
select {
  color: inherit;
  background: transparent;
  appearance: none;
  padding: 5px 15px 5px 0;
  font: inherit;
  border: 0;
  cursor: pointer;
}
label svg {
  position: absolute;
  right: 0;
  pointer-events: none;
}
.distance {
  margin-top: 4px;
  color: #425263;
  font-size: 14px;
}
.light,
.status {
  bottom: 22px;
  left: 50%;
  transform: translateX(-50%);
  border-radius: 40px;
  gap: 3px;
  padding: 5px;
}
button,
.status {
  font-size: 14px;
  padding: 10px 16px;
  font-weight: 600;
  white-space: nowrap;
}
button {
  border-radius: 30px;
}
button[aria-pressed='true'] {
  background: var(--blue);
  color: white;
}
.status {
  width: max-content;
  max-width: 90%;
  text-align: center;
  white-space: normal;
}
@media (max-width: 700px) {
  .route-control {
    top: 12px;
    left: 12px;
    padding: 10px 13px;
  }
  .path,
  .distance {
    font-size: 13px;
    gap: 4px;
  }
  .light {
    bottom: 12px;
  }
  button {
    padding: 10px 11px;
    font-size: 13px;
    gap: 4px;
  }
}
</style>
