import { ref, shallowRef } from 'vue'
import { notify } from './store'

interface InstallEvent extends Event {
  prompt: () => Promise<void>
  userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>
}

const installedView = matchMedia('(display-mode: standalone)')
export const standalone = ref(
  installedView.matches || !!(navigator as Navigator & { standalone?: boolean }).standalone,
)
export const installDialog = ref(false)
export const installOffer = shallowRef<InstallEvent>()
export const fullscreen = ref(false)
export const immersive = ref(false)
export const handheld =
  /iPhone|iPad|iPod/.test(navigator.userAgent) ||
  (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)

export function listenDisplay() {
  function prompt(e: Event) {
    e.preventDefault()
    installOffer.value = e as InstallEvent
  }
  function installed() {
    installOffer.value = undefined
    installDialog.value = false
    notify('已添加栖递，可从桌面打开')
  }
  function changed() {
    fullscreen.value = document.fullscreenElement === document.documentElement || immersive.value
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape' && immersive.value && !document.querySelector('dialog[open]'))
      void toggleScreen()
  }
  function mode() {
    standalone.value = installedView.matches
  }
  window.addEventListener('beforeinstallprompt', prompt)
  window.addEventListener('appinstalled', installed)
  document.addEventListener('fullscreenchange', changed)
  document.addEventListener('keydown', key)
  installedView.addEventListener('change', mode)
  return () => {
    window.removeEventListener('beforeinstallprompt', prompt)
    window.removeEventListener('appinstalled', installed)
    document.removeEventListener('fullscreenchange', changed)
    document.removeEventListener('keydown', key)
    installedView.removeEventListener('change', mode)
  }
}
export async function installApp() {
  const event = installOffer.value
  if (!event) {
    installDialog.value = true
    return
  }
  installOffer.value = undefined
  try {
    await event.prompt()
    await event.userChoice
  } catch {
    installDialog.value = true
  }
}
export async function toggleScreen() {
  if (immersive.value) {
    immersive.value = fullscreen.value = false
    document.documentElement.classList.remove('immersive-view')
    return
  }
  if (document.fullscreenElement) {
    await document.exitFullscreen().catch(() => notify('请通过浏览器退出全屏'))
    return
  }
  if (document.fullscreenEnabled) {
    try {
      await document.documentElement.requestFullscreen()
      return
    } catch {
      /* No browser-level full screen on this device. */
    }
  }
  document.documentElement.classList.add('immersive-view')
  immersive.value = fullscreen.value = true
  notify('已收起导航，在账户菜单中退出。隐藏浏览器栏请从主屏幕启动。')
}
