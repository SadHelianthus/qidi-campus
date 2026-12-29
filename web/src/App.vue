<script setup lang="ts">
import { nextTick, defineAsyncComponent, ref, computed, watch, onMounted, onUnmounted } from 'vue'
import {
  Map,
  MapPinned,
  Waypoints,
  MapPlus,
  PanelsTopLeft as ControlRoom,
  ChartSpline,
  CalendarDays,
  WifiOff,
  CalendarClock,
  ScanText,
  Boxes,
  MonitorDot,
  ScanBarcode,
  PackageX,
  FileClock,
  Sparkles,
  PanelsTopLeft,
  LayoutDashboard,
  Package,
  Truck,
  ChartNoAxesCombined,
  UsersRound,
  Megaphone,
  Settings,
  PanelLeft,
  Search,
  Bell,
  ChevronDown,
  CircleHelp,
  X,
  LogOut,
  Repeat2,
  CircleCheck,
  CircleAlert,
  Store,
  Menu,
  ArrowUpRight,
  Mails,
  ChevronRight,
} from '@lucide/vue'
import {
  state,
  roles,
  allowed,
  offline,
  api,
  staff,
  start,
  demoLogin,
  logout,
  unread,
  refresh,
  pollMessages,
  feedOnline,
  go,
  fromHash,
  notify,
  type Page,
} from './store'
import { useStudentActivity } from './studentActivity'
import PickupIsland from './PickupIsland.vue'
import { Download, Expand, Shrink, Share, SquarePlus } from '@lucide/vue'
import {
  listenDisplay,
  installApp,
  installDialog,
  fullscreen,
  immersive,
  toggleScreen,
  standalone,
  handheld,
} from './appDisplay'
import { useGlassBar } from './glassBar'
import { sidebar } from './theme'
import { focusMode } from './studio'
import ViewFailure from './ViewFailure.vue'
import ViewSkeleton from './ViewSkeleton.vue'
import ThemeSwitch from './ThemeSwitch.vue'
import Dashboard from './Dashboard.vue'
import Warehouse from './Warehouse.vue'
import Parcels from './Parcels.vue'
import Orders from './Orders.vue'
import Reports from './Reports.vue'
import Users from './Users.vue'
import Notices from './Notices.vue'
import Profile from './Profile.vue'
import Login from './Login.vue'
import Inbox from './Inbox.vue'
import Finder from './Finder.vue'
import Modal from './Modal.vue'

import ParcelDialog from './ParcelDialog.vue'
import { panel, showParcel } from './parcels'

