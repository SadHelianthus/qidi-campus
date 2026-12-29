<script setup lang="ts">
import { paper, plain, photo } from './studio'
import { reducedMotion } from './theme'
import { computed, defineAsyncComponent, onUnmounted, onMounted, ref } from 'vue'
import {
  CirclePlay,
  ArrowUpRight,
  ChevronRight,
  Megaphone,
  Clock3,
  CalendarClock,
  Package,
  Hourglass,
  Sunrise,
  Sun,
  Moon,
  Sunset,
} from '@lucide/vue'
import { layout } from './theme'
import ParcelStage from './ParcelStage.vue'
import HomeCampus from './HomeCampus.vue'
import HomeWidgets from './HomeWidgets.vue'
import StudentHome from './StudentHome.vue'
import RollingNumber from './RollingNumber.vue'
import { state, go, dateTime, api, enterScene, type Report } from './store'
import { useLive } from './station'
import { showParcel, parcelStatus } from './parcels'
import Trends from './Trends.vue'
import Carrier from './Carrier.vue'
const Tour = defineAsyncComponent(() => import('./Showcase.vue'))
const showTour = ref(false)
function drift(e: PointerEvent) {
  if (e.pointerType !== 'mouse' || reducedMotion.value) return
  const el = e.currentTarget as HTMLElement
  const box = el.getBoundingClientRect()
  el.style.setProperty('--drift-x', (0.5 - (e.clientX - box.x) / box.width) * 19 + 'px')
  el.style.setProperty('--drift-y', (0.5 - (e.clientY - box.y) / box.height) * 14 + 'px')
}
const now = ref(Date.now())
const minutes = computed(() => (Math.floor(now.value / 60000) + 480) % 1440)
const hour = computed(() => Math.floor(minutes.value / 60))
const phase = computed(() =>
  hour.value < 5 || hour.value >= 19 ? 'night' : hour.value < 7 ? 'dawn' : hour.value < 17 ? 'day' : 'dusk',
)
const greeting = computed(() =>
  hour.value < 5
    ? '夜深了'
    : hour.value < 11
      ? '早上好'
      : hour.value < 14
        ? '中午好'
        : hour.value < 18
          ? '下午好'
          : '晚上好',
)
const icon = { night: Moon, day: Sun, dawn: Sunrise, dusk: Sunset }
const date = computed(() =>
  new Intl.DateTimeFormat('zh-CN', {
    month: 'long',
    day: 'numeric',
    weekday: 'long',
    timeZone: 'Asia/Shanghai',
  })
    .format(now.value)
    .replace('星期', ' · 星期'),
)
const report = computed(() => state.report!)
// Keep the counters in sync across desks. Ignore a response superseded by a
// local transaction, sign-out or navigation to a different page.
if (state.admin) {
  let active = true
  let clock = 0
  const tick = () => {
    now.value = Date.now()
  }
  onMounted(() => {
    clock = window.setInterval(tick, 30000)
    document.addEventListener('visibilitychange', tick)
  })
  onUnmounted(() => {
    active = false
    clearInterval(clock)
    document.removeEventListener('visibilitychange', tick)
  })
  useLive(async () => {
    if (document.hidden) return
    const before = state.report
    const updated = await api<Report>('/dashboard')
    if (active && state.report === before && JSON.stringify(before) !== JSON.stringify(updated))
      state.report = updated
  }, true)
}
const topics = { general: Megaphone, schedule: CalendarClock, service: Package }
</script>

