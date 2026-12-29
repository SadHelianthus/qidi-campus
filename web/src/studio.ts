import { ref, watch, computed } from 'vue'
import { state, notify } from './store'

export const palettes = {
  blue: ['海蓝', '#0068d5', '#6eb9ff'],
  jade: ['松石', '#007763', '#63dbc2'],
  iris: ['鸢尾', '#6846c5', '#bcabff'],
  rose: ['蔷薇', '#b53664', '#ff99bb'],
  amber: ['琥珀', '#a24a11', '#ffaf70'],
} as const
export const layouts = { standard: '标准', focus: '专注', minimal: '极简' }
export const papers = { campus: '动态校园', silk: '晴空', glow: '暮色', local: '本机照片' }
export const accent = ref<keyof typeof palettes>('blue')
export const styleMode = ref<keyof typeof layouts>('standard')
export const paper = ref<keyof typeof papers>('campus')
export const photo = ref('')
export const focusMode = computed(() => styleMode.value === 'focus')
export const plain = computed(() => styleMode.value === 'minimal')
const storage = computed(() => 'qidi.studio.' + state.user.id)
watch(
  storage,
  (key) => {
    const value = localStorage.getItem(key)?.split('|') || []
    const [a, m, b] = value as [keyof typeof palettes, keyof typeof layouts, keyof typeof papers]
    accent.value = Object.hasOwn(palettes, a) ? a : 'blue'
    styleMode.value = Object.hasOwn(layouts, m) ? m : 'standard'
    const data = localStorage.getItem(key + '.photo') || ''
    photo.value = /^data:image\/(jpeg|webp);base64,[a-zA-Z0-9+/=]+$/.test(data) ? data : ''
    paper.value = Object.hasOwn(papers, b) && (b !== 'local' || photo.value) ? b : 'campus'
  },
  { immediate: true, flush: 'sync' },
)
watch(
  [accent, styleMode, paper],
  () => {
    const root = document.documentElement
    root.dataset.studio = styleMode.value
    root.dataset.palette = accent.value
    const [, light, dark] = palettes[accent.value]
    root.style.setProperty('--chosen-light', light)
    root.style.setProperty('--chosen-dark', dark)
    if (state.user.id) {
      try {
        localStorage.setItem(storage.value, [accent.value, styleMode.value, paper.value].join('|'))
      } catch {
        notify('当前浏览器无法保存外观设置', 'error')
      }
    }
  },
  { immediate: true },
)
export function clearPhoto() {
  photo.value = ''
  if (paper.value === 'local') paper.value = 'campus'
  localStorage.removeItem(storage.value + '.photo')
}
export async function choosePhoto(e: Event) {
  const el = e.currentTarget as HTMLInputElement
  const file = el.files?.[0]
  el.value = ''
  if (!file) return
  const key = storage.value
  if (!['image/jpeg', 'image/png', 'image/webp'].includes(file.type) || file.size > 12 * 1024 * 1024) {
    notify('请选择 12 MB 以内的 JPG、PNG 或 WebP 图片', 'error')
    return
  }
  try {
    const img = await createImageBitmap(file)
    const scale = Math.min(1, 1920 / img.width, 1600 / img.height)
    const canvas = document.createElement('canvas')
    canvas.width = Math.max(1, Math.round(img.width * scale))
    canvas.height = Math.max(1, Math.round(img.height * scale))
    canvas.getContext('2d')!.drawImage(img, 0, 0, canvas.width, canvas.height)
    img.close()
    if (key !== storage.value) return
    const url = canvas.toDataURL('image/jpeg', 0.82)
    localStorage.setItem(key + '.photo', url)
    photo.value = url
    paper.value = 'local'
  } catch {
    notify('无法保存照片，请换一张较小的图片', 'error')
  }
}
export function resetStudio() {
  styleMode.value = 'standard'
  accent.value = 'blue'
  paper.value = 'campus'
}
