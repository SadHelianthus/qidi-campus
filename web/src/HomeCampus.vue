<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from 'vue'
import { ArrowUpRight, MapPin, Pause, Play } from '@lucide/vue'
import { enterScene } from './store'
import { loadCampusMap } from './deliveryRoute'
import { reducedMotion } from './theme'
import type { Phase } from './campusWorld'
import type { createCampus } from './campusScene'

const props = defineProps<{ phase: Phase; minute: number }>()
const surface = ref<HTMLCanvasElement>()
const active = ref(false)
const paused = ref(false)
const controller = new AbortController()
let scene: Awaited<ReturnType<typeof createCampus>> | undefined
function sync() {
  const animate = !reducedMotion.value && !paused.value
  scene?.update({
    // The second landmark is 春晖湖. Keep the campus preview in the same local
    // coordinate system as the map, including the administrator's latest edits.
    focus: -2,
    phase: props.phase,
    timeOfDay: props.minute,
    night: props.phase === 'night',
    quiet: !animate,
    animate,
    tour: animate,
    moving: false,
    transfer: false,
    road: [],
  })
}
function release() {
  active.value = false
  controller.abort()
  scene = undefined
}
watch([() => props.phase, () => props.minute, reducedMotion, paused], sync)
onMounted(async () => {
  try {
    const [{ createCampus }] = await Promise.all([import('./campusScene'), loadCampusMap()])
    if (!surface.value || controller.signal.aborted) return
    scene = await createCampus(
      surface.value,
      controller.signal,
      () => {
        active.value = true
      },
      () => {},
    )
    sync()
    scene.zoom(1.2)
  } catch {
    release()
  }
})
onBeforeUnmount(release)
</script>
<template>
  <button class="panorama" aria-label="探索三维校园" @click="enterScene('campus')" :class="{ active }">
    <canvas ref="surface" aria-hidden="true" @webglcontextlost.prevent="release"></canvas>
    <span><MapPin :size="15" />校园全景<ArrowUpRight :size="14" /></span>
  </button>
  <button
    v-if="active && !reducedMotion"
    class="play"
    :aria-label="paused ? '继续校园动画' : '暂停校园动画'"
    :title="paused ? '继续校园动画' : '暂停校园动画'"
    @click="paused = !paused"
  >
    <component :is="paused ? Play : Pause" :size="15" fill="currentColor" />
  </button>
</template>
<style scoped>
.panorama {
  position: absolute;
  inset: 0 0 0 29%;
  isolation: isolate;
  cursor: pointer;
  outline-offset: -5px;
}
.panorama::before,
canvas {
  content: '';
  display: block;
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
  mask-image: linear-gradient(90deg, transparent, #0003 14%, black 46%);
  transition:
    opacity 0.54s ease,
    transform 0.68s cubic-bezier(0.22, 0.78, 0.3, 1);
  transform: translate3d(var(--drift-x, 0px), var(--drift-y, 0px), 0) scale(1.044);
}
.panorama::before {
  background: url('/campus-view.webp?hbeu5') no-repeat 50% 52% / cover;
  opacity: 0.85;
}
canvas,
.active::before {
  opacity: 0;
}
.active canvas {
  opacity: 1;
}
.panorama span,
.play {
  position: absolute;
  display: flex;
  align-items: center;
  gap: 7px;
  right: max(calc((100cqw - 1220px) / 2), var(--gutter));
  bottom: 36px;
  padding: 11px 18px;
  border-radius: 999px;
  background: light-dark(#ffffffe8, #152135dc);
  box-shadow:
    inset 0 1px 1px #ffffff80,
    0 6px 25px #05234e26;
  backdrop-filter: blur(18px) saturate(170%);
  font-size: 14px;
  font-weight: 580;
  color: var(--ink);
  transition:
    transform 0.4s var(--ease-out),
    background 0.3s;
}
.play {
  width: 43px;
  height: 43px;
  right: calc(max(calc((100cqw - 1220px) / 2), var(--gutter)) + 146px);
  padding: 0;
  justify-content: center;
}
.play:hover {
  color: var(--accent);
  background: var(--paper);
}
.panorama span svg:first-child {
  color: var(--brand);
}
.panorama:hover span {
  transform: translateY(-3px);
  background: var(--paper);
}
@container (max-width: 810px) {
  .panorama {
    inset: auto 0 0;
    height: 51%;
  }
  .panorama::before,
  canvas {
    mask-image: linear-gradient(transparent, black 32%);
  }
  .play {
    bottom: 17px;
    width: 36px;
    height: 36px;
    right: 147px;
  }
  .panorama span {
    bottom: 17px;
    right: 18px;
    font-size: 12px;
    padding: 9px 13px;
  }
}
</style>