function lazyView(loader: () => Promise<{ default: import('vue').Component }>) {
  return defineAsyncComponent({
    loader,
    delay: 140,
    loadingComponent: ViewSkeleton,
    errorComponent: ViewFailure,
    timeout: 20000,
    onError(error, retry, fail, attempts) {
      if (navigator.onLine && attempts === 1 && /fetch|import|load|chunk/i.test(error.message))
        window.setTimeout(retry, 500)
      else fail()
    },
  })
}
const stopDisplay = listenDisplay()
onUnmounted(stopDisplay)
useStudentActivity()
const views = {
  mapedit: lazyView(() => import('./MapEditor.vue')),
  command: lazyView(() => import('./CommandCenter.vue')),
  lab: lazyView(() => import('./DispatchLab.vue')),
  walk: lazyView(() => import('./PickupWalk.vue')),
  campus: lazyView(() => import('./Campus.vue')),
  insights: lazyView(() => import('./Insights.vue')),
  team: lazyView(() => import('./Team.vue')),
  network: lazyView(() => import('./Network.vue')),
  system: lazyView(() => import('./System.vue')),
  queue: lazyView(() => import('./Queue.vue')),
  ocr: lazyView(() => import('./Waybill.vue')),
  warehouse: Warehouse,
  board: lazyView(() => import('./Board.vue')),
  intake: lazyView(() => import('./Intake.vue')),
  issues: lazyView(() => import('./Issues.vue')),
  audit: lazyView(() => import('./Audit.vue')),
  assistant: lazyView(() => import('./Assistant.vue')),
  home: Dashboard,
  parcels: Parcels,
  orders: Orders,
  stats: Reports,
  users: Users,
  notices: Notices,
  profile: Profile,
  messages: Inbox,
}
const links = computed(() => ({
  command: { icon: ControlRoom, text: '指挥中心' },
  mapedit: { icon: MapPlus, text: '地图编辑' },
  lab: { icon: Waypoints, text: '调度实验室' },
  walk: { icon: MapPinned, text: '取件导航' },
  campus: { icon: Map, text: '校园全景' },
  insights: { icon: ChartSpline, text: '运营洞察' },
  team: {
    icon: CalendarDays,
    text: state.admin || state.user.role === 'manager' ? '排班绩效' : '我的班次',
  },
  network: { icon: Store, text: '站点服务' },
  system: { icon: MonitorDot, text: '系统中心' },
  queue: {
    icon: CalendarClock,
    text: state.admin || state.user.role === 'manager' ? '预约叫号' : '预约取件',
  },
  ocr: { icon: ScanText, text: '面单识别' },
  warehouse: { icon: Boxes, text: '智能仓库' },
  board: { icon: MonitorDot, text: '实时大屏' },
  intake: { icon: ScanBarcode, text: '扫码入库' },
  issues: { icon: PackageX, text: state.admin ? '异常中心' : '我的反馈' },
  audit: { icon: FileClock, text: '操作审计' },
  assistant: { icon: Sparkles, text: 'AI 助手' },
  home: { icon: LayoutDashboard, text: '工作台' },
  parcels: { icon: Package, text: state.admin ? '包裹管理' : '我的包裹' },
  orders: { icon: Truck, text: state.admin ? '寄件订单' : '我的寄件' },
  stats: { icon: ChartNoAxesCombined, text: '数据统计' },
  users: { icon: UsersRound, text: '用户管理' },
  notices: { icon: Megaphone, text: '驿站公告' },
  messages: { icon: Mails, text: '消息中心' },
  profile: { icon: Settings, text: '个人设置' },
}))
const groups = computed<{ label: string; items: Page[] }[]>(() =>
  staff.value
    ? [
        {
          label: '工作空间',
          items: (
            ['network', 'campus', 'warehouse', 'queue', 'insights', 'team', 'messages'] as Page[]
          ).filter(allowed),
        },
      ]
    : [
        {
          label: '工作空间',
          items: state.admin
            ? [
                'home',
                'campus',
                'command',
                'lab',
                'mapedit',
                'network',
                'warehouse',
                'board',
                'assistant',
                'insights',
              ]
            : ['home', 'network', 'queue', 'walk', 'parcels', 'orders', 'issues', 'assistant'],
        },
        {
          label: '快递业务',
          items: state.admin ? ['ocr', 'intake', 'queue', 'parcels', 'orders', 'issues'] : [],
        },
        {
          label: state.admin ? '驿站管理' : '驿站服务',
          items: state.admin
            ? ['stats', 'team', 'users', 'notices', 'messages', 'audit', 'system']
            : ['notices', 'messages'],
        },
      ],
)
const shortcuts = computed<Page[]>(() =>
  staff.value
    ? (['network', 'campus', 'team', 'messages', 'profile'] as Page[]).filter(allowed)
    : state.admin
      ? ['home', 'campus', 'warehouse', 'queue', 'assistant']
      : ['home', 'parcels', 'queue', 'network', 'assistant'],
)
const primary = computed<Page[]>(() =>
  staff.value
    ? (['network', 'campus', 'warehouse', 'queue', 'insights', 'team', 'messages'] as Page[]).filter(
        allowed,
      )
    : state.admin
      ? ['home', 'campus', 'parcels', 'orders', 'warehouse', 'queue', 'stats', 'assistant']
      : ['home', 'parcels', 'orders', 'queue', 'walk', 'network', 'issues', 'assistant'],
)
const { lifted } = useGlassBar()
const desktop = matchMedia('(min-width: 981px)')
const wide = ref(desktop.matches)
const pinned = computed(() => wide.value && sidebar.value && !focusMode.value)
const menuPanel = ref<HTMLElement>()
function syncWidth() {
  close()
  wide.value = desktop.matches
}
const collapsed = ref(localStorage.getItem('qidi.slim') === 'yes')
watch(collapsed, (v) => localStorage.setItem('qidi.slim', v ? 'yes' : 'no'))
const drawer = ref(false)
const hours = ref('')
const clock = (m: number) => [Math.floor(m / 60), m % 60].map((n) => String(n).padStart(2, '0')).join(':')
watch([drawer, pinned, () => state.user.id, () => state.page], async () => {
  if (!state.user.id || (!drawer.value && !pinned.value)) return
  const user = state.user
  try {
    const list =
      await api<{ id: number; opens: number; closes: number; name: string; campus: string }[]>('/branches')
    const site = list.find((i) => i.id === (user.site || 1))
    if (site && user === state.user)
      hours.value = site.campus + ' · ' + site.name + '　' + clock(site.opens) + ' – ' + clock(site.closes)
  } catch {
    hours.value = ''
  }
})
const overlay = ref<'user' | 'find' | 'help' | 'inbox' | ''>('')
const busy = ref(false)
watch(
  drawer,
  (visible) => {
    if (visible && menuPanel.value instanceof HTMLDialogElement) menuPanel.value.showModal()
  },
  { flush: 'post' },
)
function displayAction(action: () => Promise<void>) {
  close()
  void action()
}
function showHelp() {
  close()
  overlay.value = 'help'
}
function close() {
  if (menuPanel.value instanceof HTMLDialogElement) menuPanel.value.close()
  overlay.value = ''
  drawer.value = false
}
watch(
  () => state.serial,
  () => {
    showParcel('')
    close()
    document.title = links.value[state.page].text + ' · 栖递校园快递管理系统'
  },
)
watch(() => state.user.id, close)
async function accountAction(switching: boolean) {
  if (busy.value) return
  busy.value = true
  // Tear down the active page (including any SSE subscription) before replacing its session.
  await nextTick()
  try {
    if (switching) await demoLogin(state.admin ? 'student' : 'admin')
    else await logout()
  } catch (e) {
    notify((e as Error).message, 'error')
  } finally {
    busy.value = false
    close()
  }
}
function keydown(e: KeyboardEvent) {
  if (!state.user.id || document.querySelector('dialog[open]')) return
  if (e.key === 'Escape') close()
  if (!staff.value && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    overlay.value = 'find'
  }
}
let poll = 0
let pushed = 0
watch(
  () => state.user.id,
  (id, _, clean) => {
    if (!id) return
    const source = new EventSource('/api/events')
    let resuming = false
    source.onopen = () => {
      feedOnline.value = true
      if (resuming) void reconnect()
      resuming = false
    }
    source.onerror = () => {
      resuming = true
      feedOnline.value = false
    }
    const changes = new Set<string>()
    source.onmessage = (event) => {
      feedOnline.value = true
      changes.add(event.data)
      if (pushed) return
      pushed = window.setTimeout(() => {
        pushed = 0
        const topics = [...changes]
        changes.clear()
        if (topics.some((t) => t !== 'preferences')) void pollMessages()
        if (topics.some((t) => !['messages', 'preferences', 'session'].includes(t)))
          window.dispatchEvent(new CustomEvent('qidi-sync', { detail: topics }))
        if (topics.includes('preferences')) window.dispatchEvent(new Event('qidi-prefs'))
      }, 100)
    }
    clean(() => {
      clearTimeout(pushed)
      pushed = 0
      feedOnline.value = false
      source.close()
    })
  },
)
async function reconnect() {
  offline.value = !navigator.onLine
  if (offline.value || document.hidden) return
  if (!state.user.id) {
    if (state.failure) await start()
    return
  }
  const account = state.user.id
  await pollMessages()
  if (account !== state.user.id) return
  if (state.failure) await refresh()
  window.dispatchEvent(new Event('qidi-sync'))
}
onMounted(() => {
  window.addEventListener('online', reconnect)
  window.addEventListener('offline', reconnect)
  desktop.addEventListener('change', syncWidth)
  start()
  window.addEventListener('popstate', fromHash)
  window.addEventListener('keydown', keydown)
  document.addEventListener('visibilitychange', reconnect)
  poll = window.setInterval(pollMessages, 20000)
})
onUnmounted(() => {
  window.removeEventListener('online', reconnect)
  window.removeEventListener('offline', reconnect)
  desktop.removeEventListener('change', syncWidth)
  clearInterval(poll)
  window.removeEventListener('keydown', keydown)
  window.removeEventListener('popstate', fromHash)
  document.removeEventListener('visibilitychange', reconnect)
})
</script>

