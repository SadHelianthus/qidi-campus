// Site-only alias for the motion preference shared by the tour and warehouse.
// The public demo does not import the workstation's account or local settings.
import { ref } from 'vue'
const media = matchMedia('(prefers-reduced-motion: reduce)')
export const reducedMotion = ref(media.matches)
function syncMotion() {
  reducedMotion.value = media.matches
  document.documentElement.dataset.motion = media.matches ? 'reduce' : 'full'
}
media.addEventListener('change', syncMotion)
syncMotion()
