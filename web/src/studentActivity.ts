import { reactive, ref, watch } from 'vue'
import { api, state, notify, type Parcel } from './store'
import { panel, showParcel } from './parcels'
import type { Job } from './network'

type Visit = {
  id: number
  site: number
  code: string
  stage: 'booked' | 'waiting' | 'called'
  day: string
  slot: number | null
  ahead: number
}
type Desk = {
  id: number
  name: string
  campus: string
  opens: number
  closes: number
  minutes: number
  waiting: number
}
type Service = Pick<
  Job,
  | 'id'
  | 'stage'
  | 'kind'
  | 'site'
  | 'parcel'
  | 'finished'
  | 'dest'
  | 'reason'
  | 'door'
  | 'window'
  | 'building'
>
type Snapshot = { sites: Desk[]; visits: Visit[]; jobs: Service[]; parcels: Parcel[] }
type Appointment = Visit & { name: string; minutes: number }
const empty = () => ({
  sites: [] as Desk[],
  jobs: [] as Service[],
  visits: [] as Appointment[],
  ready: false,
  error: '',
})
export const studentActivity = reactive(empty())
export const masked = ref(false)

// Mounted once at the application boundary. Cancel the old account's updates
// synchronously, even when a new student signs in while requests are pending.
export function useStudentActivity() {
  watch(masked, (hidden) => {
    if (state.user.role === 'student') {
      try {
        sessionStorage.setItem('qidi.hidden.' + state.user.id, String(hidden))
      } catch {
        /* Private mode */
      }
    }
  })
  watch(
    () => state.page,
    (_, from) => {
      if (state.user.role === 'student' && (from === 'home' || from === 'parcels')) masked.value = true
    },
  )
  watch(
    () => state.user,
    (user, old, cleanup) => {
      Object.assign(studentActivity, empty())
      if (old?.id !== user.id) {
        masked.value = document.hidden
        try {
          if (sessionStorage.getItem('qidi.hidden.' + user.id) === 'true') masked.value = true
        } catch {
          /* Private mode */
        }
      }
      if (user.role !== 'student') return
      let alive = true,
        running = false,
        again = false
      const alerted = new Set<string>()
      const protect = (event: Event) => {
        if (event.type === 'visibilitychange' && !document.hidden) return
        masked.value = true
        if (panel.view === 'detail') showParcel('')
      }
      async function sync() {
        if (!alive || document.hidden || !navigator.onLine) return
        if (running) {
          again = true
          return
        }
        running = true
        try {
          const previous = state.parcels
          const { sites, jobs, visits, parcels } = await api<Snapshot>('/student/activity')
          if (!alive) return
          const unchanged = state.parcels === previous
          if (unchanged && JSON.stringify(previous) !== JSON.stringify(parcels)) state.parcels = parcels
          // A changed assignment, cancellation, or pickup invalidates any open pass.
          const shown = panel.item
          if (panel.view === 'detail' && shown?.pickupCode && unchanged) {
            if (!parcels.some((p) => p.id === shown.id && p.pickupCode === shown.pickupCode)) showParcel('')
          }
          const appointments = visits.map((v) => {
            const site = sites.find((s) => s.id === v.site)!
            return { ...v, name: site.name, minutes: site.minutes }
          })
          Object.assign(studentActivity, { sites, jobs, visits: appointments, ready: true, error: '' })
          for (const v of appointments) {
            if (v.stage === 'booked' || (v.stage === 'waiting' && v.ahead > 2)) continue
            const key = v.id + '-' + v.stage
            if (alerted.has(key)) continue
            alerted.add(key)
            const hint =
              v.stage === 'called'
                ? '已叫号，请到服务台取件'
                : v.ahead
                  ? '前方还有 ' + v.ahead + ' 人，请准备取件'
                  : '即将叫号，请准备取件'
            notify(v.name + ' · ' + v.code + ' ' + hint)
          }
        } catch (e) {
          if (alive) studentActivity.error = (e as Error).message
        } finally {
          running = false
          if (again) {
            again = false
            void sync()
          }
        }
      }
      const changes = (e: Event) => {
        const topics = (e as CustomEvent<string[]>).detail
        if (!topics || topics.some((t) => ['queue', 'station', 'accounts', 'refresh'].includes(t)))
          void sync()
      }
      window.addEventListener('qidi-sync', changes)
      document.addEventListener('visibilitychange', protect)
      window.addEventListener('pagehide', protect)
      const timer = window.setInterval(sync, 30000)
      void sync()
      cleanup(() => {
        alive = false
        clearInterval(timer)
        window.removeEventListener('qidi-sync', changes)
        document.removeEventListener('visibilitychange', protect)
        window.removeEventListener('pagehide', protect)
      })
    },
    { immediate: true, flush: 'sync' },
  )
}
