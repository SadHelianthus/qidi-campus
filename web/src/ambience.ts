import { computed, ref, watch, onMounted, onUnmounted } from 'vue'
import { reducedMotion } from './theme'

export const times = { auto: '自动', day: '白天', dusk: '黄昏', night: '夜晚' }
export const skies = { clear: '晴天', rain: '雨天', snow: '飘雪', cycle: '轮换' }
export type Phase = 'day' | 'dusk' | 'night'
export type Weather = 'clear' | 'rain' | 'snow'
function setting<T extends string>(name: string, options: Record<T, string>, fallback: T) {
  const key = 'qidi.' + name
  const stored = localStorage.getItem(key)
  const result = ref<T>(stored && Object.hasOwn(options, stored) ? (stored as T) : fallback)
  watch(result, (v) => localStorage.setItem(key, String(v)))
  return result
}
export const timeMode = setting<keyof typeof times>('time', times, 'auto')
export const skyMode = setting<keyof typeof skies>('weather', skies, 'clear')
export function useAmbience() {
  const clock = ref(Date.now())
  const sequence: Weather[] = ['clear', 'rain', 'snow']
  const phase = computed<Phase>(() => {
    if (timeMode.value !== 'auto') return timeMode.value
    const hour = new Date(clock.value + 8 * 3600000).getUTCHours()
    return hour < 6 || hour >= 19 ? 'night' : hour >= 17 ? 'dusk' : 'day'
  })
  const weather = computed<Weather>(() =>
    skyMode.value === 'cycle'
      ? sequence[reducedMotion.value ? 0 : Math.floor(clock.value / 60000) % sequence.length]
      : skyMode.value,
  )
  let timer = 0
  function tick() {
    clearTimeout(timer)
    if (document.hidden) return
    clock.value = Date.now()
    timer = window.setTimeout(tick, 60000 - (clock.value % 60000) + 50)
  }
  onMounted(() => {
    tick()
    document.addEventListener('visibilitychange', tick)
  })
  onUnmounted(() => {
    clearTimeout(timer)
    document.removeEventListener('visibilitychange', tick)
  })
  return { phase, weather }
}
