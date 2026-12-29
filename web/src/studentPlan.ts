import { ref } from 'vue'
import { dormPoint, landmarks } from './deliveryRoute'
import model from './hbeu.json' with { type: 'json' }
import { notify, state } from './store'
export const places = [
  ...landmarks.map((l) => l.name),
  ...Object.entries(model.dorms).flatMap(([area, list]) => list.map((_, i) => area + (i + 1) + '栋')),
]
import { days, type ClassTime } from './studentTiming'
type Settings = { favorites: string[]; source: string; courses: ClassTime[] }
export function usePlan() {
  const key = 'qidi.schedule.v1.' + state.user.id
  const dorm = dormPoint((state.user.dorm || '').match(/^.*?[栋楼幢]/u)?.[0] || '')
  const name = places.find((p) => dorm && dormPoint(p)?.join(',') === dorm.join(',')) || '图书馆'
  const plan = ref<Settings>({ favorites: [], source: name, courses: [] })
  try {
    const data = JSON.parse(localStorage.getItem(key) || 'null')
    if (data && Array.isArray(data.favorites) && Array.isArray(data.courses)) {
      plan.value = {
        source: places.includes(data.source) ? data.source : name,
        favorites: data.favorites.filter((p: string) => places.includes(p)),
        courses: data.courses.filter(
          (c: ClassTime) =>
            c &&
            Number.isInteger(c.weekday) &&
            days[c.weekday] &&
            Number.isInteger(c.start) &&
            Number.isInteger(c.end) &&
            c.start >= 0 &&
            c.end <= 1440 &&
            c.start < c.end,
        ),
      }
    }
  } catch {
    /* Missing or invalid data uses the profile default. */
  }
  function save() {
    try {
      localStorage.setItem(key, JSON.stringify(plan.value))
    } catch {
      notify('当前浏览器无法保存设置。', 'error')
    }
  }
  return { plan, save }
}
