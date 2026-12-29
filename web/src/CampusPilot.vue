<script setup lang="ts">
import { ref, computed } from 'vue'
import {
  ArrowLeft,
  ArrowUp,
  ArrowRight,
  ArrowDown,
  Plus,
  Minus,
  X,
  Pause,
  Play,
  RotateCcw,
} from '@lucide/vue'
import type { ViewKind } from './campusExplore'
const props = defineProps<{ mode: ViewKind; name: string; quiet: boolean }>()
const emit = defineEmits<{
  hold: [code: string, down: boolean]
  close: []
  pause: [value: boolean]
  reset: []
}>()
const paused = ref(false)
function reset() {
  paused.value = false
  emit('reset')
}
function toggle() {
  paused.value = !paused.value
  emit('pause', paused.value)
}
const controls = computed(() => [
  { key: 'KeyA', label: props.mode === 'orbit' ? '向左旋转' : '左移', icon: ArrowLeft },
  {
    key: 'KeyW',
    label: props.mode === 'orbit' ? '靠近' : '前进',
    icon: props.mode === 'orbit' ? Plus : ArrowUp,
  },
  {
    key: 'KeyS',
    label: props.mode === 'orbit' ? '远离' : '后退',
    icon: props.mode === 'orbit' ? Minus : ArrowDown,
  },
  { key: 'KeyD', label: props.mode === 'orbit' ? '向右旋转' : '右移', icon: ArrowRight },
  ...(props.mode === 'fly'
    ? [
        { key: 'KeyE', label: '上升', icon: Plus },
        { key: 'KeyQ', label: '下降', icon: Minus },
      ]
    : []),
])
function press(e: PointerEvent, key: string) {
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  emit('hold', key, true)
}
</script>
<template>
  <div class="pilot">
    <header>
      <b>{{ { walk: '步行漫游', fly: '自由飞行', orbit: '建筑环绕' }[mode] }}</b><span>{{ name }}</span>
      <button
        v-if="mode === 'orbit' && !quiet"
        :aria-label="paused ? '继续环绕' : '暂停环绕'"
        @click="toggle"
      >
        <component :is="paused ? Play : Pause" :size="15" />
      </button>
      <button aria-label="回到起点" @click="reset"><RotateCcw :size="16" /></button>
      <button aria-label="退出漫游" @click="emit('close')"><X :size="19" /></button>
    </header>
    <footer>
      <small>拖动转向 · WASD 移动{{ mode === 'fly' ? ' · Q / E 升降' : '' }} · Esc 返回</small>
      <div class="pad">
        <button
          v-for="c in controls"
          :key="c.key"
          :aria-label="c.label"
          :title="c.label"
          @pointerdown.prevent="press($event, c.key)"
          @lostpointercapture="emit('hold', c.key, false)"
          @contextmenu.prevent
          @keydown.space.prevent="emit('hold', c.key, true)"
          @keyup.space.prevent="emit('hold', c.key, false)"
          @blur="emit('hold', c.key, false)"
        >
          <component :is="c.icon" :size="18" />
        </button>
      </div>
    </footer>
  </div>
</template>
<style scoped>
.pilot {
  position: absolute;
  inset: 0;
  z-index: 8;
  pointer-events: none;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-between;
  padding: calc(env(safe-area-inset-top) + 18px) 12px calc(env(safe-area-inset-bottom) + 18px);
  color: #fff;
  background: linear-gradient(#09152d48, transparent 23% 70%, #07142659);
  text-shadow: 0 1px 4px #0410254d;
}
header,
.pad {
  display: flex;
  align-items: center;
  gap: 7px;
  pointer-events: auto;
  padding: 6px;
  border-radius: 28px;
  border: 1px solid #ffffff42;
  background: #0d1d35bf;
  backdrop-filter: blur(18px);
  box-shadow: 0 5px 30px #00133821;
  max-width: 100%;
}
header {
  padding-left: 15px;
  font-size: 13px;
}
b {
  white-space: nowrap;
}
header span {
  white-space: nowrap;
  max-width: 35vw;
  overflow: hidden;
  text-overflow: ellipsis;
  color: #d6e5fd;
  margin-right: 4px;
}
footer {
  display: grid;
  justify-items: center;
  gap: 12px;
}
small {
  font-size: 12px;
  padding: 6px 12px;
  background: #0d1d3570;
  border-radius: 20px;
}
button {
  width: 34px;
  height: 34px;
  flex: none;
  border-radius: 50%;
  display: grid;
  place-items: center;
  color: #fff;
  background: #ffffff17;
  user-select: none;
  touch-action: none;
  -webkit-touch-callout: none;
}
.pad button {
  width: clamp(36px, 12vw, 46px);
  height: clamp(36px, 12vw, 46px);
}
button:hover {
  background: #ffffff33;
}
button:active {
  background: #007aff;
}
@media (pointer: coarse) {
  small {
    display: none;
  }
}
</style>
