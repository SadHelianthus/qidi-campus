import type { Point } from './deliveryRoute'

export interface CampusSite {
  id: number
  anchor: number | null
  name: string
  campus: string
  used: number
  capacity: number
  lockers: number
  issues: number
  waiting: number
  delivery: number
  transfers: number
  onDuty: number
  staff: number
}
export function load(site: CampusSite) {
  const occupancy = site.used / Math.max(1, site.capacity)
  const level = occupancy >= 0.85 ? 'alert' : occupancy >= 0.65 || site.waiting >= 5 ? 'busy' : 'normal'
  return {
    level,
    percent: Math.floor(occupancy * 100),
    label: { alert: '容量预警', busy: '繁忙', normal: '正常' }[level],
  }
}

// The dormitory and west campus pairs share very little screen space. Walk the
// candidate offsets in a stable order, keeping the tip fixed at the road entrance.
export function locatePins(
  canvas: HTMLCanvasElement,
  pins: { el: HTMLElement; point: Point; below: boolean }[],
) {
  const area = canvas.getBoundingClientRect()
  const occupied = Array.from(
    canvas.parentElement!.querySelectorAll(
      '.mode,.camera,.caption,.place-dock,.edge-panel,.lightbar,.map-tools',
    ),
    (el) => el.getBoundingClientRect(),
  ).filter((rect) => rect.width)
  const sizes = pins.map(({ el }) => [el.offsetWidth, el.offsetHeight])
  pins.forEach(({ el, point: [x, y], below }, index) => {
    const [w, h] = sizes[index]
    el.style.visibility = 'hidden'
    if (!w || !h || x < 0 || y < 0 || x > area.width || y > area.height) return
    const rise = h / 2 + (area.width < 630 ? 22 : 35)
    const shift = below ? 1 : -1
    const maxX = area.width - w / 2 - 6,
      maxY = area.height - h / 2 - 6
    // Try the free space next to the nearest neighbour before flipping
    // the leader across a second entrance (especially on narrow screens).
    for (const dy of [rise, rise + h + 8, -rise, -rise - h - 8, rise + 2 * h + 16, -rise - 2 * h - 16]) {
      const cy = Math.max(h / 2 + 6, Math.min(maxY, y + shift * dy))
      const candidates = [x]
      for (const r of occupied) {
        if (r.bottom < area.top + cy - h / 2 - 5 || r.top > area.top + cy + h / 2 + 5) continue
        candidates.push(r.left - area.left - w / 2 - 6, r.right - area.left + w / 2 + 6)
      }
      for (const candidate of candidates.sort((a, b) => Math.abs(a - x) - Math.abs(b - x))) {
        const cx = Math.max(w / 2 + 6, Math.min(maxX, candidate))
        if (Math.abs(cx - x) > Math.max(110, w)) continue
        const rect = new DOMRect(area.left + cx - w / 2, area.top + cy - h / 2, w, h)
        if (
          Math.abs(cy - y) < h / 2 + 7 ||
          occupied.some(
            (r) =>
              r.left < rect.right + 5 &&
              r.right > rect.left - 5 &&
              r.top < rect.bottom + 5 &&
              r.bottom > rect.top - 5,
          )
        )
          continue
        occupied.push(rect)
        el.style.left = Math.round(cx - w / 2) + 'px'
        el.style.top = Math.round(cy - h / 2) + 'px'
        const line = el.querySelector('i')!
        line.style.height = Math.hypot(x - cx, y - cy) + 'px'
        line.style.transform = 'rotate(' + Math.atan2(cx - x, y - cy) + 'rad)'
        el.style.visibility = 'visible'
        return
      }
    }
  })
}
