<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted, watch } from 'vue'
import {
  Truck,
  ArrowRightLeft,
  Send,
  Store,
  PanelsTopLeft,
  MessagesSquare,
  ScanLine,
  Plus,
  ArrowUpRight,
  ChevronRight,
  CheckCircle2,
  MapPin,
  Star,
  Search,
  CalendarClock,
  Sparkles,
  CircleAlert,
  Link2,
  Package,
} from '@lucide/vue'
import { type Parcel, allowed, can, roles, state, api, dateTime, notify, refresh, go } from './store'
import { type Network, type Job, type Stock, stage } from './network'
import Modal from './Modal.vue'
import Pager from './Pager.vue'
import ListSkeleton from './ListSkeleton.vue'
import { loadCampusMap } from './deliveryRoute'
import DeliveryPlan from './DeliveryPlan.vue'
import LockerStage from './LockerStage.vue'
import Scanner from './Scanner.vue'
import Timeline from './Timeline.vue'
import illustration from './art/station.svg'

const user = state.user,
  admin = state.admin,
  student = user.role === 'student',
  manager = admin || user.role === 'manager',
  driver = user.role === 'driver',
  courier = user.role === 'courier'
const menus = {
  stock: ['在库包裹', Store],
  manifest: ['到站交接', Truck],
  transfer: ['跨站调拨', ArrowRightLeft],
  delivery: ['上门配送', Send],
  locker: ['智能快递柜', PanelsTopLeft],
  tickets: ['在线工单', MessagesSquare],
} as const
type Tab = keyof typeof menus
const permissions: Record<Tab, string> = {
  stock: 'manage_stock',
  manifest: 'manage_stock',
  delivery: 'manage_jobs',
  locker: 'manage_jobs',
  transfer: 'manage_jobs',
  tickets: 'manage_tickets',
}
const scopes: Tab[] = student
  ? ['stock', 'delivery', 'locker', 'transfer', 'tickets']
  : driver
    ? ['delivery']
    : courier
      ? ['manifest']
      : (Object.keys(menus) as Tab[])
const tabs = computed(() => scopes.filter((k) => can(permissions[k])))
const focusedSite = String(state.focus).match(/^site:(\d+)(?::([a-z]+))?$/)
const targetTab = focusedSite?.[2] || state.focus
const tab = ref<Tab>(tabs.value.find((key) => key === targetTab) || tabs.value[0] || 'stock')
const site = ref(user.site || Number(focusedSite?.[1]) || (student ? 0 : 1))
const info = ref<Network>(),
  error = ref(''),
  search = ref(''),
  q = ref(''),
  page = ref(1),
  size = 12
const routeDriver = ref(0),
  contentKey = ref(''),
  ready = ref(false)
import GroupVerify from './GroupVerify.vue'
const scanGroup = ref(false)
const form = ref(''),
  title = ref(''),
  busy = ref(false),
  warn = ref(''),
  body = ref(''),
  name = ref(''),
  username = ref(''),
  password = ref(''),
  dest = ref(0),
  kind = ref(''),
  capacity = ref(240),
  rating = ref(5),
  target = ref(0),
  image = ref(''),
  detail = ref(''),
  period = ref('尽快送达'),
  ticketSite = ref(1),
  parcel = ref(0)
const ownParcels = computed(() => state.parcels.filter((p) => p.siteId === ticketSite.value))
const ticket = computed(() => info.value?.tickets.find((t) => t.id === target.value))
const current = computed(() => info.value?.sites.find((s) => s.id === (site.value || 1)))
const siteName = (id: number) => {
  const s = info.value?.sites.find((x) => x.id === id)
  return s ? s.campus + ' · ' + s.name : ''
}
const opened = computed(() => info.value?.jobs.find((j) => j.stage === 'opened'))
const todo = computed(() => tabs.value.reduce((sum, key) => sum + pending(key), 0))
function pending(key: Tab) {
  return key === 'stock' ? 0 : info.value?.counts[key] || 0
}
const hints: Record<Tab, string> = {
  stock: '搜索单号、货架、公司',
  manifest: '搜索单号、姓名、交接单号',
  delivery: '搜索单号、地址、配送员',
  transfer: '搜索运单号',
  locker: '搜索运单号',
  tickets: '搜索工单号、内容、运单号',
}
const key = computed(() =>
  new URLSearchParams({
    tab: tab.value,
    site: String(site.value),
    page: String(page.value),
    size: String(size),
    q: q.value,
    driver: String(routeDriver.value),
  }).toString(),
)
let loadSeq = 0,
  timer = 0,
  debounce = 0,
  disposed = false