<template>
  <div v-if="busy || state.loading || (!state.report && state.user.id && !state.failure)" class="splash">
    <img src="/mark.svg" width="46" alt="栖递" />
  </div>
  <div v-else-if="!state.report && state.failure" class="splash">
    <div class="reconnect-box">
      <CircleAlert :size="38" />
      <h2>暂时无法连接驿站</h2>
      <p>{{ state.failure }}</p>
      <button class="btn primary" @click="start">重新连接</button>
    </div>
  </div>
  <Login v-else-if="!state.user.id" />
  <div
    v-else
    class="shell"
    :class="{ collapsed, pinned, learner: state.user.role === 'student' }"
    :data-view="state.page"
  >
    <header class="topbar" :class="{ lifted }">
      <div class="bar-inner">
        <button
          v-if="pinned"
          class="icon-btn"
          :aria-label="collapsed ? '展开侧栏' : '折叠侧栏'"
          @click="collapsed = !collapsed"
        >
          <PanelLeft :size="19" />
        </button>
        <PickupIsland v-else-if="state.user.role === 'student' && state.page === 'home'" />
        <button v-else class="brand" aria-label="返回工作台" @click="go('home')">
          <img alt="" src="/mark.svg" />栖递
        </button>
        <PickupIsland v-if="pinned && state.user.role === 'student' && state.page === 'home'" />
        <strong v-else-if="pinned" class="breadcrumb">{{ links[state.page].text }}</strong>
        <nav
          v-else-if="wide && !immersive && !focusMode"
          class="primary-nav"
          ref="nav"
          aria-label="常用功能"
        >
          <button
            v-for="key in primary"
            :key="key"
            @click="go(key)"
            :aria-current="state.page === key ? 'page' : undefined"
          >
            {{ links[key].text }}
          </button>
          <button
            aria-haspopup="dialog"
            :aria-expanded="drawer"
            aria-label="更多功能"
            :class="{ current: !primary.includes(state.page) }"
            @click="drawer = true"
          >
            更多 <ChevronDown :size="13" />
          </button>
        </nav>
        <div class="tools">
          <button
            v-if="!staff"
            class="icon-btn find"
            aria-label="全局搜索"
            title="搜索包裹与订单 (⌘/Ctrl K)"
            @click="overlay = 'find'"
          >
            <Search :size="19" />
          </button>
          <ThemeSwitch />
          <button
            class="bell icon-btn"
            :aria-expanded="overlay === 'inbox'"
            :aria-label="'消息通知，' + unread + ' 条未读'"
            @click="overlay = overlay === 'inbox' ? '' : 'inbox'"
          >
            <Bell :size="20" /><i v-if="unread"></i>
          </button>

          <button
            class="account-btn"
            aria-label="账户菜单"
            :aria-expanded="overlay === 'user'"
            @click="overlay = overlay === 'user' ? '' : 'user'"
          >
            <span class="avatar">{{ state.user.name.slice(0, 1) }}</span>
          </button>
          <button
            v-if="!wide || focusMode || (immersive && !pinned)"
            class="icon-btn"
            aria-label="展开菜单"
            aria-haspopup="dialog"
            :aria-expanded="drawer"
            @click="drawer = true"
          >
            <Menu :size="20" />
          </button>
        </div>
        <template v-if="overlay === 'user' || overlay === 'inbox'">
          <button class="catch" aria-label="收起" @click="close"></button>
          <div v-if="overlay === 'user'" class="popover account-menu">
            <div>
              <b class="truncate">{{ state.user.name }}</b><small
                >{{ roles[state.user.role] }} · {{ state.user.username }}</small
              >
            </div>
            <button @click="go('profile')"><Settings :size="17" />个人设置</button>
            <button v-if="!standalone" @click="displayAction(installApp)">
              <Download :size="17" />添加到桌面
            </button>
            <button @click="displayAction(toggleScreen)">
              <component :is="fullscreen ? Shrink : Expand" :size="17" />{{
                fullscreen ? '退出全屏' : '全屏运行'
              }}
            </button>
            <button v-if="state.demo && !staff" :disabled="busy" @click="accountAction(true)">
              <Repeat2 :size="17" />切换为{{ state.admin ? '学生' : '管理员' }}
            </button>
            <button :disabled="busy" @click="accountAction(false)"><LogOut :size="17" />退出登录</button>
          </div>
          <div v-else class="popover inbox-pop"><Inbox compact /></div>
        </template>
      </div>
    </header>
    <component
      :is="pinned ? 'aside' : 'dialog'"
      v-if="pinned || drawer"
      ref="menuPanel"
      class="directory"
      aria-label="功能菜单"
      @cancel.prevent="close"
      @click.self="drawer && close()"
    >
      <div class="directory-body">
        <div class="brand-row">
          <button class="brand" @click="go('home')" aria-label="返回工作台">
            <img alt="" src="/mark.svg" /><strong>栖递</strong>
          </button>
          <button v-if="!pinned" class="icon-btn" @click="close" aria-label="关闭菜单">
            <X :size="20" />
          </button>
        </div>
        <nav aria-label="全部功能">
          <section v-for="group in groups.filter((g) => g.items.length)" :key="group.label">
            <p>{{ group.label }}</p>
            <button
              v-for="key in group.items"
              :key="key"
              class="nav-item"
              :aria-current="state.page === key ? 'page' : undefined"
              :aria-label="links[key].text"
              :class="{ active: state.page === key }"
              :title="links[key].text"
              @click="go(key)"
            >
              <component :is="links[key].icon" :size="19" /><span>{{ links[key].text }}</span>
              <small v-if="key === 'warehouse'">3D</small
              ><small v-if="key === 'orders' && state.admin && state.report?.stats.pendingOrders">{{
                state.report?.stats.pendingOrders
              }}</small>
            </button>
          </section>
        </nav>
        <div class="aside-bottom">
          <div v-if="hours" class="station">
            <Store :size="18" /><span>{{ hours }}</span>
          </div>
          <button
            class="nav-item"
            :class="{ active: state.page === 'profile' }"
            title="个人设置"
            @click="go('profile')"
          >
            <Settings :size="19" /><span>个人设置</span>
          </button>
          <button class="nav-item" title="使用帮助" @click="showHelp">
            <CircleHelp :size="19" /><span>使用帮助</span><ArrowUpRight class="subtle" :size="16" />
          </button>
        </div>
      </div>
    </component>
    <div v-if="offline" role="status" class="disconnected">
      <WifiOff :size="16" /> 当前离线，网络恢复后会自动同步
    </div>
    <Modal v-if="installDialog" title="添加到桌面" @close="installDialog = false" :width="410">
      <div class="setup-app">
        <img src="/app-192.png" width="68" height="68" alt="" />
        <strong>栖递</strong>
        <p v-if="handheld">
          在 Safari 中打开栖递，轻点 <Share :size="16" /> 共享，选择
          <SquarePlus :size="16" /> 添加到主屏幕，再从主屏幕图标启动。
        </p>
        <p v-else>
          打开浏览器的应用菜单，选择「安装栖递」或「添加到桌面」。在 Mac 的 Safari
          中可以使用「文件」里的「添加到程序坞」。
        </p>
        <small>需要浏览器支持安装，并通过 HTTPS 或本机地址访问。打开后仍需连接栖递服务。</small>
      </div>
    </Modal>
    <main>
      <div v-if="state.failure" class="problem">
        {{ state.failure }} <button class="link" @click="refresh">重试</button>
      </div>
      <div class="content" :key="state.serial"><component :is="views[state.page]" /></div>
    </main>
    <div
      class="dock"
      :style="{ '--tab': shortcuts.indexOf(state.page) }"
      role="navigation"
      aria-label="快捷导航"
      v-if="state.page !== 'assistant' && !focusMode"
    >
      <button
        v-for="key in shortcuts"
        :key="key"
        :class="{ active: state.page === key }"
        :aria-label="'前往' + links[key].text"
        :aria-current="state.page === key ? 'page' : undefined"
        @click="go(key)"
      >
        <component :is="links[key].icon" :size="20" />{{ links[key].text }}
      </button>
    </div>
    <ParcelDialog v-if="panel.view" :key="panel.view" />
    <Finder v-if="overlay === 'find'" @close="close" />
    <Modal v-if="overlay === 'help'" title="使用帮助" @close="close">
      <div class="help">
        <h3><PanelsTopLeft :size="18" />栖递 · 校园快递管理系统</h3>
        <p v-if="state.demo">当前是本地演示模式。点击右上角头像，可在管理员和学生陈思远之间切换。</p>
        <h3>找到常用功能</h3>
        <p>
          点击顶部的「更多」或窄屏右上角的菜单查看全部功能。用调色板可切换桌面导航和信息密度。按 ⌘ K 或 Ctrl
          K 可搜索包裹和订单。
        </p>
        <h3>包裹入库与取件</h3>
        <p>
          管理员可在「面单识别」上传或拍摄面单，核对识别结果。也可在「扫码入库」识别运单，核对快递公司、收件人和大小后提交。进入「智能仓库」搜索单号可定位货架。
        </p>
        <h3>预约与叫号</h3>
        <p>
          学生可选择多件包裹预约，按约定时间签到或直接现场取号。管理员在「预约叫号」按签到顺序叫号，可定位仓库中的待取件。
        </p>
        <h3>扫码与代取</h3>
        <p>
          学生打开待取包裹可出示动态二维码或六位取件码。若请同学代取，请填写代取人姓名，把代取码单独发给对方。代取码
          10 分钟内有效，只能用一次。
        </p>
        <h3>异常与咨询</h3>
        <p>
          在包裹详情反馈异常后，系统会暂停取件。请到「异常中心」跟进进度。可在「AI
          助手」查询包裹、运费和高峰时段。发送取件提醒前请核实对象并确认。
        </p>
        <h3>寄件与费用</h3>
        <p>
          学生在「我的寄件」填写信息并模拟支付，管理员接单后确认寄出。待接单时可取消，已付费用会自动模拟退回。本系统不产生真实扣费，也不会向快递公司下单。
        </p>
        <button class="link" @click="go('notices')">查看驿站公告 <ChevronRight :size="15" /></button>
      </div>
    </Modal>
  </div>
  <Transition
    ><div v-if="state.toast" role="status" class="toast">
      <CircleAlert v-if="state.error" color="#ffb499" :size="18" /><CircleCheck
        v-else
        color="#79eec3"
        :size="18"
      />{{ state.toast }}
    </div></Transition
  >