<template>
  <StudentHome v-if="state.user.role === 'student'" />
  <div class="dashboard" v-else-if="state.admin && report">
    <section class="hero" :class="{ plain }" :data-phase="phase" @pointermove="drift">
      <HomeCampus v-if="!plain && paper === 'campus' && !showTour" :phase="phase" :minute="minutes" />
      <button
        v-else-if="!plain"
        class="wallpaper"
        :class="paper"
        :style="paper === 'local' ? { backgroundImage: 'url(' + photo + ')' } : undefined"
        aria-label="探索三维校园"
        @click="enterScene('campus')"
      >
        <span>校园全景 <ArrowUpRight :size="15" /></span>
      </button>
      <div class="welcome">
        <div class="eyebrow">
          <component :is="icon[phase]" :size="16" />湖北工程学院<i></i><time>{{ date }}</time>
        </div>
        <h1>
          {{ greeting }}，<span :title="state.user.name">{{ state.user.name }}</span>
        </h1>
        <p>全校有 <RollingNumber :value="report.stats.awaiting.toLocaleString()" /> 件包裹待取</p>
        <div class="actions">
          <button class="btn primary" @click="showParcel('create')">快递入库</button>
          <button class="btn outline" @click="showParcel('pickup')">取件核验</button>
          <button class="link" @click="go('ocr')">识别面单<ChevronRight :size="16" /></button>
        </div>
        <div class="secondary">
          <button class="stock" aria-label="查看三维仓库" @click="enterScene('warehouse')">
            <ParcelStage v-if="!plain && !showTour" />
            <span>智能仓库<ArrowUpRight :size="14" /></span>
          </button>
          <button class="launch-tour" @click="showTour = true"><CirclePlay :size="18" />沉浸演示</button>
        </div>
      </div>
    </section>
    <Tour v-if="showTour" @close="showTour = false" />
    <template v-for="group in layout" :key="group">
      <HomeWidgets v-if="group === 'metrics'" />
      <Trends v-else-if="group === 'trends'" />
      <div v-else class="duo">
        <section class="card recent">
          <header class="card-header">
            <h2>最近入库</h2>
            <button class="late-count" v-if="report.stats.overdue" @click="go('parcels', 'overdue')">
              <Hourglass :size="13" />超期未取 {{ report.stats.overdue }} 件
            </button>
            <button class="more" @click="go('parcels')">查看全部<ChevronRight :size="14" /></button>
          </header>
          <div v-if="report.recent.length" class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>快递公司</th>
                  <th>运单号</th>
                  <th class="who">收件人</th>
                  <th class="when">入库时间</th>
                  <th>状态</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="p in report.recent" :key="p.id" @click="showParcel('detail', p)">
                  <td><Carrier :name="p.carrier" /></td>
                  <td>
                    <button class="truncate" :title="p.tracking">{{ p.tracking }}</button>
                  </td>
                  <td class="who">
                    <span class="truncate">{{ p.recipient }}</span>
                  </td>
                  <td class="when muted">{{ dateTime(p.receivedAt) }}</td>
                  <td>
                    <span v-if="p.blocked" class="badge red">{{
                      p.service ? '站点服务中' : '异常处理中'
                    }}</span>
                    <span v-else class="badge" :class="parcelStatus[p.status].color">{{
                      parcelStatus[p.status].label
                    }}</span>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          <p v-else class="empty">暂无入库信息</p>
        </section>
        <section class="card announcements">
          <header class="card-header">
            <h2>驿站公告</h2>
            <button class="more" @click="go('notices')">查看全部<ChevronRight :size="14" /></button>
          </header>
          <button
            v-for="item in state.notices.slice(0, 4)"
            :key="item.id"
            class="announcement"
            @click="go('notices', item.id)"
          >
            <i :class="item.category"><component :is="topics[item.category]" :size="18" /></i>
            <div>
              <h3 class="truncate">{{ item.title }}</h3>
              <span><Clock3 :size="12" />{{ dateTime(item.createdAt) }}</span>
            </div>
            <ChevronRight :size="16" />
          </button>
          <p v-if="!state.notices.length" class="empty">暂无公告</p>
        </section>
      </div>
    </template>
  </div>
</template>

