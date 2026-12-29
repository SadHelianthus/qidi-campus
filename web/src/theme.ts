import { computed, ref, watchEffect } from 'vue'
import { plain, resetStudio } from './studio'
import { state } from './store'
export type Theme = 'auto' | 'light' | 'dark'
const media = matchMedia('(prefers-color-scheme: dark)')
const system = ref(media.matches)
media.addEventListener('change', (e) => (system.value = e.matches))
const motionMedia = matchMedia('(prefers-reduced-motion: reduce)')
const systemReduced = ref(motionMedia.matches)
motionMedia.addEventListener('change', (e) => (systemReduced.value = e.matches))
export const quiet = ref(localStorage.getItem('qidi.motion') === 'reduce')
export const reducedMotion = computed(() => systemReduced.value || quiet.value || plain.value)
watchEffect(() => {
  document.documentElement.dataset.motion = reducedMotion.value ? 'reduce' : 'full'
  localStorage.setItem('qidi.motion', quiet.value ? 'reduce' : 'system')
})
const saved = localStorage.getItem('qidi.theme')
export const mode = ref<Theme>(saved === 'light' || saved === 'dark' ? saved : 'auto')
export const sidebar = ref(localStorage.getItem('qidi.navigation') === 'side')
export const inkSidebar = ref(localStorage.getItem('qidi.sidebar') === 'ink')
export const compact = ref(localStorage.getItem('qidi.density') === 'compact')
export const dark = computed(() => (mode.value === 'auto' ? system.value : mode.value === 'dark'))
watchEffect(() => {
  const root = document.documentElement
  root.dataset.theme = dark.value ? 'dark' : 'light'
  root.dataset.sidebar = inkSidebar.value ? 'ink' : 'paper'
  localStorage.setItem('qidi.navigation', sidebar.value ? 'side' : 'top')
  root.dataset.density = compact.value ? 'compact' : 'regular'
  root.style.colorScheme = root.dataset.theme
  localStorage.setItem('qidi.theme', mode.value)
  localStorage.setItem('qidi.sidebar', root.dataset.sidebar)
  localStorage.setItem('qidi.density', root.dataset.density)
  document
    .querySelector('meta[name=theme-color]')
    ?.setAttribute('content', dark.value ? '#000000' : '#ffffff')
})

// Layout belongs to the current account. Keep each group mounted once, in reading order.
export const sectionNames = { metrics: '今日概览', trends: '流量与快递公司', recent: '最近入库与公告' }
export type Section = keyof typeof sectionNames
const defaults = Object.keys(sectionNames) as Section[]
const layoutKey = computed(() => 'qidi.home.' + state.user.id)
export const layout = ref<Section[]>([...defaults])
watchEffect(() => {
  const stored = localStorage.getItem(layoutKey.value)?.split(',') ?? []
  layout.value =
    stored.length === defaults.length && defaults.every((key) => stored.includes(key))
      ? (stored as Section[])
      : [...defaults]
})
export function moveSection(from: number, to: number) {
  if (from < 0 || from >= defaults.length || to < 0 || to >= defaults.length || from === to) return
  const next = [...layout.value]
  next.splice(to, 0, ...next.splice(from, 1))
  layout.value = next
  localStorage.setItem(layoutKey.value, next.join(','))
}
export function resetAppearance() {
  resetStudio()
  mode.value = 'auto'
  quiet.value = false
  sidebar.value = false
  inkSidebar.value = false
  compact.value = false
  if (state.admin) {
    layout.value = [...defaults]
    localStorage.removeItem(layoutKey.value)
  }
}
