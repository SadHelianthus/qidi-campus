export interface Site {
  id: number
  name: string
  campus: string
  used: number | null
  capacity: number
}
export interface Stock {
  id: number
  tracking: string
  site: number
  shelf: string
  carrier: string
  blocked: number
  service: Job['kind'] | null
}
export interface Job {
  id: number
  kind: 'locker' | 'transfer' | 'delivery'
  tracking: string
  parcel: number
  site: number
  dest: number
  stage: string
  address: string
  window: string
  building: string
  rating: number | null
  reason: string
  courier: string
  driver: number
  door: number
  token?: string
  at: string
  finished?: string
  shelf: string
}
export type RouteItem = Pick<Job, 'id' | 'address' | 'building' | 'window' | 'tracking' | 'shelf'>
export interface Ticket {
  tracking: string | null
  parcel: number | null
  incident: number | null
  status: string | null
  caseStage: string | null
  sameSite: number
  frozen: number
  service: number
  id: number
  site: number
  kind: string
  body: string
  name: string
  stage: string
  reply: string
  rating: number
  updated: string
}
export interface Manifest {
  id: number
  site: number
  name: string
  items: { tracking: string; username: string; carrier: string; size?: string }[]
  stage: string
  at: string
  result: string
}
export interface Network {
  total: number
  counts: Record<string, number>
  waiting?: number
  windows?: string[]
  route?: RouteItem[]
  driver?: number
  drivers?: { id: number; name: string; count: number }[]
  doors?: Job[]
  sites: Site[]
  packages: Stock[]
  jobs: Job[]
  tickets: Ticket[]
  manifests: Manifest[]
}
export const stage: Record<string, string> = {
  moving: '等待接收',
  sent: '待确认',
  receive: '已入库',
  reject: '已退回',
  locked: '已锁柜',
  opened: '已开门',
  waiting: '等待接单',
  onway: '配送中',
  failed: '配送未成功',
  returning: '退站中',
  rebook: '改约待回站',
  returned: '已回站自取',
  arrived: '待签收',
  done: '已完成',
  cancelled: '已撤回',
  open: '待受理',
  working: '处理中',
}
