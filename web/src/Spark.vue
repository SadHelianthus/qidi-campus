<script setup lang="ts">
import { computed, useId } from 'vue'
const props = defineProps<{ values: number[]; bars?: boolean }>()
const id = useId()
const heights = computed(() => {
  const high = Math.max(1, ...props.values)
  return props.values.map((value) => Math.max(1.5, (39 * value) / high))
})
const d = computed(() => {
  const low = Math.min(...props.values),
    high = Math.max(...props.values)
  let y = 0
  return props.values
    .map((value, i) => {
      const prev = y
      y = high === low ? 20 : 34 - (29 * (value - low)) / (high - low)
      const step = 96 / (props.values.length - 1)
      const mid = step * (i - 0.5)
      return i === 0 ? 'M0 ' + y : 'C' + mid + ' ' + prev + ' ' + mid + ' ' + y + ' ' + i * step + ' ' + y
    })
    .join(' ')
})
</script>
<template>
  <svg v-if="bars" viewBox="0 0 100 43" fill="currentColor" preserveAspectRatio="none" aria-hidden="true">
    <rect
      v-for="(height, i) in heights"
      :key="i"
      :x="(100 * i) / heights.length"
      :y="41 - height"
      :width="64 / heights.length"
      :height="height"
      rx="3"
      :opacity="i === heights.length - 1 ? 1 : 0.32 + (0.42 * height) / 39"
      :style="{ 'animation-delay': i * 26 + 'ms' }"
    />
  </svg>
  <svg v-else viewBox="-2 0 100 46" fill="none" aria-hidden="true" preserveAspectRatio="none">
    <defs>
      <linearGradient :id="id" x1="0" y1="0" x2="0" y2="1">
        <stop stop-color="currentColor" stop-opacity=".24" />
        <stop offset="1" stop-color="currentColor" stop-opacity="0" />
      </linearGradient>
    </defs>
    <path :d="d + ' V46 H0Z'" :fill="'url(#' + id + ')'" />
    <path
      :d="d"
      pathLength="1"
      stroke="currentColor"
      stroke-linecap="round"
      stroke-width="2.1"
      vector-effect="non-scaling-stroke"
    />
  </svg>
</template>

<style scoped>
rect {
  transform-origin: 50% 100%;
  animation: grow 0.42s both;
}
path[stroke] {
  stroke-dasharray: 1;
  animation: draw 0.7s ease both;
}
@keyframes grow {
  from {
    transform: scaleY(0.04);
  }
}
@keyframes draw {
  from {
    stroke-dashoffset: 1;
  }
}
</style>