<style scoped>
.dashboard {
  --gap: clamp(14px, 1.4vw, 22px);
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--gap);
  container-type: inline-size;
}
.dashboard > :not(.hero) {
  width: min(calc(100% - var(--gutter) * 2), 1220px);
  margin-inline: auto;
}
.dashboard > .duo {
  min-width: 0;
}
.hero {
  --mist: light-dark(#f9fcff, #071626);
  --sky: light-dark(#deedff, #233b5b);
  --halo: light-dark(#c6edff, #154565);
  --skytext: light-dark(#111d31, #fafcff);
  position: relative;
  isolation: isolate;
  overflow: hidden;
  padding: calc(var(--top) + 24px + env(safe-area-inset-top))
    max(var(--gutter), calc((100cqw - 1220px) / 2)) 0;
  min-height: clamp(436px, 50svh, 548px);
  margin-bottom: 15px;
  background:
    radial-gradient(ellipse at 35% 110%, var(--halo), transparent 56%),
    linear-gradient(103deg, var(--mist) 9%, var(--sky) 66%);
  color: var(--skytext);
  display: flex;
  align-items: center;
}
.hero[data-phase='dawn'] {
  --mist: light-dark(#fff8ec, #211d2f);
  --sky: light-dark(#ffddc8, #76473e);
  --halo: light-dark(#d4e7ff, #3f355b);
}
.hero[data-phase='dusk'] {
  --mist: light-dark(#fff8f7, #231f30);
  --sky: light-dark(#f7dfdc, #453250);
  --halo: light-dark(#e3dcff, #58304f);
}
.hero[data-phase='night'] {
  --mist: light-dark(#ecf3ff, #070f20);
  --sky: light-dark(#aec7e9, #142c52);
  --halo: light-dark(#f6f9ff, #122954);
}
.welcome {
  position: relative;
  z-index: 1;
  margin-block: 24px 42px;
  max-width: 51%;
}
.eyebrow,
.actions,
.stock,
.stock span,
.late-count,
.announcement,
.announcement span {
  display: flex;
  align-items: center;
}
.eyebrow {
  font-size: 14px;
  gap: 8px;
  font-weight: 580;
  letter-spacing: 0.015em;
}
.eyebrow svg {
  color: var(--accent);
}
.eyebrow i {
  display: block;
  height: 13px;
  width: 1px;
  background: currentColor;
  opacity: 0.3;
  margin-inline: 4px;
}
.eyebrow time {
  opacity: 0.7;
  font-weight: 490;
}
h1 {
  display: flex;
  align-items: baseline;
  font-size: clamp(37px, 4.15cqw, 67px);
  letter-spacing: -0.055em;
  font-weight: 670;
  line-height: 1.21;
  margin: 16px 0 10px;
  white-space: nowrap;
}
h1 span {
  min-width: 0;
  text-overflow: ellipsis;
  overflow: hidden;
  padding-right: 0.08em;
}
.welcome p {
  font-size: clamp(17px, 1.5cqw, 23px);
  letter-spacing: -0.01em;
  opacity: 0.85;
}
.welcome p .rolling {
  font-weight: 610;
}
.actions {
  margin-top: 25px;
  gap: 12px;
}
.actions .btn,
.actions .link {
  font-size: 15px;
  line-height: 1.2;
  height: 44px;
  border-radius: 30px;
  font-weight: 530;
}
.actions .btn {
  padding: 0 23px;
}
.actions .btn.primary {
  background: #0071e3;
  color: white;
}
.actions .btn.primary:hover {
  background: #0077ed;
}
.hero .btn.outline {
  background: light-dark(#ffffffaa, #ffffff13);
  color: var(--accent);
  border: 1px solid light-dark(#fff, #ffffff1f);
  box-shadow: 0 1px 4px #0925470b;
}
.hero .btn.outline:hover {
  background: var(--paper);
}
.actions .link {
  gap: 1px;
  padding-inline: 6px;
}
.stock {
  margin-top: 28px;
  gap: 8px;
  background: light-dark(#ffffffa3, #121a2fcc);
  border: 1px solid light-dark(#fff, #ffffff17);
  padding: 4px 15px 4px 11px;
  border-radius: 999px;
  box-shadow: 0 3px 12px #1931560c;
  isolation: isolate;
  font-size: 13px;
  font-weight: 520;
  color: var(--subtle);
}
.stock span {
  gap: 2px;
}
.stock:hover {
  color: var(--accent);
}
.stock .art {
  width: 102px;
  mix-blend-mode: multiply;
  mask-image: radial-gradient(ellipse 68% 66%, black 57%, transparent 96%);
  transition: transform 0.5s var(--ease-out);
}
:global(html[data-theme='dark'] .dashboard .stock .art) {
  mix-blend-mode: screen;
}
.stock:hover .art {
  transform: translateY(-3px);
}
.announcement i {
  display: grid;
  place-items: center;
  border-radius: 11px;
  color: var(--tone);
  background: color-mix(in srgb, var(--tone) 11%, var(--paper));
}
.late-count {
  font-size: 12px;
  gap: 4px;
  color: var(--accent);
  margin-right: auto;
  padding: 3px 7px;
  border-radius: 6px;
  background: var(--soft);
}
.late-count:hover {
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 40%, transparent);
}
.card-header h2 {
  display: flex;
  align-items: center;
  gap: 9px;
}
.card-header h2 svg {
  color: var(--muted);
}
.recent .card-header {
  flex-wrap: wrap;
  gap: 10px;
}
.recent {
  overflow: hidden;
  container-type: inline-size;
}
.recent tbody tr {
  cursor: pointer;
}
.recent tbody tr:hover button {
  color: var(--accent);
}
.recent tr:last-child td {
  border: 0;
}
.recent .truncate {
  display: block;
  max-width: 143px;
}
.recent td.who span {
  max-width: 65px;
}
.recent td,
.recent th {
  padding-block: 10px;
  font-size: 13px;
}
.recent td:not(:first-child),
.recent th:not(:first-child) {
  padding-left: 6px;
}
.recent td:not(:last-child),
.recent th:not(:last-child) {
  padding-right: 6px;
}
.announcements {
  padding-bottom: 10px;
}
.announcement {
  gap: 13px;
  padding: 15px 0;
  text-align: left;
  width: calc(100% - 44px);
  margin: 0 22px;
}
.announcement:not(:last-child) {
  border-bottom: 1px solid var(--line);
}
.announcement div {
  flex: 1;
  min-width: 0;
}
.announcement span {
  gap: 5px;
  color: var(--muted);
  font-size: 12px;
  margin-top: 5px;
}
.announcement i {
  --tone: #ed7c3c;
  flex-shrink: 0;
  width: 37px;
  height: 37px;
}
.announcement i.general {
  --tone: #8563df;
}
.announcement i.service {
  --tone: #2ba477;
}
.announcement h3 {
  font-size: 14px;
  font-weight: 520;
}
.announcement > svg {
  color: var(--muted);
  opacity: 0.6;
}
.announcement:hover {
  color: var(--accent);
}

@container (max-width:1050px) {
  .actions .btn {
    padding-inline: 16px;
  }
  .actions {
    gap: 9px;
  }
  .actions .btn,
  .actions .link {
    font-size: 14px;
    height: 40px;
  }
}
@container (max-width:860px) {
  .dashboard > .duo {
    grid-template-columns: minmax(0, 1fr);
  }
}
@container (max-width:810px) {
  .hero {
    min-height: 0;
    align-items: flex-start;
    justify-content: center;
    padding-bottom: clamp(225px, 49cqw, 322px);
    margin-bottom: 5px;
  }
  .welcome {
    display: flex;
    flex-direction: column;
    align-items: center;
    max-width: 100%;
    margin: 19px 0 8px;
    text-align: center;
  }
  .eyebrow {
    font-size: 13px;
    gap: 6px;
  }
  h1 {
    max-width: 100%;
    margin: 13px 0 7px;
    font-size: clamp(32px, 8.6cqw, 49px);
    letter-spacing: -0.04em;
  }
  .welcome p {
    font-size: 16px;
  }
  .actions {
    margin-top: 18px;
  }
  .stock {
    margin-top: 12px;
    padding: 3px 13px;
    gap: 7px;
    font-size: 12px;
  }
  .stock .art {
    width: 87px;
  }
}
@container (max-width:395px) {
  .eyebrow {
    font-size: 12px;
  }
  .actions {
    gap: 6px;
  }
  .actions .btn {
    padding-inline: 13px;
  }
  .actions .link {
    padding-inline: 2px;
  }
  .actions .btn,
  .actions .link {
    font-size: 13px;
    height: 37px;
  }
}
@container (max-width:320px) {
  .recent .card-header {
    gap: 5px;
    padding-inline: 12px;
  }
  .recent h2 {
    font-size: 14px;
  }
  .recent .late-count svg {
    display: none;
  }
  .recent .late-count {
    font-size: 11px;
    padding-inline: 5px;
  }
  .recent .more {
    font-size: 12px;
  }
}
@media (min-width: 861px) {
  :global(html[data-density='compact'] .dashboard .hero) {
    min-height: 0;
    margin-bottom: 4px;
  }
  :global(html[data-density='compact'] .dashboard .welcome) {
    margin: 18px 0 24px;
  }
  :global(html[data-density='compact'] .dashboard .welcome h1) {
    font-size: 35px;
    margin: 8px 0;
  }
  :global(html[data-density='compact'] .dashboard .actions),
  :global(html[data-density='compact'] .dashboard .stock) {
    margin-top: 13px;
  }
}

.secondary,
.launch-tour,
.wallpaper span {
  display: flex;
  align-items: center;
}
.secondary {
  gap: 17px;
  flex-wrap: wrap;
  margin-top: 22px;
}
.hero .secondary .stock {
  margin: 0;
  min-height: 37px;
}
.launch-tour {
  gap: 6px;
  font-size: 14px;
  color: var(--accent);
  font-weight: 550;
  min-height: 36px;
}
.hero.plain {
  min-height: 0;
  padding-bottom: 12px;
  background: var(--paper);
  color: var(--ink);
}
.plain .stock {
  padding: 8px 14px;
  background: var(--tint);
}
.wallpaper {
  position: absolute;
  inset: 0 0 0 24%;
  mask-image: linear-gradient(90deg, transparent, #0001 12%, black 54%);
  background-size: cover;
  background-position: center;
}
.wallpaper.silk {
  background:
    radial-gradient(ellipse 80% 45% at 87% 0%, #5af1d3, transparent),
    radial-gradient(ellipse 90% 71% at 75% 107%, #dfedff 12%, #bdecff 55%, #1398fb88 57%, transparent 66%),
    linear-gradient(156deg, #f6fcff, #5460c7);
}
.wallpaper.glow {
  background:
    radial-gradient(ellipse at 75% 80%, #ffe7a1, transparent 43%),
    radial-gradient(ellipse 82% 65% at 88% 100%, #c2a8ef 65%, transparent 66%),
    linear-gradient(130deg, #483dd2, #e39cf4);
}
.wallpaper span {
  position: absolute;
  bottom: 28px;
  right: max(var(--gutter), calc((100cqw - 1220px) / 2));
  gap: 4px;
  background: var(--paper);
  border-radius: 32px;
  padding: 11px 18px;
  font-size: 14px;
  color: var(--ink);
}
@container (max-width:810px) {
  .wallpaper {
    inset: 50% 0 0;
    mask-image: linear-gradient(transparent, black 36%);
  }
  .secondary {
    justify-content: center;
    margin-top: 12px;
    gap: 10px;
  }
  .launch-tour {
    font-size: 12px;
  }
}
</style>
