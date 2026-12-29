<script setup lang="ts">
import { ref, onMounted, watch, onBeforeUnmount } from 'vue'
import { dark, reducedMotion } from './theme'
import dayScene from './art/collection.png'
import nightScene from './art/collection-night.png'
import type { parcelStudio } from './parcelStudio'

const stage = ref<HTMLElement>()
const surface = ref<HTMLCanvasElement>()
const ready = ref(false)
const poster = ref(false)
let delay = 0
let studio: ReturnType<typeof parcelStudio> | undefined
let frame = 0,
  last = 0,
  visible = false,
  loading = false,
  unavailable = false
let x = 0,
  y = 0,
  tx = 0,
  ty = 0,
  scroll = 0,
  target = 0
let visibility: IntersectionObserver, sizes: ResizeObserver

function update(time: number) {
  frame = 0
  if (!studio || !visible || document.hidden || reducedMotion.value) return
  const amount = 1 - Math.exp(-Math.min(75, Math.max(10, time - last)) / 83)
  last = time
  x += (tx - x) * amount
  y += (ty - y) * amount
  scroll += (target - scroll) * amount
  const moving = Math.max(Math.abs(tx - x), Math.abs(ty - y), Math.abs(scroll - target)) > 0.002
  if (!moving) {
    x = tx
    y = ty
    scroll = target
  }
  studio.draw(scroll, x, y, dark.value)
  ready.value = true
  if (moving) requestDraw()
}
function requestDraw() {
  if (!frame && studio && visible && !reducedMotion.value && !document.hidden)
    frame = requestAnimationFrame(update)
}
function progress() {
  if (!stage.value || !visible || reducedMotion.value) return
  const hero = stage.value.parentElement!.getBoundingClientRect()
  target = Math.max(0, Math.min(1, -hero.top / (hero.height * 0.81)))
  requestDraw()
}
function pointer(e: PointerEvent) {
  if (e.pointerType !== 'mouse' || !studio || !visible || reducedMotion.value) return
  const r = stage.value!.getBoundingClientRect()
  tx = ((e.clientX - r.left) / r.width) * 2 - 1
  ty = ((e.clientY - r.top) / r.height) * 2 - 1
  requestDraw()
}
function neutral() {
  tx = ty = 0
  requestDraw()
}
function resize() {
  const el = stage.value
  if (!el || !el.clientWidth || !el.clientHeight) return
  studio?.resize(el.clientWidth, el.clientHeight)
  progress()
}
function release() {
  cancelAnimationFrame(frame)
  frame = 0
  ready.value = false
  studio?.dispose()
  studio = undefined
}
function lost() {
  unavailable = true
  poster.value = true
  release()
}
async function activate() {
  if (reducedMotion.value) {
    release()
    return
  }
  if (!visible || loading || unavailable) return
  if (studio) {
    progress()
    return
  }
  loading = true
  try {
    const { parcelStudio } = await import('./parcelStudio')
    if (!surface.value || reducedMotion.value || !visible) return
    studio = parcelStudio(surface.value)
    resize()
  } catch {
    lost()
  } finally {
    loading = false
  }
}
watch(reducedMotion, activate)
watch(dark, requestDraw)
onMounted(() => {
  delay = window.setTimeout(() => (poster.value = true), 580)
  visibility = new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting
    if (visible) void activate()
  })
  visibility.observe(stage.value!)
  sizes = new ResizeObserver(resize)
  sizes.observe(stage.value!)
  window.addEventListener('scroll', progress, { passive: true })
  document.addEventListener('visibilitychange', progress)
})
onBeforeUnmount(() => {
  visible = false
  clearTimeout(delay)
  visibility.disconnect()
  sizes.disconnect()
  window.removeEventListener('scroll', progress)
  document.removeEventListener('visibilitychange', progress)
  release()
})
</script>
<template>
  <div
    class="art"
    aria-hidden="true"
    ref="stage"
    :class="{ ready, poster: poster || reducedMotion }"
    @pointermove="pointer"
    @pointerleave="neutral"
  >
    <img :src="dark ? nightScene : dayScene" alt="" width="2172" height="724" fetchpriority="high" />
    <canvas ref="surface" @webglcontextlost="lost"></canvas>
  </div>
</template>
<style scoped>
.art {
  aspect-ratio: 3;
  position: relative;
  user-select: none;
}
canvas,
img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  transition: opacity 0.32s ease;
}
canvas,
.ready img,
.art:not(.poster) img {
  opacity: 0;
}
.ready canvas {
  opacity: 1;
}
</style>
