<script setup lang="ts">
import { onBeforeUnmount, ref, computed, watch } from 'vue'
import { Sun, MoonStar, Play, Pause, Sunrise, Sunset, LocateFixed } from '@lucide/vue'
import { clock } from './station'

const props = defineProps<{ minute: number; auto: boolean; phase: string }>()
const emit = defineEmits<{ seek: [number]; follow: [] }>()
const playing = ref(false)
let timer = 0
function pause() {
  playing.value = false
  clearInterval(timer)
}
function play() {
  if (playing.value) {
    pause()
    return
  }
  playing.value = true
  timer = window.setInterval(() => {
    if (!document.hidden) emit('seek', (Math.floor(props.minute / 15) * 15 + 15) % 1440)
  }, 300)
}
function follow() {
  pause()
  emit('follow')
}
function seek(e: Event) {
  pause()
  emit('seek', Number((e.target as HTMLInputElement).value))
}
watch(
  () => props.auto,
  (value) => {
    if (value) pause()
  },
)
onBeforeUnmount(pause)
defineExpose({ pause })
const icon = computed(() =>
  props.phase === 'dawn'
    ? Sunrise
    : props.phase === 'night'
      ? MoonStar
      : props.phase === 'dusk'
        ? Sunset
        : Sun,
)
</script>
<template>
  <div class="cycle">
    <button
      class="play"
      :aria-pressed="playing"
      :aria-label="playing ? '暂停光照演示' : '播放一天光照'"
      :title="playing ? '暂停光照演示' : '播放一天光照'"
      @click="play"
    >
      <component :is="playing ? Pause : Play" :size="14" fill="currentColor" />
    </button>
    <div class="now">
      <b>{{ clock(minute) }}</b
      ><span><component :is="icon" :size="12" />{{ auto ? '北京时间' : '光照预览' }}</span>
    </div>
    <div class="track">
      <div class="ramp"></div>
      <input
        type="range"
        min="0"
        max="1439"
        step="1"
        :value="minute"
        aria-label="校园光照时间"
        :aria-valuetext="clock(minute)"
        @input="seek"
      />
      <div class="ticks"><span>00</span><span>06</span><span>12</span><span>18</span><span>24</span></div>
    </div>
    <button
      class="now-btn"
      title="跟随北京时间"
      aria-label="跟随北京时间"
      :aria-pressed="auto"
      @click="follow"
    >
      <LocateFixed :size="18" />
    </button>
  </div>
</template>
<style scoped>
.cycle {
  display: flex;
  gap: 14px;
  align-items: center;
  min-width: 0;
  flex: 1;
}
button {
  width: 34px;
  height: 34px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  flex-shrink: 0;
}
.play {
  color: var(--paper);
  background: var(--ink);
}
.now-btn {
  color: var(--muted);
}
.now-btn[aria-pressed='true'],
.now-btn:hover {
  color: var(--accent);
  background: color-mix(in srgb, var(--accent) 11%, transparent);
}
.now {
  display: grid;
  gap: 3px;
  line-height: 1.15;
}
.now b {
  font-size: 18px;
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.03em;
}
.now span {
  display: flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  font-size: 10px;
  color: var(--muted);
}
.track {
  position: relative;
  flex: 1;
  height: 34px;
  min-width: 44px;
}
.ramp {
  position: absolute;
  inset: 6px 2px auto;
  height: 6px;
  background: linear-gradient(
    90deg,
    #314072,
    #6d72bf 17%,
    #fba67e 24%,
    #ffdc9d 29%,
    #65b1fd 43%,
    #53beff 55%,
    #ffca87 71%,
    #eb837d 77%,
    #7666af 84%,
    #314272
  );
  border-radius: 9px;
}
.ticks {
  position: absolute;
  bottom: -1px;
  inset-inline: 0;
  display: flex;
  justify-content: space-between;
  font-size: 10px;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  line-height: 1.2;
  pointer-events: none;
}
input[type='range'] {
  margin: 0;
  padding: 0;
  position: absolute;
  inset: -5px 0 auto;
  appearance: none;
  width: 100%;
  height: 28px;
  cursor: pointer;
  background: transparent;
  border: none;
  box-shadow: none;
  touch-action: pan-y;
}
input::-webkit-slider-thumb {
  appearance: none;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  border: 3px solid #fff;
  background: #087afa;
  box-shadow: 0 1px 7px #13254666;
}
input::-moz-range-thumb {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  border: 3px solid white;
  background: #087afa;
  box-shadow: 0 1px 7px #13254666;
}
@container (max-width:600px) {
  .cycle {
    gap: 8px;
  }
  .now b {
    font-size: 16px;
  }
  .now span {
    font-size: 9px;
    gap: 3px;
  }
  .ticks {
    font-size: 9px;
  }
  button {
    width: 31px;
    height: 31px;
  }
}
</style>
