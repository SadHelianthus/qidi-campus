<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  Sun,
  Sunset,
  Moon,
  Orbit,
  Footprints,
  ArrowUp,
  ArrowDown,
  Plus,
  Minus,
  RotateCcw,
  MapPin,
  Pause,
  Play,
} from '@lucide/vue'
import { landmarks } from '../deliveryRoute'
import type { createCampus } from '../campusScene'
import type { ViewKind } from '../campusExplore'
import type { Frame } from '../dispatchLab'
import { reducedMotion } from './theme'

const props = defineProps<{ frame?: Frame; rain?: boolean }>()
const base = import.meta.env.BASE_URL
const light = [
  { name: '日间', phase: 'day', time: 650, icon: Sun },
  { name: '黄昏', phase: 'dusk', time: 1060, icon: Sunset },
  { name: '夜晚', phase: 'night', time: 1215, icon: Moon },
] as const
const lightIndex = ref(0)
const activeLight = computed(() => light[lightIndex.value])
const locationId = ref(props.frame ? 0 : -1)
const destination = computed(() => landmarks[Math.max(0, -1 - locationId.value)])
const spots = [0, -1, -2, -5, -3]
const mode = ref<ViewKind>()
const paused = ref(false)
const canvas = ref<HTMLCanvasElement>()
const ready = ref(false)
const unavailable = ref(false)
const stop = new AbortController()
let scene: Awaited<ReturnType<typeof createCampus>> | undefined
let lastSpot = 0
function render() {
  const { phase, time } = activeLight.value
  scene?.update({
    focus: locationId.value,
    phase,
    night: phase === 'night',
    timeOfDay: time,
    quiet: reducedMotion.value,
    weather: props.rain ? 'rain' : 'clear',
    animate: !reducedMotion.value,
    wheelZoom: true,
    moving: false,
    transfer: false,
    road: [],
    loads: props.frame?.loads,
    paths: props.frame?.paths,
  })
  if (locationId.value !== lastSpot && locationId.value < 0 && innerHeight > innerWidth * 1.3)
    scene?.zoom(1.6)
  lastSpot = locationId.value
}
function travel(kind?: ViewKind) {
  if (kind && !locationId.value) locationId.value = -1
  paused.value = false
  mode.value = kind
  scene?.explore.set(kind, destination.value)
}
function visit(id: number) {
  travel()
  if (id === 0) scene?.reset()
  locationId.value = id
}
function zoom(factor: number) {
  if (mode.value) scene?.explore.zoom(factor)
  else scene?.zoom(factor)
}
function press(e: PointerEvent, key: string) {
  const button = e.currentTarget as HTMLElement
  button.setPointerCapture(e.pointerId)
  scene?.explore.key(key, true)
}
function fail() {
  if (stop.signal.aborted) return
  stop.abort()
  unavailable.value = true
}
onMounted(async () => {
  try {
    const { createCampus } = await import('../campusScene')
    if (!canvas.value || stop.signal.aborted) return
    scene = await createCampus(
      canvas.value,
      stop.signal,
      () => {},
      () => {},
    )
    if (stop.signal.aborted) return
    render()
    ready.value = true
  } catch {
    fail()
  }
})
watch([locationId, activeLight, reducedMotion, () => props.frame, () => props.rain], render)
onBeforeUnmount(() => stop.abort())
function togglePause() {
  paused.value = !paused.value
  scene?.explore.pause(paused.value)
}
</script>
<template>
  <section class="map-stage" :class="[activeLight.phase, { compact: frame }]" aria-label="校园模型">
    <canvas
      v-show="!unavailable"
      ref="canvas"
      aria-label="湖北工程学院三维校园，可拖动旋转、缩放"
      @webglcontextlost.prevent="fail"
    ></canvas>
    <div
      v-if="unavailable"
      class="poster"
      :style="{ backgroundImage: 'url(' + base + 'campus-view.webp)' }"
    >
      <span class="glass">当前设备无法载入三维场景，显示校园静态预览</span>
    </div>
    <div v-else-if="!ready" class="busy">正在载入校园…</div>
    <template v-else-if="!frame">
      <section class="location glass">
        <small><MapPin :size="13" />湖北工程学院 · 模拟校园</small>
        <h1>{{ locationId ? destination.name : '校园全景' }}</h1>
        <div class="inset">
          <button :aria-pressed="mode === 'orbit'" @click="travel(mode === 'orbit' ? undefined : 'orbit')">
            <Orbit :size="16" />环绕
          </button>
          <button :aria-pressed="mode === 'walk'" @click="travel(mode === 'walk' ? undefined : 'walk')">
            <Footprints :size="16" />漫游
          </button>
        </div>
      </section>
      <div class="inset sky glass" aria-label="校园光照">
        <button
          v-for="(item, i) in light"
          :key="item.phase"
          :title="item.name"
          :aria-label="item.name"
          :aria-pressed="i === lightIndex"
          @click="lightIndex = i"
        >
          <component :is="item.icon" :size="18" />
        </button>
      </div>
      <div class="tools glass">
        <template v-if="mode === 'walk'">
          <button
            v-for="key in ['KeyW', 'KeyS']"
            :key="key"
            :aria-label="key === 'KeyW' ? '按住前进' : '按住后退'"
            @pointerdown="press($event, key)"
            @lostpointercapture="scene?.explore.key(key, false)"
            @keydown.enter="scene?.explore.key(key, true)"
            @keyup.enter="scene?.explore.key(key, false)"
          >
            <component :is="key === 'KeyW' ? ArrowUp : ArrowDown" :size="19" />
          </button>
        </template>
        <template v-else>
          <button
            v-if="mode === 'orbit' && !reducedMotion"
            :aria-label="paused ? '继续环绕' : '暂停环绕'"
            @click="togglePause"
          >
            <component :is="paused ? Play : Pause" :size="16" />
          </button>
          <button aria-label="放大校园" @click="zoom(1.35)"><Plus :size="18" /></button>
          <button aria-label="缩小校园" @click="zoom(1 / 1.35)"><Minus :size="18" /></button>
        </template>
        <button aria-label="恢复全景" @click="visit(0)"><RotateCcw :size="17" /></button>
      </div>
      <div class="dock">
        <span class="hint glass" v-if="mode === 'walk'">拖动环顾，按住箭头或用 WASD 沿路移动</span>
        <div class="glass inset">
          <button v-for="id in spots" :key="id" :aria-pressed="id === locationId" @click="visit(id)">
            {{ id ? landmarks[-1 - id].name : '全景' }}
          </button>
        </div>
      </div>
    </template>
    <template v-else>
      <div class="key glass"><span>货位占用</span><i></i>低<i></i>中<i></i>高</div>
      <button class="recenter glass" aria-label="重置视角" @click="scene?.reset()">
        <RotateCcw :size="17" />
      </button>
    </template>
  </section>