</template>
<style scoped>
.disconnected {
  display: flex;
  gap: 8px;
  justify-content: center;
  padding: 9px;
  background: var(--soft);
  color: var(--accent);
  align-items: center;
}
[data-view='command'] main {
  max-width: 1920px;
  padding: 16px clamp(12px, 2vw, 38px) 40px;
}
[data-view='mapedit'] main,
[data-view='lab'] main,
[data-view='walk'] main,
[data-view='campus'] main {
  max-width: 1580px;
  padding-block: 20px;
}
.splash {
  height: 100dvh;
  display: flex;
  align-items: center;
  justify-content: center;
  flex-direction: column;
  gap: 18px;
  color: var(--muted);
}
.shell {
  --side: 0px;
  --top: 52px;
  --gutter: clamp(22px, 4vw, 70px);
  padding-left: var(--side);
}
.shell.pinned {
  --side: 222px;
  --gutter: clamp(22px, 2.4vw, 42px);
  transition: padding-left 0.25s ease;
}
.pinned.collapsed {
  --side: 75px;
}
.topbar {
  position: sticky;
  top: 0;
  z-index: 20;
  height: var(--top);
  padding-inline: var(--gutter);
}
.topbar::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  background: light-dark(#f7f8fbca, #19191bd6);
  backdrop-filter: var(--frost);
  box-shadow: 0 1px 0 light-dark(#0001, #fff1);
  transition:
    inset 0.46s var(--ease-out),
    border-radius 0.46s var(--ease-out),
    box-shadow 0.36s;
}
.topbar.lifted::before {
  inset: 7px max(12px, calc(50% - 588px)) -7px;
  background: var(--glass);
  border-radius: 50px;
  box-shadow: var(--glass-shadow);
}
.pinned .lifted::before {
  inset-inline: 9px;
}
.topbar.lifted .bar-inner {
  top: 7px;
}
.topbar .bar-inner {
  top: 0;
  transition: top 0.46s var(--ease-out);
}
@media (max-width: 980px) {
  .topbar.lifted::before {
    inset-inline: 6px;
  }
  .topbar.lifted .bar-inner {
    padding-inline: 6px;
  }
}
@media (max-width: 355px) {
  .topbar.lifted .bar-inner {
    padding-inline: 2px;
  }
}
.bar-inner,
.brand,
.primary-nav,
.primary-nav button,
.tools,
.account-btn,
.brand-row,
.nav-item,
.station,
.account-menu button,
.help h3 {
  display: flex;
  align-items: center;
}
.bar-inner {
  max-width: 1120px;
  margin: auto;
  height: 100%;
  gap: clamp(18px, 2.5vw, 44px);
  position: relative;
}
.pinned .bar-inner {
  max-width: 1400px;
  gap: 13px;
}
.brand {
  gap: 6px;
  color: var(--ink);
  font-size: 20px;
  font-weight: 660;
  letter-spacing: -0.045em;
  white-space: nowrap;
}
.brand img {
  width: 24px;
  height: 24px;
}
:global(html[data-theme='dark'] .brand img),
:global(html[data-theme='dark'] .splash img) {
  filter: invert(1);
}
.primary-nav {
  position: relative;
  flex: 1;
  justify-content: space-between;
  height: 100%;
  gap: 12px;
}
.primary-nav::before {
  content: '';
  position: absolute;
  z-index: -1;
  top: calc(50% - 16px);
  left: -11px;
  height: 32px;
  width: calc(var(--size, 0px) + 22px);
  border-radius: 40px;
  transform: translateX(var(--pos, -100px));
  background: light-dark(#e4edfcdf, #367ac042);
  box-shadow: inset 0 1px 1px light-dark(#fff9, #ffffff1a);
  transition:
    transform 0.4s var(--ease-out),
    width 0.4s var(--ease-out);
}
.primary-nav:not([style])::before {
  opacity: 0;
}
.primary-nav button {
  white-space: nowrap;
  height: 100%;
  color: var(--subtle);
  font-size: 13px;
  font-weight: 450;
  letter-spacing: 0.007em;
  gap: 3px;
}
.primary-nav button:is(:hover, [aria-current], .current) {
  color: var(--ink);
}
.primary-nav button:is([aria-current], .current) {
  font-weight: 600;
  color: var(--accent);
}
.tools {
  margin-left: auto;
  gap: clamp(6px, 1vw, 17px);
}
.tools .icon-btn,
.tools :deep(.switcher .icon-btn) {
  color: var(--ink);
  border-radius: 50%;
}
.tools .icon-btn:hover,
.tools :deep(.switcher .icon-btn:hover) {
  background: light-dark(#0001, #fff2);
}
.bell {
  position: relative;
}
.bell i {
  position: absolute;
  top: 5px;
  right: 6px;
  width: 8px;
  height: 8px;
  border-radius: 100%;
  border: 1px solid var(--paper);
  background: #0071e3;
}
.account-btn {
  height: 37px;
  justify-content: center;
  width: 34px;
}
.avatar {
  width: 27px;
  height: 27px;
  display: grid;
  place-items: center;
  border-radius: 50%;
  font-size: 13px;
  color: white;
  font-weight: 520;
  background: linear-gradient(150deg, #78889d, #394451);
}
.account-btn:hover .avatar {
  box-shadow: 0 0 0 3px var(--stroke);
}
.catch {
  position: fixed;
  inset: 0;
  z-index: 14;
  cursor: default;
}
.popover {
  position: absolute;
  top: calc(100% + 7px);
  right: 0;
  z-index: 17;
  background: var(--paper);
  border-radius: 18px;
  box-shadow: var(--float);
  border: 1px solid var(--line);
  animation: appear 0.22s;
}
.account-menu button:hover {
  background: var(--tint);
}
.directory {
  color: var(--ink);
  background: var(--paper);
  border: 0;
  padding: 0;
  margin: 0;
  overscroll-behavior: contain;
}
dialog.directory {
  position: fixed;
  inset: 0 0 auto;
  max-height: 96dvh;
  max-width: none;
  width: 100%;
  background: var(--glass-sheet);
  backdrop-filter: var(--frost);
  box-shadow: var(--glass-shadow);
  animation: unfold 0.24s cubic-bezier(0.2, 0.72, 0.25, 1);
}
dialog.directory::backdrop {
  background: #0002;
  backdrop-filter: blur(13px);
}
dialog .directory-body {
  max-width: calc(1120px + 2 * var(--gutter));
  margin: auto;
  padding: 0 var(--gutter) 34px;
}
.brand-row {
  height: var(--top);
  justify-content: space-between;
}
dialog nav {
  display: flex;
  gap: clamp(60px, 9vw, 134px);
  margin: 28px 0;
}
.directory nav p {
  color: var(--muted);
  font-size: 12px;
  font-weight: 500;
  margin-bottom: 11px;
}
.nav-item {
  position: relative;
  min-height: 36px;
  font-weight: 570;
  color: var(--ink);
  width: 100%;
  white-space: nowrap;
  gap: 12px;
  justify-content: flex-start;
}
.nav-item svg {
  color: var(--muted);
}
.nav-item:hover,
.nav-item.active,
.nav-item.active svg,
.nav-item:hover svg {
  color: var(--accent);
}
.nav-item small {
  font-size: 11px;
  color: var(--muted);
  background: var(--tint);
  border-radius: 6px;
  padding: 2px 5px;
}
dialog nav .nav-item {
  font-size: 18px;
  letter-spacing: -0.01em;
}
dialog nav section:first-child .nav-item {
  font-size: 24px;
  line-height: 1.6;
}
dialog nav .nav-item svg {
  display: none;
}
dialog .aside-bottom {
  border-top: 1px solid var(--line);
  padding-top: 17px;
  display: flex;
  align-items: center;
  gap: 32px;
}
dialog .aside-bottom .nav-item {
  width: auto;
  font-size: 13px;
}
.station {
  gap: 10px;
  margin-right: auto;
  font-size: 12px;
  color: var(--muted);
}
.station b {
  color: var(--subtle);
  font-weight: 500;
}
aside.directory {
  position: fixed;
  inset: 0 auto 0 0;
  width: var(--side);
  border-right: 1px solid var(--line);
  z-index: 21;
  transition: width 0.25s;
  overflow-y: auto;
  overflow-x: hidden;
  scrollbar-width: none;
}
aside .directory-body {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  padding: 0 13px;
}
aside .brand-row {
  padding-left: 12px;
  min-height: 62px;
}
aside nav section {
  margin: 8px 0 15px;
}
aside nav p {
  margin-left: 12px;
}
aside .nav-item {
  padding-inline: 12px;
  font-size: 14px;
  min-height: clamp(33px, 4.2vh, 45px);
  font-weight: 460;
  border-radius: 10px;
}
aside .nav-item small,
aside .subtle {
  margin-left: auto;
}
aside .nav-item:hover {
  background: var(--tint);
}
aside .nav-item.active {
  background: var(--soft);
  font-weight: 600;
}
aside .station {
  display: none;
}
aside .aside-bottom {
  margin-top: auto;
  padding: 10px 0;
  border-top: 1px solid var(--line);
}
:global(html[data-sidebar='ink'] .shell aside.directory) {
  --ink: #edf4f6;
  --subtle: #d8e2e4;
  --muted: #a8c0c5;
  --accent: #9acbff;
  --line: #ffffff20;
  --soft: #ffffff18;
  --tint: #ffffff0f;
  background: linear-gradient(158deg, #213c41, #112529);
}
:global(html[data-sidebar='ink'] .shell aside.directory .brand img) {
  filter: invert(1);
}
.collapsed aside :is(span, small, strong, p, .subtle) {
  display: none;
}
.collapsed aside .brand-row,
.collapsed aside .nav-item {
  padding: 0;
  justify-content: center;
}
@keyframes unfold {
  from {
    opacity: 0.5;
    transform: translateY(-16px);
  }
}
.account-menu {
  width: 208px;
  padding: 8px;
}
.account-menu > div {
  padding: 8px 12px 14px;
  border-bottom: 1px solid var(--line);
  margin-bottom: 6px;
}
.account-menu small,
.account-menu b {
  display: block;
  overflow-wrap: anywhere;
}
.account-menu small {
  margin-top: 4px;
  color: var(--muted);
}
.account-menu button {
  padding: 10px 12px;
  gap: 10px;
  width: 100%;
  border-radius: 8px;
}
.inbox-pop {
  width: min(370px, calc(100vw - 30px));
}

main {
  max-width: calc(1330px + 2 * var(--gutter));
  padding: clamp(24px, 3vw, 50px) var(--gutter) 58px;
  margin: auto;
}
[data-view='home'] main {
  max-width: none;
  padding: 0 0 55px;
}
[data-view='assistant'] main,
[data-view='board'] main,
[data-view='warehouse'] main {
  padding-block: 23px;
}
.content {
  animation: page-in 0.34s var(--ease-out);
}
[data-view='warehouse'] .content {
  animation: none;
}
@keyframes page-in {
  from {
    opacity: 0.18;
  }
}
.content :deep(.page-heading),
.content :deep(.hero .welcome) {
  animation: heading-in 0.48s var(--ease-out);
}
.content :deep(.card:not(.large, .map, .metric)),
.content :deep(.ticker),
.content :deep(.tile) {
  animation: surface-in 0.48s var(--ease-out) backwards;
}
.content :deep(.dashboard .metric) {
  animation: surface-in 0.55s var(--ease-out) backwards;
}
.content :deep(:is(.metric, .tile):nth-child(2)) {
  animation-delay: 40ms;
}
.content :deep(:is(.metric, .tile):nth-child(3)) {
  animation-delay: 80ms;
}
.content :deep(:is(.metric, .tile):nth-child(4)) {
  animation-delay: 120ms;
}
.content :deep(.metric:nth-child(5)) {
  animation-delay: 160ms;
}
@keyframes heading-in {
  from {
    opacity: 0;
    transform: translateY(-7px);
  }
}
@keyframes surface-in {
  from {
    opacity: 0;
    transform: translateY(13px);
  }
}
@media (max-width: 735px) {
  .content :deep(.page-heading) {
    animation-name: mobile-in;
  }
  @keyframes mobile-in {
    from {
      opacity: 0;
      transform: translateX(-8px);
    }
  }
}
.problem {
  color: #ac4e23;
  padding-bottom: 14px;
}
.toast {
  position: fixed;
  left: 50%;
  transform: translateX(-50%);
  top: 22px;
  color: white;
  background: #252a35;
  display: flex;
  gap: 9px;
  align-items: center;
  border-radius: 12px;
  padding: 12px 18px;
  z-index: 90;
  box-shadow: 0 10px 36px #1f252c16;
  max-width: 90vw;
  width: max-content;
}
.v-enter-active,
.v-leave-active {
  transition: opacity 0.2s;
}
.v-enter-from,
.v-leave-to {
  opacity: 0;
}
.help {
  display: grid;
  gap: 13px;
  line-height: 1.8;
}
.help h3 {
  gap: 8px;
}
.help p {
  color: var(--subtle);
}

@media (max-width: 980px) {
  .shell {
    --gutter: 24px;
    --top: 49px;
  }
  .bar-inner {
    gap: 10px;
  }
  .tools {
    gap: 12px;
  }
}
@media (max-width: 735px) {
  .shell {
    --gutter: 16px;
  }
  .brand {
    font-size: 19px;
  }
  .brand img {
    width: 22px;
    height: 22px;
  }
  .tools {
    gap: 4px;
  }
  .tools .icon-btn:last-child {
    margin-right: -6px;
  }
  .inbox-pop {
    width: min(370px, calc(100vw - 32px));
  }
  dialog.directory {
    max-height: 100dvh;
    height: 100dvh;
  }
  dialog nav {
    display: block;
    margin-block: 20px;
  }
  dialog nav section {
    margin-bottom: 23px;
  }
  dialog nav .nav-item,
  dialog nav section:first-child .nav-item {
    font-size: 22px;
    min-height: 40px;
  }
  dialog .aside-bottom {
    flex-wrap: wrap;
    gap: 14px;
  }
  dialog .station {
    width: 100%;
    margin-bottom: 5px;
  }
  dialog .directory-body {
    padding-inline: 26px;
  }
  main {
    padding-top: 20px;
  }
  [data-view='assistant'] main,
  [data-view='warehouse'] main,
  [data-view='board'] main {
    padding-block: 14px;
  }
}

.setup-app {
  display: grid;
  justify-items: center;
  gap: 12px;
  line-height: 1.65;
}
.setup-app img {
  border-radius: 17px;
}
.setup-app strong {
  font-size: 22px;
}
.setup-app small {
  color: var(--muted);
}
.setup-app svg {
  vertical-align: -2px;
  color: var(--accent);
}
.shell {
  --top-inset: env(safe-area-inset-top, 0px);
  padding-top: var(--top-inset);
}
.shell .topbar {
  top: var(--top-inset);
}
.shell .topbar::before {
  inset: 11px max(14px, calc(50% - 590px)) -11px;
  background: light-dark(#ffffffad, #1f222ab8);
  box-shadow:
    inset 0 0 0 1px light-dark(#ffffffd1, #ffffff21),
    0 8px 36px #192c4912,
    0 1px 4px #13233c0a;
  border-radius: 38px;
  backdrop-filter: blur(28px) saturate(175%);
}
.shell .topbar.lifted::before {
  inset-block: 6px -6px;
  background: light-dark(#ffffffe0, #191b23de);
}
.shell .topbar:not(.lifted) .bar-inner {
  top: 11px;
}
.shell:not(.pinned) .topbar {
  padding-inline: clamp(24px, 3vw, 48px);
}
.shell.pinned .topbar::before {
  inset-inline: 9px;
}
.shell .primary-nav button {
  font-weight: 510;
}
.shell .primary-nav button[aria-current] {
  font-weight: 660;
}
.shell .primary-nav:before {
  background: light-dark(#3388fd18, #69afff2b);
}
.shell main {
  padding-top: calc(var(--gutter) * 0.15 + 32px);
}
.shell:not(.learner)[data-view='home'] main {
  margin-top: calc(-1 * (var(--top) + var(--top-inset)));
  padding-top: 0;
}
.shell.learner[data-view='home'] main {
  padding-top: 24px;
}
.shell[data-view='assistant'] main {
  padding-block: 22px 10px;
}
.shell:is([data-view='campus'], [data-view='walk']) main {
  padding: 0 !important;
  max-width: none;
}
.shell:is([data-view='campus'], [data-view='walk']) .content {
  animation: none;
}
.shell[data-view='campus'] .dock {
  display: none;
}
.shell[data-view='campus']:has(.pure) :is(.topbar, aside.directory, .dock) {
  display: none !important;
}
.shell[data-view='campus']:has(.pure) {
  padding: 0;
}
:global(html.immersive-view .shell .dock) {
  display: none;
}
:global(html.immersive-view .shell .topbar::before) {
  background: transparent;
  box-shadow: none;
  backdrop-filter: none;
}
:global(html.immersive-view .shell .topbar .tools) {
  background: var(--paper);
  border-radius: 26px;
  padding: 3px;
}
@media (max-width: 1100px) {
  .shell .bar-inner {
    gap: 12px;
  }
  .shell .tools {
    gap: 5px;
  }
  .shell .primary-nav {
    gap: 7px;
  }
  .shell .primary-nav button {
    font-size: 12px;
  }
}
@media (max-width: 735px) {
  .shell:not(.pinned) .topbar {
    padding-inline: 17px;
  }
  .shell .topbar::before {
    inset-inline: 7px;
    inset-block: 7px -7px;
  }
  .shell .topbar:not(.lifted) .bar-inner {
    top: 7px;
  }
  .shell .topbar.lifted .bar-inner {
    padding-inline: 0;
  }
  .shell .bar-inner {
    gap: 4px;
  }
  .shell .tools {
    gap: 2px;
  }
}
@media (max-width: 375px) {
  .shell.learner[data-view='home'] .tools .find {
    display: none;
  }
}
</style>
