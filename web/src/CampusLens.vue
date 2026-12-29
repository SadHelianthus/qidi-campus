<script setup lang="ts">
import { ref, watch, onMounted, onBeforeUnmount } from 'vue'
import { dark, reducedMotion } from './theme'
import { sitePoint, activePlan } from './deliveryRoute'
import type { createCampus } from './campusScene'
import type { Flow, Load } from './campusWorld'
const props = withDefaults(
  defineProps<{
    loads: Load[]
    paths: Flow[]
    night?: boolean
    focus?: number
    north?: boolean
    rotate?: boolean
    labels?: Record<number, string>
    rev?: number
  }>(),
  { night: undefined },
)
const emit = defineEmits<{ select: [number]; manual: [] }>()
const canvas = ref<HTMLCanvasElement>(),
  fallback = ref(false)
const pins = new Map<number, HTMLElement>()
function pin(id: number, el: unknown) {
  if (el instanceof HTMLElement) pins.set(id, el)
  else pins.delete(id)
}
const abort = new AbortController()
let scene: Awaited<ReturnType<typeof createCampus>> | undefined
function sync() {
  scene?.update({
    focus: props.focus || 0,
    night: props.night ?? dark.value,
    quiet: reducedMotion.value,
    moving: false,
    transfer: false,
    road: [],
    paths: props.paths,
    loads: props.loads,
    tour: props.rotate && !props.north,
    rev: props.rev ?? activePlan.rev,
  })
  if (props.north) scene?.overhead()
}
watch(
  [
    () => props.loads,
    () => props.paths,
    () => props.focus,
    () => props.night,
    () => props.rotate,
    () => props.rev,
    dark,
    reducedMotion,
  ],
  sync,
  { flush: 'post' },
)
watch(
  () => props.north,
  (v) => (v ? scene?.overhead() : scene?.reset()),
)
function lost() {
  fallback.value = true
  abort.abort()
}
onMounted(async () => {
  try {
    const { createCampus } = await import('./campusScene')
    if (!canvas.value || abort.signal.aborted) return
    scene = await createCampus(
      canvas.value,
      abort.signal,
      (project) => {
        for (const [id, el] of pins) {
          const [x, y] = project(sitePoint(id), 5)
          const below = id === 4 || id === 6
          el.style.transform =
            'translate(' + x + 'px,' + y + 'px) translate(-50%,' + (below ? '4px' : 'calc(-100% - 4px)') + ')'
        }
      },
      () => emit('manual'),
    )
    sync()
  } catch {
    if (!abort.signal.aborted) lost()
  }
})
onBeforeUnmount(() => abort.abort())
defineExpose({ reset: () => scene?.reset(), zoom: (n: number) => scene?.zoom(n) })
</script>
<template>
  <div class="lens" :class="{ night: night ?? dark }">
    <canvas
      v-show="!fallback"
      ref="canvas"
      @webglcontextlost.prevent="lost"
      aria-label="可旋转的三维校园物流分布图"
    />
    <template v-if="!fallback">
      <button
        v-for="s in loads"
        :key="s.id"
        :ref="(e) => pin(s.id, e)"
        :title="(labels?.[s.id] || '站点 ' + s.id) + ' · ' + s.used + ' / ' + s.capacity"
        :aria-label="'查看' + (labels?.[s.id] || '站点 ' + s.id)"
        :class="{
          hot: s.used >= 0.85 * s.capacity,
          warm: s.used >= 0.65 * s.capacity,
          active: focus === s.id,
        }"
        :disabled="!labels"
        @click="emit('select', s.id)"
      >
        {{ s.id }}
      </button>
    </template>
    <template v-else
      ><img src="/campus-view.webp?hbeu5" alt="校园静态预览" /><span
        >静态预览 · 当前设备无法展示实时图层</span
      ></template
    >
  </div>
</template>
<style scoped>
.lens {
  height: 100%;
  width: 100%;
  position: relative;
  overflow: hidden;
  isolation: isolate;
  background: radial-gradient(ellipse at 50% 34%, #fcfeff, #dbeaf5);
}
.night {
  background: radial-gradient(ellipse at 50% 50%, #254262, #0d2036 69%, #0d1b2e);
}
canvas,
img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  touch-action: none;
}
canvas {
  cursor: grab;
}
canvas:active {
  cursor: grabbing;
}
button {
  position: absolute;
  top: 0;
  left: 0;
  display: grid;
  place-items: center;
  min-width: 24px;
  height: 24px;
  border: 1.5px solid #ffffffbf;
  background: #067567;
  color: white;
  box-shadow: 0 4px 12px #03223c3b;
  border-radius: 100px;
  font-size: 12px;
  font-weight: 650;
  transition: none;
}
button:disabled {
  opacity: 1;
  pointer-events: none;
}
button.warm {
  background: #b46006;
}
button.hot {
  background: #d94242;
}
button.active,
button:hover {
  box-shadow: 0 0 0 4px #fff7;
  background: #087df6;
}
span {
  position: absolute;
  bottom: 10px;
  left: 12px;
  color: var(--muted);
  font-size: 12px;
}
@media (max-width: 600px) {
  button {
    min-width: 18px;
    height: 18px;
    font-size: 10px;
  }
}
</style>
