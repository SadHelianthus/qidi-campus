import { useTemplateRef, onMounted, onBeforeUnmount, watch, ref } from 'vue'
import { state } from './store'

export function useGlassBar() {
  const lifted = ref(false)
  const nav = useTemplateRef<HTMLElement>('nav')
  const track = () => {
    lifted.value = window.scrollY > 16
  }
  function align() {
    const el = nav.value
    const item = el?.querySelector<HTMLElement>('[aria-current],.current')
    if (!item || !el) return
    el.style.setProperty('--pos', item.offsetLeft + 'px')
    el.style.setProperty('--size', item.offsetWidth + 'px')
  }
  watch(
    nav,
    (el, _, cleanup) => {
      if (!el) return
      align()
      const observer = new ResizeObserver(align)
      observer.observe(el)
      for (const item of el.children) observer.observe(item)
      cleanup(() => observer.disconnect())
    },
    { flush: 'post' },
  )
  watch(() => state.serial, align, { flush: 'post' })
  onMounted(() => {
    track()
    window.addEventListener('scroll', track, { passive: true })
  })
  onBeforeUnmount(() => window.removeEventListener('scroll', track))
  return { lifted }
}
