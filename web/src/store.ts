import { reactive, computed, ref } from 'vue'

export const feedOnline = ref(false)
export const roles = {
  admin: '超级管理员',
  student: '学生',
  manager: '站点管理员',
  driver: '配送员',
  courier: '快递员',
}
export const can = (permission: string) => !state.user.disabled?.includes(permission)
export const staff = computed(() => ['manager', 'driver', 'courier'].includes(state.user.role))
export interface User {
  id: number
  name: string
  username: string
  role: keyof typeof roles
  site: number
  siteName: string
  disabled: string[]
  phone: string
  email: string
  dorm: string
  enabled: boolean
  demoAccount?: boolean
}
export interface Parcel {
  id: number
  tracking: string
  carrier: string
  recipient: string
  recipientId: number
  phone: string
  shelf: string
  pickupCode: string | null
  blocked: boolean
  site: string
  siteId: number
  service: string | null
  status: 'pending' | 'stored' | 'picked' | 'closed'
  receivedAt: string | null
  pickedAt: string | null
}
export interface Order {
  id: number
  number: string
  sender: string
  senderPhone: string
  recipient: string
  phone: string
  address: string
  carrier: string
  weight: number
  note: string
  createdAt: string
  status: 'pending' | 'accepted' | 'shipped' | 'cancelled'
  fee: number
  paymentStatus: 'unpaid' | 'paid' | 'refunded'
  paidAt: string | null
}
export interface Notice {
  id: number
  title: string
  body: string
  category: 'schedule' | 'general' | 'service'
  createdAt: string
}
export interface Message {
  id: number
  title: string
  body: string
  createdAt: string
  kind: 'parcel' | 'order' | 'notice' | 'ticket'
  site?: number
  targetId: number
  read: boolean
}
export interface Report {
  stats: {
    receivedToday: number
    pickedToday: number
    awaiting: number
    todayOrders: number
    pendingOrders: number
    receivedChange: number | null
    pickedChange: number | null
    awaitingChange: number | null
    orderChange: number | null
    overdue: number
    revenueToday: number
    activeUsers: number
  }
  trend: {
    date: string
    label: string
    received: number
    picked: number
    closed: number
    orders: number
    revenue: number
  }[]
  carriers: { name: string; count: number }[]
  recent: Parcel[]
}
type Session = { user: User | null; demo: boolean }
export type Page =
  | 'command'
  | 'mapedit'
  | 'lab'
  | 'walk'
  | 'insights'
  | 'campus'
  | 'team'
  | 'network'
  | 'system'
  | 'queue'
  | 'ocr'
  | 'warehouse'
  | 'board'
  | 'intake'
  | 'issues'
  | 'audit'
  | 'assistant'
  | 'home'
  | 'parcels'
  | 'orders'
  | 'stats'
  | 'users'
  | 'notices'
  | 'profile'
  | 'messages'
