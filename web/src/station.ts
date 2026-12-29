import { computed, onMounted, onUnmounted, ref } from 'vue'
import { api, notify, feedOnline, state, type Parcel } from './store'
import { showParcel } from './parcels'
export interface Branch {
  id: number
  name: string
  campus: string
  opens: number
  closes: number
  quota: number
  rev: number
  active: boolean
}
export const clock = (minutes: number) =>
  String(Math.floor(minutes / 60)).padStart(2, '0') + ':' + String(minutes % 60).padStart(2, '0')
export const siteLabel = (b: Branch) => b.campus + ' · ' + b.name

// Navigation also accepts the pre-existing parcel ID list for the main warehouse.
export function useBranches() {
  const branchLink = /^site:(\d+)(?::([\d,]+))?$/.exec(String(state.focus))
  const ids = String(branchLink ? branchLink[2] || '' : state.focus)
    .split(',')
    .map(Number)
    .filter((id) => Number.isSafeInteger(id) && id > 0)
  const sites = ref<Branch[]>([])
  const site = ref(state.user.site || Number(branchLink?.[1]) || 0)
  const branch = computed(() => sites.value.find((b) => b.id === site.value))
  const title = computed(() => (branch.value ? siteLabel(branch.value) : ''))
  let loaded = 0
  async function loadSites() {
    if (Date.now() - loaded < 30000) return
    const all = await api<Branch[]>('/branches')
    if (!site.value) {
      const student = state.user.role === 'student'
      const available = state.parcels.find((p) => p.status === 'stored' && !p.blocked)
      const parcel = !student && ids.length === 1 ? await api<Parcel>('/parcels/' + ids[0]) : null
      site.value = all.find((b) => b.active)?.id || parcel?.siteId || available?.siteId || 1
    }
    if (!all.some((b) => b.id === site.value)) throw new Error('找不到该站点，请重新选择')
    sites.value = all
    loaded = Date.now()
  }
  return { site, branch, sites, title, loadSites, ids }
}

export interface Rack {
  position: number | null
  code: string
  used: number
  capacity: number
  size: string
  first: number
  turns: number
}
export interface Box {
  blocked: boolean
  id: number
  tracking: string
  shelf: string
  rack: string
  slot: number
  reserved: boolean
  booked: boolean
  recipientId: number | null
  carrier: string
  receivedAt: string
}
export interface Warehouse {
  site: number
  hours: number
  samples: number
  target: Record<string, string | null>
  rev: number
  racks: Rack[]
  parcels: Box[]
  recommended: Record<string, string | null>
}
export const sizes: Record<string, string> = { S: '小件', M: '中件', L: '大件', X: '其他' }
export function infer(tracking: string) {
  const map: Record<string, string> = {
    SF: '顺丰速运',
    JT: '极兔速递',
    JD: '京东物流',
    EMS: '邮政 EMS',
    YT: '圆通速递',
    ZTO: '中通快递',
    ZT: '中通快递',
    ST: '申通快递',
    YD: '韵达快递',
    YTEX: '圆通速递',
  }
  const key = Object.keys(map).find((k) => tracking.toUpperCase().startsWith(k))
  return key ? map[key] : ''
}
export async function openBox(id: number) {
  try {
    showParcel('detail', await api<Parcel>('/parcels/' + id))
  } catch (e) {
    notify((e as Error).message, 'error')
  }
}
export function useLive(load: () => Promise<void>, hasSnapshot = false) {
  const error = ref(''),
    connected = feedOnline
  let timer = 0,
    running = false,
    pending = false,
    disposed = false
  async function sync() {
    if (disposed) return
    if (running) {
      pending = true
      return
    }
    running = true
    try {
      await load()
      error.value = ''
    } catch (e) {
      error.value = (e as Error).message
    } finally {
      running = false
      if (pending) {
        pending = false
        void sync()
      }
    }
  }
  const dependencies: Partial<Record<typeof state.page, string[]>> = {
    command: ['station', 'orders', 'team', 'queue', 'accounts'],
    lab: ['station', 'team', 'queue', 'accounts'],
    walk: ['station', 'queue', 'accounts'],
    campus: ['station', 'team', 'queue', 'accounts'],
    team: ['station', 'team', 'accounts'],
    queue: ['station', 'queue', 'accounts'],
    warehouse: ['station'],
    issues: ['station'],
    insights: ['station', 'queue', 'team', 'accounts'],
    home: ['station', 'orders', 'accounts'],
  }
  function onChanges(event: Event) {
    if (document.hidden) return
    const topics = (event as CustomEvent<string[]>).detail
    const watched = dependencies[state.page]
    if (!topics || !watched || topics.some((k) => k === 'refresh' || watched.includes(k))) void sync()
  }
  onMounted(() => {
    if (!hasSnapshot) void sync()
    window.addEventListener('qidi-sync', onChanges)
    timer = window.setInterval(() => {
      if (!document.hidden) void sync()
    }, 15000)
  })
  onUnmounted(() => {
    disposed = true
    window.removeEventListener('qidi-sync', onChanges)
    clearInterval(timer)
  })
  return { error, connected, sync }
}