</template>
<style scoped>
.map-stage {
  position: absolute;
  inset: 0;
  isolation: isolate;
  overflow: hidden;
  background: radial-gradient(ellipse at 45% 40%, #fff 10%, #e0eefb 60%, #d1e4f8);
  transition: background-color 0.3s;
}
.dusk {
  background: radial-gradient(ellipse at 38% 30%, #fff1d9, #f7ccb3 54%, #d4d4ef 85%);
}
.night {
  background: radial-gradient(ellipse at 40% 40%, #2b557b, #0b1b33);
}
canvas,
.poster {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  touch-action: none;
  cursor: grab;
}
canvas:active {
  cursor: grabbing;
}
.poster {
  display: grid;
  place-items: center;
  background: center/cover;
}
.poster span,
.hint {
  font-size: 13px;
  padding: 9px 14px;
}
.location,
.sky,
.dock,
.tools,
.key,
.recenter {
  position: absolute;
}
.location {
  left: var(--side);
  top: var(--top);
  padding: 19px 20px;
}
.location h1 {
  font-size: 27px;
  line-height: 1.2;
  margin: 6px 0 15px;
}
.location .inset {
  background: #7187a81b;
}
.location .inset button {
  flex: 1;
}
.sky {
  top: var(--top);
  right: var(--side);
}
.dock {
  bottom: max(26px, env(safe-area-inset-bottom));
  left: 50%;
  transform: translateX(-50%);
  display: grid;
  justify-items: center;
  gap: 12px;
  white-space: nowrap;
}
.tools {
  top: 50%;
  transform: translateY(-50%);
  right: 24px;
  border-radius: 27px;
  padding: 4px;
}
.tools button,
.recenter {
  width: 40px;
  height: 40px;
  touch-action: none;
  user-select: none;
  border-radius: 50%;
}
.key {
  display: flex;
  align-items: center;
  gap: 6px;
  left: 16px;
  bottom: 16px;
  padding: 10px 16px;
  font-size: 12px;
  border-radius: 30px;
}
.key i {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #10bd89;
  margin-left: 4px;
}
.key i:nth-of-type(2) {
  background: #ffaa18;
}
.key i:nth-of-type(3) {
  background: #ff443b;
}
.recenter {
  right: 16px;
  bottom: 16px;
}
@media (max-width: 780px) {
  .location,
  .sky {
    top: var(--top);
  }
  .sky {
    right: 12px;
  }
  .location {
    left: 12px;
    padding: 12px 13px;
  }
  .location h1 {
    font-size: 21px;
    margin-bottom: 8px;
  }
  .location small {
    font-size: 10px;
  }
  .location .inset button {
    font-size: 12px;
    padding: 0 7px;
  }
  .tools {
    right: 12px;
  }
  .dock {
    bottom: calc(84px + env(safe-area-inset-bottom));
  }
  .dock .inset {
    max-width: calc(100vw - 18px);
  }
  .dock .inset button {
    padding: 0 clamp(4px, 1.7vw, 12px);
    font-size: clamp(11px, 3.18vw, 14px);
  }
  .sky button {
    padding-inline: 10px;
  }
  .key {
    left: 12px;
    bottom: 12px;
  }
  .recenter {
    right: 12px;
    bottom: 12px;
  }
}
@media (max-height: 520px) {
  .location {
    display: flex;
    gap: 9px;
    align-items: center;
    padding: 4px 6px;
    left: var(--side);
  }
  .location small,
  .location h1,
  .hint {
    display: none;
  }
  .location,
  .sky {
    top: var(--top);
  }
  .sky,
  .tools {
    right: var(--side);
  }
  .tools {
    top: 58%;
  }
  .tools button {
    width: 33px;
    height: 33px;
  }
}
@media (max-height: 520px) and (min-width: 560px) {
  .dock {
    bottom: var(--bottom);
  }
}
@media (max-width: 345px) {
  .sky button,
  .location .inset button {
    padding-inline: 5px;
  }
  .location {
    padding: 8px;
  }
  .dock .inset button {
    padding-inline: 4px;
  }
}
</style>