async function load() {
  if (disposed || !tabs.value.includes(tab.value)) return
  const seq = ++loadSeq,
    requested = key.value
  try {
    const [next] = await Promise.all([
      api<Network>('/network?' + requested),
      tab.value === 'delivery' ? loadCampusMap() : null,
    ])
    if (loadSeq !== seq || requested !== key.value) return
    error.value = ''
    if (site.value && !next.sites.some((s) => s.id === site.value)) {
      site.value = user.site || (student ? 0 : 1)
      if (!ready.value) await load()
      return
    }
    const max = Math.max(1, Math.ceil(next.total / size))
    if (page.value > max) {
      page.value = max
      return
    }
    info.value = next
    contentKey.value = requested
  } catch (e) {
    if (loadSeq === seq) error.value = (e as Error).message
  }
}
function locate(value: string) {
  clearTimeout(debounce)
  search.value = q.value = value
  page.value = 1
}
// Match the anonymous route groups returned by /campus. Never fall back to a delivery address.
function campusBuilding(value: string) {
  const label = value
    .replace(/^西区(?:学生宿舍)?([1-4]栋)$/, '西区宿舍$1')
    .replace(/^三里(?:学生公寓|宿舍|学生宿舍|园学生公寓)?([1-4]栋)$/, '三里公寓$1')
  return /^(?:同大公寓(?:[1-9]|1[0-2])|同大南(?:[1-9]|10)|(?:东区宿舍|[松竹兰桃]苑)[1-6]|(?:西区宿舍|三里公寓)[1-4])栋$/.test(
    label,
  )
    ? label
    : ''
}
function showTrip(job: Job) {
  const building = job.kind === 'delivery' ? campusBuilding(job.building) : ''
  go('campus', `site:${site.value}:trip:${job.site}:${job.dest || 0}:${job.stage}:${building}`)
}
async function initialize() {
  let focus: Parcel | undefined
  const linked = String(state.focus).match(/^ticket:(\d+)$/)
  const id = Number(linked?.[1] || state.focus)
  if (id > 0 && (student || admin)) {
    try {
      focus = await api<Parcel>('/parcels/' + id)
      if (disposed) return
      if (admin) site.value = focus.siteId
      if (linked && student) tab.value = 'tickets'
      else {
        if (focus.service && tabs.value.includes(focus.service as Tab)) tab.value = focus.service as Tab
        locate(focus.tracking)
      }
    } catch (e) {
      notify((e as Error).message, 'error')
    }
  }
  await load()
  ready.value = true
  if (focus && student && info.value) {
    if (linked) openTicket(focus.id, focus.siteId)
    else if (!focus.blocked && focus.status === 'stored')
      open('delivery', '申请上门配送', id, focus.tracking)
  }
}
function synchronize() {
  if (ready.value && !document.hidden) void load()
}
onMounted(() => {
  void initialize()
  window.addEventListener('qidi-sync', synchronize)
  document.addEventListener('visibilitychange', synchronize)
  timer = window.setInterval(synchronize, 30000)
})
onUnmounted(() => {
  disposed = true
  loadSeq++
  clearTimeout(debounce)
  clearInterval(timer)
  window.removeEventListener('qidi-sync', synchronize)
  document.removeEventListener('visibilitychange', synchronize)
})
watch(tabs, (available) => {
  if (!available.includes(tab.value)) {
    info.value = undefined
    form.value = ''
    if (available.length) tab.value = available[0]
  }
  if (available.length && !info.value) void load()
})
watch(
  [site, tab],
  () => {
    locate('')
    routeDriver.value = 0
  },
  { flush: 'sync' },
)
watch(search, (v) => {
  clearTimeout(debounce)
  if (v.trim() === q.value) return
  debounce = window.setTimeout(() => {
    q.value = v.trim()
    page.value = 1
  }, 220)
})
watch(key, () => {
  if (ready.value) void load()
})
const reasons = ['无人接听', '地址有误', '无法通行', '收件人拒收']
function open(action: string, label: string, id = 0, note = '') {
  form.value = action
  title.value = label
  target.value = id
  detail.value = note
  const job = action === 'reschedule' ? info.value?.jobs.find((j) => j.id === id) : undefined
  body.value = action === 'delivery' ? user.dorm : job?.address || ''
  period.value = job && info.value?.windows?.includes(job.window) ? job.window : '尽快送达'
  name.value = username.value = password.value = image.value = warn.value = ''
  kind.value =
    action === 'staff'
      ? 'manager'
      : action === 'fail'
        ? reasons[0]
        : action === 'conclude'
          ? '恢复正常'
          : '服务咨询'
  rating.value = 5
  capacity.value = 240
  dest.value = info.value?.sites.find((s) => s.id !== site.value)?.id || 0
}
function openTicket(id = 0, at = site.value || 1) {
  ticketSite.value = at
  parcel.value = id
  open('ticket', '新建工单')
}
function openJob(p: Stock) {
  if (p.service && tabs.value.includes(p.service)) {
    tab.value = p.service
    locate(p.tracking)
  }
}
async function qr(job: Job) {
  if (!manager || !job.token) return
  open('qr', '模拟柜门码', job.id, siteName(job.site) + ' · ' + job.door + ' 号柜')
  try {
    const url = await (await import('qrcode')).toDataURL(job.token, { scale: 9, margin: 4 })
    if (form.value === 'qr' && target.value === job.id) image.value = url
  } catch {
    warn.value = '生成失败，请刷新后重试'
  }
}
async function importRows(e: Event) {
  const file = (e.target as HTMLInputElement).files?.[0]
  if (!file) return
  if (file.size > 32000) {
    warn.value = '请使用不超过 32 KB 的文件'
    return
  }
  body.value = (await file.text()).replace(/^运单号[,，\t].*\n/, '').trim()
  warn.value = ''
}
function scanned(value: string) {
  if (form.value === 'open') {
    body.value = value
    void submit()
  } else if (form.value === 'back') {
    body.value = value
  } else if (form.value === 'manifest') {
    body.value += (body.value ? '\n' : '') + value + ',,'
  }
}
async function submit() {
  if (busy.value) return
  busy.value = true
  warn.value = ''
  const action = form.value
  try {
    const items =
      action === 'manifest'
        ? body.value
            .trim()
            .split(/\r?\n/)
            .map((line) => {
              const row = line.split(/[,，\t]/).map((v) => v.trim())
              if (![3, 4].includes(row.length) || row.slice(0, 3).some((v) => !v))
                throw Error('每行填写运单号、快递公司、学生账号，用英文逗号分隔')
              return {
                tracking: row[0],
                carrier: row[1],
                username: row[2],
                size: (row[3] || '').toUpperCase(),
              }
            })
        : []
    const result = await api<{ id: number }>('/network', 'POST', {
      action,
      site: action === 'ticket' ? ticketSite.value : site.value,
      parcel: action === 'ticket' ? parcel.value : 0,
      window: period.value,
      id: target.value,
      kind: kind.value,
      rating: rating.value,
      capacity: capacity.value,
      body: action === 'manifest' ? '' : body.value,
      name: name.value,
      username: username.value,
      password: password.value,
      dest: dest.value,
      items,
    })
    password.value = ''
    form.value = ''
    if (action === 'dispatch') {
      notify(
        '已派出 ' +
          result.id +
          ' 件，剩余 ' +
          Math.max(0, (info.value?.waiting || 0) - result.id) +
          ' 件待接单',
      )
    } else notify(action === 'open' ? '模拟柜门已开启' : '操作成功')
    const previous = key.value
    if (action === 'site') site.value = result.id
    if (['delivery', 'transfer', 'locker'].includes(action)) tab.value = action as Tab
    if (action === 'receive') tab.value = 'stock'
    if (action === 'manifest') locate('')
    if (action === 'ticket') {
      if (site.value) site.value = ticketSite.value
      tab.value = 'tickets'
      locate('')
    }
    await Promise.all([previous === key.value ? load() : undefined, refresh()])
  } catch (e) {
    warn.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <div class="network">
    <div class="page-heading">
      <h1>{{ driver ? '配送工作台' : courier ? '快递员工作台' : '站点服务' }}</h1>
      <div class="actions" v-if="admin">
        <button class="btn" @click="open('site', '新增站点')"><Plus :size="16" />新增站点</button>
        <button class="btn primary" @click="open('staff', '创建员工账号')">创建员工</button>
      </div>
      <button v-if="student" class="btn primary" @click="openTicket()"><Plus :size="16" />新建工单</button>
    </div>
    <p v-if="error" class="error">{{ error }} <button @click="load" class="link">重试</button></p>
    <p v-if="!tabs.length" class="empty card">此账号暂未开通站点操作权限，请联系超级管理员。</p>
    <div v-else-if="!info && !error" class="loading-panel"></div>
    <template v-if="info && current && tabs.length">
      <section class="scene card">
        <div class="backdrop" aria-hidden="true">
          <i /><i /><i />
          <img :src="illustration" alt="" />
        </div>
        <div class="identity">
          <small
            ><MapPin :size="15" />{{ roles[user.role] }} ·
            {{ student ? '我的校园服务' : admin ? '站点管理' : current.campus }}</small
          >
          <select v-if="admin || student" aria-label="当前站点" v-model.number="site">
            <option v-if="student" :value="0">全部站点</option>
            <option v-for="s in info.sites" :key="s.id" :value="s.id">{{ siteName(s.id) }}</option>
          </select>
          <h2 v-else>{{ current.name }}</h2>
          <p>
            <template v-if="manager && can('manage_stock')"
              >在库 <b>{{ current.used }}</b> / {{ current.capacity }} 件<span class="divider"
            /></template>
            <template v-if="student"
              >待取 <b>{{ info.counts.stock || 0 }}</b> 件<span class="divider"
            /></template>
            进行中 <b>{{ todo }}</b> 项
          </p>
          <div class="actions" v-if="manager">
            <button
              v-if="can('manage_stock')"
              @click="open('pickup', '站点核验取件', 0, siteName(site))"
              class="link"
            >
              核验取件 <ChevronRight :size="16" />
            </button>
            <button v-if="can('manage_stock')" @click="scanGroup = true" class="link">
              合并核验 <ScanLine :size="16" />
            </button>
            <button @click="go('team', 'site:' + site)" class="link">
              排班绩效 <ArrowUpRight :size="15" />
            </button>
            <button v-if="admin" @click="go('system')" class="link">
              系统中心 <ArrowUpRight :size="15" />
            </button>
          </div>
          <button v-else-if="student" class="link" @click="tab = 'tickets'">
            查看我的工单 <ChevronRight :size="16" />
          </button>
          <button v-else class="link" @click="go('team')">我的班次 <ChevronRight :size="16" /></button>
        </div>
      </section>
      <div class="switch" v-if="tabs.length > 1" role="group" aria-label="服务栏目">
        <button v-for="key in tabs" :key="key" :aria-pressed="key === tab" @click="tab = key">
          <component :is="menus[key][1]" :size="17" />{{ menus[key][0] }}
          <small aria-hidden="true" class="count" v-if="pending(key)">{{ pending(key) }}</small>
        </button>
      </div>
      <section class="card work">
        <header>
          <h2>{{ menus[tab][0] }}</h2>
          <label class="search"
            ><Search :size="16" /><input
              type="search"
              :placeholder="hints[tab]"
              :aria-label="hints[tab]"
              v-model="search"
              maxlength="100"
          /></label>
          <button v-if="tab === 'manifest'" class="btn primary" @click="open('manifest', '批量到站登记')">
            <Plus :size="15" />批量交接
          </button>
          <button v-if="tab === 'tickets' && student" class="link" @click="openTicket()">提交工单</button>
          <button
            v-if="tab === 'delivery' && manager && contentKey === key"
            class="btn primary"
            :disabled="!info.waiting"
            @click="open('dispatch', '智能派单', 0, siteName(site) + ' · ' + info.waiting + ' 件待接单')"
          >
            <Sparkles :size="15" />智能派单
          </button>
          <button
            v-else-if="['delivery', 'locker', 'transfer'].includes(tab) && tabs.includes('stock')"
            class="link"
            @click="tab = 'stock'"
          >
            查看在库包裹 <ChevronRight :size="16" />
          </button>
        </header>
        <ListSkeleton v-if="contentKey !== key && !error" label="正在更新服务记录" />
        <template v-else-if="contentKey === key">
          <template v-if="tab === 'stock'">
            <article v-for="p in info.packages" :key="p.id">
              <div class="symbol"><Package :size="21" /></div>
              <div class="grow">
                <b>{{ p.tracking }}</b>
                <p>{{ p.carrier }}　{{ siteName(p.site) }}　{{ p.shelf }}</p>
              </div>
              <div class="actions">
                <button class="link" @click="open('trace', '包裹详情', p.id, p.tracking)">轨迹</button>
                <button class="link" v-if="student" @click="openTicket(p.id, p.site)">提交工单</button>
                <button
                  v-if="p.service && can('manage_jobs')"
                  class="service"
                  :aria-label="'查看' + menus[p.service][0] + ' ' + p.tracking"
                  @click="openJob(p)"
                >
                  {{ menus[p.service][0] }}<ChevronRight :size="14" />
                </button>
                <span v-else-if="p.blocked" class="badge">{{ p.service ? '服务处理中' : '异常冻结' }}</span>
                <template v-else-if="manager && can('manage_jobs')">
                  <button class="btn small" @click="open('transfer', '跨站调拨', p.id, p.tracking)">
                    调拨
                  </button>
                  <button class="btn small" @click="open('locker', '分配智能柜', p.id, p.tracking)">
                    存柜
                  </button>
                </template>
                <button
                  v-else-if="student"
                  class="btn small primary"
                  @click="open('delivery', '申请上门配送', p.id, p.tracking)"
                >
                  送到宿舍
                </button>
              </div>
            </article>
            <p v-if="!info.packages.length" class="empty">没有符合条件的在库包裹</p>
          </template>
          <template v-else-if="tab === 'manifest'">
            <article v-for="m in info.manifests" :key="m.id">
              <div class="grow">
                <b>交接单 #{{ m.id }} · {{ m.items.length }} 件</b>
                <p>{{ m.name }}　{{ dateTime(m.at) }}　{{ stage[m.stage] }}</p>
                <details>
                  <summary>查看清单</summary>
                  <p v-for="e in m.items" :key="e.tracking">
                    {{ e.tracking }} · {{ e.carrier }} · {{ e.username }} {{ e.size || '' }}
                  </p>
                </details>
                <p>{{ m.result }}</p>
              </div>
              <div class="actions" v-if="manager && m.stage === 'sent'">
                <button class="btn small" @click="open('reject', '退回交接单', m.id)">退回</button
                ><button
                  class="btn primary small"
                  @click="
                    open(
                      'receive',
                      '确认到站入库',
                      m.id,
                      '将为这批 ' + m.items.length + ' 件包裹自动分配货位。',
                    )
                  "
                >
                  确认入库
                </button>
              </div>
            </article>
            <p v-if="!info.manifests.length" class="empty">
              当前站点还没有交接单。登记运单后，由站点管理员核对入库。
            </p>
          </template>
          <template v-else-if="tab === 'tickets'">
            <article v-for="t in info.tickets" :key="t.id" class="ticket">
              <div class="grow">
                <b>#{{ t.id }} · {{ t.kind }}</b>
                <span class="status" :data-state="t.stage">{{ stage[t.stage] }}</span>
                <p>{{ siteName(t.site) }} · {{ t.name }} · {{ dateTime(t.updated) }}</p>
                <div v-if="t.parcel" class="case-link">
                  <button
                    class="link"
                    :disabled="!t.sameSite && !admin && !student"
                    @click="open('trace', '包裹详情', t.parcel, t.tracking || '')"
                  >
                    <Link2 :size="16" />{{ t.tracking }}
                  </button>
                  <span v-if="t.incident"
                    >异常 #{{ t.incident }} · {{ t.caseStage === 'resolved' ? '已结案' : '处理中' }}</span
                  >
                  <span v-if="t.frozen && t.status === 'stored'" class="attention">已冻结取件</span>
                  <span v-else-if="t.service && t.stage !== 'done'">请先结束在办服务</span>
                  <span v-else-if="!t.sameSite">包裹已调往其他站点</span>
                </div>
                <div class="body">{{ t.body }}</div>
                <div v-if="t.reply" class="reply">{{ t.reply }}</div>
              </div>
              <div v-if="manager && t.stage !== 'done'" class="actions">
                <button class="btn small" @click="open('reply', '更新进度', t.id)">回复</button>
                <button
                  v-if="t.incident"
                  class="btn primary small"
                  @click="open('conclude', '异常结案', t.id, t.tracking || '')"
                >
                  异常结案
                </button>
                <template v-else>
                  <button
                    v-if="t.parcel && t.sameSite && t.status !== 'closed' && !t.frozen && !t.service"
                    class="btn small"
                    @click="open('escalate', '转为异常', t.id, t.tracking || '')"
                  >
                    转为异常
                  </button>
                  <button class="btn primary small" @click="open('resolve', '办结工单', t.id)">办结</button>
                </template>
              </div>
              <button
                v-else-if="student && t.stage === 'done' && !t.rating"
                class="btn small"
                @click="open('rate', '满意度评价', t.id)"
              >
                评价
              </button>
              <div v-else-if="t.rating" class="actions">
                <Star fill="#ffad23" color="#ffad23" :size="18" />{{ t.rating }} 分
              </div>
            </article>
            <p v-if="!info.tickets.length" class="empty">暂无工单</p>
          </template>
          <template v-else>
            <template v-if="tab === 'locker' && manager">
              <p>本站共 12 个模拟柜门。选择已锁柜的柜门，向收件人出示二维码。</p>
              <LockerStage :jobs="info.doors || []" :site="site" @select="qr" />
            </template>
            <template v-if="tab === 'locker' && student && opened">
              <p>{{ siteName(opened.site) }} · {{ opened.door }} 号模拟柜门已开启，取件后请关门签收。</p>
              <LockerStage
                :jobs="info.jobs.filter((j) => j.site === opened?.site && !j.finished)"
                :site="opened.site"
                :opened="opened.door"
              />
            </template>
            <template v-if="tab === 'delivery'">
              <div v-if="manager && info.waiting" class="waiting">
                <CalendarClock :size="16" />本站有
                {{ info.waiting }} 件待接单，智能派单会优先合并同一时段、同一楼栋的任务。
              </div>
              <DeliveryPlan
                v-if="info.route?.length"
                :site="site"
                :info="info"
                @change="routeDriver = $event"
                @locate="locate"
              />
            </template>
            <article v-for="j in info.jobs" :key="j.id">
              <div class="symbol"><component :is="menus[j.kind][1]" :size="20" /></div>
              <div class="grow">
                <b>{{ j.tracking }}</b>
                <span class="status" :data-state="j.stage">{{ stage[j.stage] }}</span>
                <p>
                  {{ siteName(j.site) }} {{ j.dest ? ' → ' + siteName(j.dest) : '' }}
                  {{ j.door ? ' · ' + j.door + ' 号柜' : '' }}　{{ dateTime(j.at) }}
                </p>
                <template v-if="j.kind === 'delivery'">
                  <p class="slot">
                    <CalendarClock :size="14" />{{ j.window
                    }}<span v-if="j.courier"> · {{ j.courier }}</span>
                  </p>
                  <p>
                    {{ j.address || '接单后显示宿舍地址'
                    }}{{ driver && j.shelf && !j.finished ? '　取货位 ' + j.shelf : '' }}
                  </p>
                  <p v-if="j.reason && !j.finished" class="attention">
                    <CircleAlert :size="14" />{{ j.reason }}
                  </p>
                  <p v-if="j.stage === 'rebook'">已更新地址和时段，原站核验后重新派单。</p>
                  <p v-if="j.stage === 'returning'">退回原站后，学生可使用新取件码自取。</p>
                  <p v-if="j.rating" class="slot">
                    <Star fill="#ffad23" color="#ffad23" :size="14" />{{ j.rating }} 分
                  </p>
                </template>
              </div>
              <div class="actions" v-if="!j.finished">
                <button v-if="j.kind !== 'locker' && allowed('campus')" class="link" @click="showTrip(j)">
                  <MapPin :size="15" />地图查看
                </button>
                <button
                  v-if="
                    (manager && j.site === site && ['waiting', 'locked', 'moving'].includes(j.stage)) ||
                    (student && j.stage === 'waiting')
                  "
                  class="link"
                  @click="
                    open(
                      'cancel',
                      '确认撤回服务',
                      j.id,
                      '请确认包裹仍在原货位或已放回。撤回后会重新生成取件码。',
                    )
                  "
                >
                  撤回
                </button>
                <button
                  class="btn primary small"
                  v-if="j.stage === 'moving' && manager && j.dest === site"
                  @click="open('confirm', '确认调拨到站', j.id, j.tracking)"
                >
                  接收入库
                </button>
                <button
                  class="btn small"
                  v-if="
                    manager &&
                    j.kind === 'delivery' &&
                    ['onway', 'arrived', 'returning', 'failed', 'rebook'].includes(j.stage)
                  "
                  @click="
                    open(
                      'back',
                      '确认退回站点',
                      j.id,
                      j.stage === 'rebook'
                        ? '核验回站后，将按新时段重新排队。'
                        : '核验回站后，将结束配送并生成新取件码。',
                    )
                  "
                >
                  确认退回
                </button>
                <button
                  class="btn primary small"
                  v-if="j.stage === 'waiting' && driver"
                  @click="open('accept', '接取配送单', j.id, j.tracking + ' · ' + j.window)"
                >
                  接单
                </button>
                <button
                  class="btn primary small"
                  v-if="j.stage === 'failed' && driver"
                  @click="open('retry', '重新配送', j.id, j.address)"
                >
                  重试配送
                </button>
                <template v-if="j.stage === 'onway' && driver">
                  <button class="btn small" @click="open('fail', '登记配送异常', j.id, j.tracking)">
                    配送异常
                  </button>
                  <button class="btn primary small" @click="open('arrive', '确认已送达', j.id, j.address)">
                    标记送达
                  </button>
                </template>
                <template v-if="student">
                  <button
                    v-if="['waiting', 'failed'].includes(j.stage)"
                    class="btn small"
                    @click="open('reschedule', '改约配送', j.id, j.tracking)"
                  >
                    改约配送
                  </button>
                  <button
                    v-if="['onway', 'arrived', 'failed'].includes(j.stage)"
                    class="btn small"
                    @click="
                      open(
                        'refuse',
                        '确认回站自取',
                        j.id,
                        '包裹将退回原站。请等待站点核验后，再凭新取件码领取。',
                      )
                    "
                  >
                    {{ j.stage === 'failed' ? '回站自取' : '拒收退站' }}
                  </button>
                  <button
                    class="btn primary small"
                    v-if="j.stage === 'arrived'"
                    @click="open('sign', '确认本人已收到包裹', j.id, j.tracking)"
                  >
                    确认签收
                  </button>
                  <button
                    class="btn primary small"
                    v-if="j.stage === 'locked'"
                    @click="open('open', '扫描柜门码', j.id, j.tracking)"
                  >
                    <ScanLine :size="16" />扫码开柜
                  </button>
                  <button
                    class="btn primary small"
                    v-if="j.stage === 'opened'"
                    @click="open('collect', '确认已取出包裹', j.id, j.tracking)"
                  >
                    关门签收
                  </button>
                </template>
              </div>
              <div v-else-if="student || admin || (manager && j.kind !== 'transfer')" class="actions">
                <button class="link" @click="open('trace', '包裹详情', j.parcel, j.tracking)">轨迹</button>
                <button
                  v-if="student && j.kind === 'delivery' && j.stage === 'done' && !j.rating"
                  class="btn small"
                  @click="open('score', '评价配送', j.id, j.tracking)"
                >
                  评价配送
                </button>
              </div>
              <CheckCircle2 v-else :size="18" class="muted" />
            </article>
            <p v-if="!info.jobs.length && (q || !(tab === 'locker' && manager))" class="empty">
              {{ q ? '没有匹配的记录' : '暂无' + menus[tab][0] + '记录' }}
            </p>
          </template>
          <Pager v-if="info.total > size" v-model="page" :size="size" :total="info.total" />
        </template>
      </section>
    </template>
  </div>
  <GroupVerify
    v-if="scanGroup"
    :site="site"
    @close="scanGroup = false"
    @success="
      () => {
        scanGroup = false
        synchronize()
      }
    "
  />
  <Modal v-if="form" :title="title" @close="!busy && (form = '')">
    <form id="job" class="fields" @submit.prevent="submit">
      <b v-if="detail">{{ detail }}</b>
      <template v-if="form === 'site'">
        <label>校区<input v-model.trim="body" required placeholder="例如 西区" /></label>
        <label>站点名称<input v-model.trim="name" required placeholder="例如 同大驿站" /></label>
        <label>货位数<input v-model.number="capacity" type="number" min="1" max="5000" required /></label>
      </template>
      <template v-if="form === 'staff'">
        <p>{{ siteName(site) }}</p>
        <label
          >岗位<select v-model="kind">
            <option v-for="role in ['manager', 'courier', 'driver'] as const" :key="role" :value="role">
              {{ roles[role] }}
            </option>
          </select></label
        >
        <label>员工姓名<input required v-model="name" minlength="2" /></label>
        <label>登录账号<input v-model="username" required minlength="3" autocomplete="off" /></label>
        <label
          >初始密码<input
            type="password"
            v-model="password"
            autocomplete="new-password"
            required
            minlength="8"
            placeholder="至少八位，首次登录后请修改"
        /></label>
      </template>
      <template v-if="form === 'manifest'">
        <p>{{ siteName(site) }} · 每批最多 50 件，提交后等待站点确认。</p>
        <label>导入 CSV<input type="file" accept=".csv,.txt" @change="importRows" /></label>
        <Scanner @result="scanned" />
        <label
          >每行填写运单号,快递公司,学生账号，第四列可选尺寸 S / M / L<textarea
            v-model="body"
            required
            rows="6"
            placeholder="SF202612001,顺丰速运,student,M"
          ></textarea>
        </label>
      </template>
      <label v-if="form === 'transfer'"
        >接收站点<select v-model="dest" required>
          <option v-for="s in info?.sites.filter((s) => s.id !== site)" :key="s.id" :value="s.id">
            {{ siteName(s.id) }}
          </option>
        </select>
        <p v-if="!dest">暂无其他站点，请先由超级管理员新增站点。</p></label
      >
      <template v-if="form === 'delivery' || form === 'reschedule'">
        <label
          >宿舍楼及房间号<input
            v-model="body"
            required
            minlength="3"
            maxlength="80"
            placeholder="例如 同大公寓 3 栋 412"
        /></label>
        <label
          >配送时段<select v-model="period">
            <option v-for="time in info?.windows" :value="time" :key="time">{{ time }}</option>
          </select></label
        >
        <p class="muted">可选未来七天的时段。提交后暂停普通取件，接单前可改约或撤回。</p>
      </template>
      <template v-if="form === 'dispatch'">
        <p>优先把同楼、同时段的任务交给同一人，再按在途件数分配，每人最多 12 件。</p>
        <p class="muted">
          仅派给本站有配送权限的员工。有排班时按班次匹配，尚未设置排班时从全部可用配送员中选择。每次最多派出
          80 件，不受搜索条件影响。
        </p>
      </template>
      <template v-if="form === 'fail'">
        <label
          >未送达原因<select v-model="kind">
            <option v-for="r in reasons" :key="r">{{ r }}</option>
          </select></label
        >
        <p class="muted">
          {{
            kind === '收件人拒收'
              ? '请将包裹退回原站，交由站点核验。'
              : '登记后可重试配送，收件人也能改约或转为自取。'
          }}
        </p>
      </template>
      <template v-if="form === 'back'">
        <Scanner @result="scanned" />
        <label
          >实物运单号<input
            required
            v-model.trim="body"
            placeholder="扫描或输入包裹上的完整运单号"
            autocomplete="off"
        /></label>
      </template>
      <label v-if="form === 'pickup'"
        >本人出示的六位取件码<input required inputmode="numeric" v-model="body" pattern="[0-9]{6}"
      /></label>
      <p v-if="form === 'locker'">自动分配本站空闲柜门，保留原货位直到取件。此操作仅模拟存柜。</p>
      <template v-if="form === 'qr'"
        ><img v-if="image" :src="image" alt="柜门二维码" /><a
          v-if="image"
          class="link"
          :href="image"
          download="栖递柜门码.png"
          >保存柜门码</a
        ></template
      >
      <template v-if="form === 'open'"
        ><p>扫描管理员展示的柜门码，或上传二维码图片。</p>
        <Scanner @result="scanned"
      /></template>
      <template v-if="form === 'ticket'">
        <label
          >所属站点<select v-model="ticketSite" @change="parcel = 0">
            <option v-for="s in info?.sites" :value="s.id" :key="s.id">{{ siteName(s.id) }}</option>
          </select></label
        >
        <label
          >关联包裹<select v-model="parcel">
            <option :value="0">不关联包裹</option>
            <option v-for="p in ownParcels" :key="p.id" :value="p.id">
              {{ p.tracking }} · {{ p.carrier }}
            </option>
          </select></label
        >
        <label
          >工单类型<select v-model="kind">
            <option>服务咨询</option>
            <option>投诉</option>
            <option>丢件申诉</option>
          </select></label
        >
      </template>
      <p v-if="form === 'escalate'" class="muted">
        将同步登记异常并通知收件人。在库包裹会暂停取件，预约与代取凭证同时失效。
      </p>
      <template v-if="form === 'conclude'">
        <label
          >处理结果<select v-model="kind">
            <option>恢复正常</option>
            <template v-if="ticket?.status !== 'picked'"
              ><option>退回快递</option>
              <option>确认丢失</option></template
            >
          </select></label
        >
        <p class="muted">
          {{
            kind === '恢复正常'
              ? '解除冻结，同步办结工单和异常。'
              : '包裹将异常出库，取件码失效，同步办结工单和异常。'
          }}
        </p>
      </template>
      <label v-if="['ticket', 'reject', 'reply', 'resolve', 'escalate', 'conclude'].includes(form)"
        >{{ form === 'ticket' ? '问题描述' : form === 'reject' ? '退回原因' : '处理说明'
        }}<textarea
          v-model="body"
          rows="4"
          required
          :minlength="form === 'ticket' ? 3 : 2"
          :maxlength="form === 'reject' ? 100 : ['escalate', 'conclude'].includes(form) ? 400 : 500"
        ></textarea>
      </label>
      <div class="stars" v-if="['rate', 'score'].includes(form)">
        <button
          v-for="n in 5"
          :key="n"
          type="button"
          :aria-label="n + ' 分'"
          :aria-pressed="n === rating"
          @click="rating = n"
        >
          <Star color="#ffae1a" :fill="n <= rating ? '#ffae1a' : 'none'" />
        </button>
      </div>
      <Timeline v-if="form === 'trace'" :id="target" />
      <p v-if="warn" role="alert" class="error">{{ warn }}</p>
    </form>
    <template #footer v-if="!['qr', 'trace', 'open'].includes(form)">
      <button class="btn" :disabled="busy" @click="form = ''">取消</button>
      <button
        class="btn primary"
        form="job"
        type="submit"
        :disabled="busy || (form === 'transfer' && !dest)"
      >
        {{ busy ? '提交中…' : '确认' }}
      </button>
    </template>
  </Modal>
</template>
<style scoped>
.network {
  max-width: 1140px;
  margin: auto;
}
.page-heading,
.actions,
.switch,
.switch button,
article,
header,
.scene small,
.stars,
.search,
.service,
.slot,
.attention,
.waiting,
.case-link {
  display: flex;
  align-items: center;
  gap: 10px;
}
.page-heading,
.actions,
header,
article,
.case-link,
.switch,
.slot {
  flex-wrap: wrap;
}
.page-heading {
  justify-content: space-between;
}
.scene {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--paper) 68%, transparent);
  background:
    radial-gradient(ellipse at 74% 113%, light-dark(#a9ccfc, #245788), transparent 58%),
    radial-gradient(circle at 94% 10%, light-dark(#deeeff, #213662), transparent 53%),
    linear-gradient(116deg, light-dark(#fff, #171c28), light-dark(#e2effe, #192f50));
  padding: clamp(24px, 3.3vw, 46px);
  border-radius: clamp(24px, 3vw, 34px);
}
.backdrop {
  position: absolute;
  right: 3%;
  top: 0;
  z-index: -1;
  height: 100%;
  width: 52%;
  display: grid;
  place-items: center;
}
.backdrop i {
  position: absolute;
  width: 60%;
  aspect-ratio: 1;
  border: 1px solid light-dark(#ffffffa6, #bddaff25);
  border-radius: 50%;
  background: linear-gradient(168deg, light-dark(#ffffff52, #b3d9ff07), transparent 68%);
}
.backdrop i:nth-child(2) {
  width: 83%;
}
.backdrop i:nth-child(3) {
  width: 108%;
}
.scene img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  animation: float-in 0.72s var(--ease-out);
}
@keyframes float-in {
  from {
    transform: translateY(12px) scale(0.98);
    opacity: 0;
  }
}
.scene small,
.scene p {
  font-size: 14px;
  color: var(--subtle);
}
.scene small {
  gap: 6px;
  font-weight: 500;
}
.scene select,
.scene h2 {
  display: block;
  font-size: clamp(23px, 2.6vw, 37px);
  font-weight: 650;
  letter-spacing: -0.032em;
  line-height: 1.32;
  margin: 11px 0 6px;
  max-width: 48%;
  height: auto;
  padding: 0;
  color: var(--ink);
  background: transparent;
  border: 0;
  border-radius: 0;
}
.scene select {
  cursor: pointer;
  text-overflow: ellipsis;
}
.scene .actions {
  gap: 22px;
}
.scene .link {
  margin-top: 19px;
  font-weight: 500;
}
.scene b {
  color: var(--ink);
  font-size: 16px;
}
.divider {
  display: inline-block;
  height: 11px;
  width: 1px;
  background: var(--stroke);
  margin: 0 14px;
}
.switch {
  margin: 22px 0;
  gap: 6px;
}
.switch button {
  padding: 10px clamp(10px, 1.15vw, 19px);
  gap: 7px;
  color: var(--subtle);
  font-weight: 510;
  border-radius: 24px;
}
.switch button:hover {
  background: var(--paper);
}
.switch button[aria-pressed='true'] {
  background: var(--ink);
  color: var(--paper);
  box-shadow: 0 4px 12px #0001;
}
.scene + .work {
  margin-top: 20px;
}
.count {
  font-size: 11px;
  border-radius: 22px;
  background-color: color-mix(in srgb, currentColor 14%, transparent);
  min-width: 18px;
  padding: 1px 5px;
}
.work {
  padding: 6px clamp(18px, 2.3vw, 32px) 10px;
  border-radius: 26px;
}
header {
  padding: 17px 0;
}
h2 {
  font-size: 19px;
  margin-right: auto;
}
.search {
  position: relative;
  gap: 0;
  width: min(100%, 258px);
  color: var(--muted);
}
.search svg {
  position: absolute;
  left: 14px;
}
.search input {
  font-size: 13px;
  border-radius: 26px;
  padding-left: 38px;
  background: var(--tint);
  border-color: transparent;
}
.search input:focus {
  border-color: var(--brand);
}
article {
  border-top: 1px solid var(--line);
  padding: 18px 0;
  gap: 14px;
}
.symbol {
  background: linear-gradient(146deg, var(--soft), var(--tint));
  color: var(--accent);
  padding: 13px;
  border-radius: 16px;
}
.grow {
  flex: 1 1 220px;
  min-width: 0;
  overflow-wrap: anywhere;
}
.grow b {
  font-size: 16px;
  font-weight: 600;
  letter-spacing: -0.012em;
}
.work p,
details,
.status {
  font-size: 13px;
  color: var(--muted);
  margin-top: 4px;
}
.status,
.service {
  display: inline-flex;
  align-items: center;
  background: var(--soft);
  color: var(--accent);
  border-radius: 99px;
  line-height: 1.55;
  padding: 4px 10px;
  gap: 4px;
  font-weight: 500;
  font-size: 12px;
}
.status {
  margin: 0 0 0 6px;
  padding: 3px 9px;
  vertical-align: 2px;
}
.status[data-state='done'] {
  color: var(--green);
  background: color-mix(in srgb, var(--green) 10%, transparent);
}
.status:is([data-state='failed'], [data-state='returning'], [data-state='rebook']) {
  color: light-dark(#a35202, #ffbd6c);
  background: color-mix(in srgb, currentColor 11%, transparent);
}
.status:is([data-state='cancelled'], [data-state='returned']) {
  color: var(--muted);
  background: var(--tint);
}
summary {
  color: var(--accent);
  cursor: pointer;
}
.work .slot,
.attention,
.case-link {
  gap: 6px;
  color: var(--subtle);
}
.work .attention {
  color: light-dark(#a35202, #ffbd6c);
}
.case-link {
  gap: 9px;
  margin-top: 9px;
  font-size: 13px;
}
.waiting {
  color: var(--subtle);
  padding: 6px 0 16px;
  font-size: 13px;
}
.reply,
.body {
  margin-top: 10px;
  white-space: pre-line;
}
.reply {
  background: var(--tint);
  padding: 12px 15px;
  border-radius: 14px;
  color: var(--subtle);
  line-height: 1.75;
}
.fields {
  display: grid;
  gap: 16px;
  overflow-wrap: anywhere;
}
.fields label {
  display: grid;
  gap: 6px;
  font-size: 13px;
}
.fields select,
.fields input {
  width: 100%;
  max-width: 100%;
}
.fields input[type='file'] {
  height: auto;
  padding: 10px;
}
.fields img {
  width: min(240px, 100%);
  margin: auto;
  border-radius: 18px;
}
.stars,
.fields a {
  justify-content: center;
}
.stars button {
  padding: 5px;
}
:global(html[data-density='compact'] .network .scene) {
  padding-block: 19px;
}
:global(html[data-density='compact'] .network article) {
  padding-block: 11px;
}
@media (max-width: 850px) {
  .switch {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 5px;
    margin: 14px 0;
  }
  .switch button {
    font-size: 13px;
    justify-content: center;
    padding: 10px 1px;
    gap: 5px;
  }
  .scene {
    padding: 23px;
  }
  .backdrop {
    right: -3%;
    width: 50%;
  }
  .scene select,
  .scene h2 {
    max-width: 57%;
    font-size: 22px;
  }
  .scene small,
  .scene p,
  .scene .link {
    font-size: 12px;
  }
  .scene .actions {
    gap: 12px;
  }
  .actions {
    gap: 8px;
  }
  .work article .actions {
    margin-left: auto;
  }
  .symbol {
    display: none;
  }
}
@media (max-width: 610px) {
  .network .switch button {
    font-size: 12px;
    gap: 4px;
  }
  .switch button svg {
    display: none;
  }
  .switch:has(:nth-child(5):last-child) {
    grid-template-columns: repeat(6, 1fr);
  }
  .switch:has(:nth-child(5):last-child) button {
    grid-column: span 2;
  }
  .switch:has(:nth-child(5):last-child) button:nth-child(4) {
    grid-column: 2 / span 2;
  }
  .scene {
    padding: 21px 17px;
  }
  .scene .link {
    margin-top: 10px;
  }
  .backdrop {
    right: -5%;
    width: 49%;
    height: 70%;
  }
  .scene small,
  .scene p {
    font-size: 12px;
  }
  .scene b {
    font-size: 13px;
  }
  .scene select,
  .scene h2 {
    font-size: 19px;
    max-width: 65%;
    margin: 9px 0;
  }
  .scene .divider {
    margin: 0 7px;
  }
  .page-heading .btn {
    padding-inline: 11px;
  }
  .page-heading h1 {
    font-size: 23px;
  }
  .search {
    width: 60%;
  }
  .search input {
    font-size: 12px;
    padding-left: 32px;
  }
  .search svg {
    left: 10px;
  }
  header:has(button) .search {
    order: 3;
    width: 100%;
  }
  .grow {
    flex-basis: 100%;
  }
  .grow b {
    font-size: 15px;
  }
  .work .actions {
    gap: 11px;
  }
  .work article {
    gap: 11px;
  }
  .work :deep(.pager) {
    padding-inline: 0;
  }
}
@media (max-width: 395px) {
  .switch button {
    white-space: nowrap;
  }
  .switch .count {
    font-size: 10px;
    padding-inline: 3px;
  }
  .scene select {
    font-size: 17px;
  }
}
</style>