export const carriers = [
  '顺丰速运',
  '中通快递',
  '圆通速递',
  '韵达快递',
  '申通快递',
  '京东物流',
  '邮政 EMS',
  '极兔速递',
]
export const state = reactive({
  user: {} as User,
  admin: false,
  demo: false,
  loading: true,
  page: 'home' as Page,
  focus: 0 as number | string,
  serial: 0,
  users: [] as User[],
  notices: [] as Notice[],
  messages: [] as Message[],
  parcels: [] as Parcel[],
  report: null as Report | null,
  failure: '',
  toast: '',
  error: false,
})
export const unread = computed(() => state.messages.filter((m) => !m.read).length)
export function dateTime(iso?: string | null) {
  return iso ? iso.slice(5, 16).replace('-', '/').replace('T', ' ') : '—'
}
export const today = () => new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Shanghai' }).format(new Date())
let toastTimer = 0
export function notify(message: string, kind: 'error' | 'success' = 'success') {
  clearTimeout(toastTimer)
  state.toast = message
  state.error = kind === 'error'
  toastTimer = window.setTimeout(() => (state.toast = ''), 3000)
}
export const offline = ref(!navigator.onLine)
const pendingWrites = new Set<string>()
export async function api<T>(url: string, method = 'GET', data?: unknown): Promise<T> {
  if (method === 'GET') return request<T>(url, method, data)
  if (!navigator.onLine) throw new Error('网络已断开，恢复连接后请再提交')
  const key = JSON.stringify([state.user.id, method, url, data])
  if (pendingWrites.has(key)) throw new Error('正在提交，请稍候')
  pendingWrites.add(key)
  try {
    return await request<T>(url, method, data)
  } finally {
    pendingWrites.delete(key)
  }
}
async function request<T>(url: string, method = 'GET', data?: unknown): Promise<T> {
  const account = state.user.id
  let result: Response
  try {
    result = await fetch('/api' + url, {
      method,
      headers: data !== undefined ? { 'Content-Type': 'application/json' } : {},
      body: data !== undefined ? JSON.stringify(data) : undefined,
      signal: AbortSignal.timeout(url === '/assistant' ? 46000 : 15000),
    })
  } catch {
    offline.value = !navigator.onLine
    throw new Error(
      method === 'GET' ? '连接失败，请确认栖递服务已启动' : '未收到提交结果，请恢复连接并核对记录后再试',
    )
  }
  const payload = await result.json().catch(() => null)
  if (!result.ok || !payload) {
    if (result.status === 401 && account && account === state.user.id && url !== '/session') {
      clearAccount()
      notify('登录已过期，请重新登录', 'error')
    }
    throw new Error(payload?.error || '请求失败，请稍后重试')
  }
  return payload
}
export function allowed(page: Page) {
  if (page === 'walk') return state.user.role === 'student'
  if (['command', 'lab', 'mapedit'].includes(page)) return state.admin
  if (state.admin) return true
  if (!staff.value)
    return ![
      'team',
      'insights',
      'campus',
      'system',
      'users',
      'stats',
      'ocr',
      'warehouse',
      'board',
      'intake',
      'audit',
    ].includes(page)
  if (['profile', 'network', 'messages', 'team'].includes(page)) return true
  if (state.user.role !== 'manager') return false
  if (page === 'warehouse') return can('manage_stock')
  if (page === 'queue') return can('manage_queue')
  return ['insights', 'campus'].includes(page) && can('reports')
}
export function go(page: Page, focus: number | string = 0, historyEntry = true) {
  if (
    state.page === 'mapedit' &&
    state.admin &&
    !window.dispatchEvent(new Event('qidi-map-leave', { cancelable: true }))
  ) {
    if (!historyEntry) history.replaceState(null, '', '#mapedit')
    return
  }
  if (!allowed(page)) {
    page = staff.value ? 'network' : 'home'
    focus = 0
  }
  state.focus = focus
  state.serial++
  state.page = page
  if (historyEntry && location.hash !== '#' + page) history.pushState(null, '', '#' + page)
  window.scrollTo(0, 0)
}
// Keep focus and account changes synchronous. Only the two model entry
// points need snapshots and can wait for a scene surface to mount.
export function enterScene(page: 'warehouse' | 'campus', focus: number | string = 0) {
  if (!document.startViewTransition || document.documentElement.dataset.motion === 'reduce') {
    go(page, focus)
    return
  }
  const serial = state.serial
  document.startViewTransition(async () => {
    if (state.serial !== serial) return
    go(page, focus)
    const limit = performance.now() + 400
    while (
      performance.now() < limit &&
      state.page === page &&
      !document.querySelector('.atlas, .map .stage')
    ) {
      await new Promise<void>((resolve) => setTimeout(resolve, 16))
    }
  })
}
export function fromHash() {
  const page = location.hash.slice(1) as Page
  go(
    [
      'home',
      'command',
      'mapedit',
      'lab',
      'walk',
      'team',
      'campus',
      'insights',
      'network',
      'system',
      'parcels',
      'orders',
      'stats',
      'users',
      'notices',
      'profile',
      'messages',
      'queue',
      'ocr',
      'warehouse',
      'board',
      'intake',
      'issues',
      'audit',
      'assistant',
    ].includes(page)
      ? page
      : 'home',
    0,
    false,
  )
}
type Delta = { owner: number; revision: number; reset: boolean; items: Message[]; removed: number[] }
let revision = 0
const inbox = () => api<Delta>('/messages/updates?after=' + revision)
function mergeMessages(delta: Delta) {
  if (delta.owner !== state.user.id || (!delta.reset && delta.revision <= revision)) return
  revision = delta.revision
  if (delta.reset) {
    state.messages = delta.items
    return
  }
  const messages = new Map(state.messages.map((m) => [m.id, m]))
  for (const id of delta.removed) messages.delete(id)
  for (const item of delta.items) messages.set(item.id, item)
  state.messages = [...messages.values()].sort(
    (a, b) => b.createdAt.localeCompare(a.createdAt) || b.id - a.id,
  )
}
let version = 0
function clearAccount() {
  version++
  revision = 0
  if (state.user.id)
    try {
      sessionStorage.removeItem('qidi.order.' + state.user.id)
    } catch {
      /* private mode */
    }
  state.user = {} as User
  state.admin = false
  state.report = null
  state.messages = []
  state.parcels = []
  state.notices = []
  state.users = []
  state.failure = ''
  state.focus = 0
}
export async function refresh() {
  if (!state.user.id) return
  const v = ++version
  try {
    const [report, users, notices, messages, parcels] = await Promise.all([
      api<Report>('/dashboard'),
      state.admin ? api<User[]>('/users') : [],
      api<Notice[]>('/notices'),
      inbox(),
      state.admin ? [] : api<Parcel[]>('/parcels'),
    ])
    if (version === v) {
      mergeMessages(messages)
      Object.assign(state, { report, users, notices, parcels, failure: '' })
    }
  } catch (e) {
    if (version === v) state.failure = (e as Error).message
  }
}
async function enter(session: Session, initial = false) {
  clearAccount()
  state.demo = session.demo
  if (!session.user) return
  state.user = session.user
  state.admin = session.user.role === 'admin'
  localStorage.setItem('qidi.visited', 'true')
  if (initial) fromHash()
  else go('home')
  await refresh()
}
export async function signIn(data: object, register = false) {
  await enter(await api<Session>(register ? '/register' : '/session', 'POST', data))
}
export function demoLogin(username: string) {
  return signIn({ username, password: username + '123' })
}
export async function logout() {
  await api('/session', 'DELETE')
  clearAccount()
  history.replaceState(null, '', location.pathname)
}
export async function start() {
  state.loading = true
  state.failure = ''
  try {
    let session = await api<Session>('/session')
    state.demo = session.demo
    if (!session.user && session.demo && !localStorage.getItem('qidi.visited')) {
      session = await api<Session>('/session', 'POST', { username: 'admin', password: 'admin123' }).catch(
        () => session,
      )
    }
    await enter(session, true)
  } catch (e) {
    state.failure = (e as Error).message
  } finally {
    state.loading = false
  }
}
export async function pollMessages() {
  if (document.hidden || !state.user.id) return
  const v = version
  try {
    const session = await api<Session>('/session')
    if (version !== v) return
    if (session.user?.id !== state.user.id) {
      await enter(session)
      return
    }
    if (
      JSON.stringify(session.user?.disabled) !== JSON.stringify(state.user.disabled) ||
      session.user.role !== state.user.role ||
      session.user.site !== state.user.site
    ) {
      state.user = session.user
      state.admin = session.user.role === 'admin'
      go(allowed(state.page) ? state.page : staff.value ? 'network' : 'home')
      await refresh()
      return
    }
    const delta = await inbox()
    if (version !== v || delta.owner !== state.user.id || delta.revision < revision) return
    const incoming = delta.items.some(
      (m) => !m.read && !state.messages.some((old) => old.id === m.id && old.createdAt === m.createdAt),
    )
    mergeMessages(delta)
    if (incoming || delta.removed.length || (!staff.value && state.report?.trend.at(-1)?.date !== today()))
      await refresh()
  } catch {
    /* Keep existing content during a transient outage. */
  }
}
