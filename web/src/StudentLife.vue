<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted, onUnmounted, ref, watch } from 'vue'
import {
  CalendarDays,
  MapPin,
  Search,
  Star,
  ArrowUpRight,
  Plus,
  ChevronLeft,
  ChevronRight,
  X,
  Clock3,
  Navigation,
} from '@lucide/vue'
import { state, go, today, type Parcel } from './store'
import { clock } from './station'
import { studentActivity as activity } from './studentActivity'
import { usePlan, places } from './studentPlan'
import { days, suggest } from './studentTiming'
import { avenues, landmarks, loadCampusMap, dormPoint, roadBetween, sitePoint } from './deliveryRoute'
import { entrance, walkingRoute, walkingMinutes } from './pickupRoute'
import Modal from './Modal.vue'
import { showParcel } from './parcels'
const LostBoard = defineAsyncComponent(() => import('./LostBoard.vue'))
const props = defineProps<{ current?: Parcel }>()
const tab = ref<'' | 'plan' | 'calendar' | 'lost'>(state.focus === 'lost' ? 'lost' : '')
const { plan, save } = usePlan()
const now = ref(Date.now())
const rev = ref(-1)
const mapError = ref(false)
let timer = 0
function onChanges(e: Event) {
  const topics = (e as CustomEvent<string[]>).detail
  if (!document.hidden && (!topics || topics.includes('refresh'))) void load()
}
async function load() {
  try {
    rev.value = (await loadCampusMap()).rev
    mapError.value = false
  } catch {
    mapError.value = true
  }
}
onMounted(() => {
  void load()
  timer = window.setInterval(() => {
    now.value = Date.now()
  }, 30000)
  window.addEventListener('qidi-sync', onChanges)
})
onUnmounted(() => {
  clearInterval(timer)
  window.removeEventListener('qidi-sync', onChanges)
})
watch(
  () => state.serial,
  () => {
    if (state.focus === 'lost') tab.value = 'lost'
  },
)
const parcels = computed(() =>
  state.parcels.filter((p) => p.status === 'stored' && !p.blocked && !p.service && p.pickupCode),
)
const site = computed(() =>
  activity.sites.find(
    (s) => s.id === (parcels.value.find((p) => p.id === props.current?.id) || parcels.value[0])?.siteId,
  ),
)
const route = computed(() => {
  const s = site.value
  if (!s || rev.value < 0 || mapError.value || activity.error) return
  const land = landmarks.find((l) => l.name === plan.value.source)
  const start = land ? entrance(land.point, avenues) : dormPoint(plan.value.source)
  const path = walkingRoute(start, [{ id: s.id, point: sitePoint(s.id) }], false, false, roadBetween)
  if (!path.blocked) return { walk: walkingMinutes(path.meters), distance: Math.round(path.meters) }
})
const timing = computed(() =>
  site.value && route.value
    ? suggest(now.value, route.value.walk, site.value, plan.value.courses)
    : undefined,
)
const visit = computed(() => activity.visits[0])
const headline = computed(() => {
  const v = visit.value
  if (v)
    return v.stage === 'called'
      ? v.code + ' 已叫号'
      : v.stage === 'waiting'
        ? '前方 ' + v.ahead + ' 人 · 约 ' + v.ahead * v.minutes + ' 分钟'
        : v.day.slice(5) + ' ' + clock(v.slot!) + ' 已预约'
  const t = timing.value
  if (activity.error) return '等待同步站点状态'
  if (!activity.ready) return '正在读取站点状态'
  if (!site.value) return '安排下次取件'
  if (!route.value) return mapError.value ? '路网暂不可用' : '查看站点与课表'
  if (!t) return '本周暂无合适时段'
  return (t.day === 0 ? '今天' : t.day === 1 ? '明天' : t.weekday) + ' ' + clock(t.departure) + ' 出发'
})
const subtitle = computed(() => {
  if (visit.value) return visit.value.name + ' · 查看凭证'
  if (!site.value || !route.value) return '设置常用地点和每周课程'
  return site.value.name + ' · 步行 ' + route.value.walk + ' 分钟'
})
const weekday = ref(1),
  start = ref('08:00'),
  end = ref('09:40'),
  error = ref('')
const fav = computed(() => plan.value.favorites.includes(plan.value.source))
function favorite() {
  const p = plan.value
  if (fav.value) p.favorites = p.favorites.filter((s) => s !== p.source)
  else p.favorites.unshift(p.source)
  save()
}
function minutes(s: string) {
  const [h, m] = s.split(':').map(Number)
  return h * 60 + m
}
function add() {
  const a = minutes(start.value),
    b = minutes(end.value)
  const courses = plan.value.courses
  if (!(a >= 0 && a < b && b <= 1440)) {
    error.value = '下课时间需晚于上课时间'
    return
  }
  if (courses.some((c) => c.weekday === weekday.value && c.start < b && a < c.end)) {
    error.value = '与已有课程时段重叠'
    return
  }
  courses.push({ weekday: weekday.value, start: a, end: b })
  courses.sort((a, b) => a.weekday - b.weekday || a.start - b.start)
  error.value = ''
  save()
}
function navigate() {
  if (site.value) go('walk', 'suggest:' + site.value.id)
}
const selected = ref(today())
const month = ref(selected.value.slice(0, 7))
function shift(diff: number) {
  const d = new Date(month.value + '-01T00:00:00Z')
  d.setUTCMonth(d.getUTCMonth() + diff)
  month.value = d.toISOString().slice(0, 7)
  selected.value = month.value === today().slice(0, 7) ? today() : month.value + '-01'
}
const grid = computed(() => {
  const first = new Date(month.value + '-01T00:00:00Z')
  const blanks = (first.getUTCDay() + 6) % 7
  first.setUTCMonth(first.getUTCMonth() + 1, 0)
  return Array.from({ length: first.getUTCDate() + blanks }, (_, i) =>
    i < blanks ? '' : month.value + '-' + String(i - blanks + 1).padStart(2, '0'),
  )
})
const pickups = computed(() => state.parcels.filter((p) => p.pickedAt?.slice(0, 10) === selected.value))
const visits = computed(() => activity.visits.filter((v) => v.day === selected.value))
const dates = computed(() => new Set(state.parcels.map((p) => p.pickedAt?.slice(0, 10))))
const booked = computed(() => new Set(activity.visits.map((v) => v.day)))
</script>
<template>
  <section class="student-life" aria-label="校园生活">
    <button class="suggest" @click="visit ? go('queue', 'site:' + visit.site) : (tab = 'plan')">
      <span
        ><small>{{ visit ? '取件提醒' : '取件建议' }}</small
        ><strong>{{ headline }}</strong
        ><small>{{ subtitle }}</small></span
      >
      <ArrowUpRight :size="20" />
    </button>
    <div class="life-tools">
      <button @click="tab = 'plan'"><MapPin />地点课表</button>
      <button @click="tab = 'calendar'"><CalendarDays />取件日历</button>
      <button @click="tab = 'lost'"><Search />失物招领</button>
    </div>
  </section>
  <LostBoard v-if="tab === 'lost'" @close="tab = ''" />
  <Modal v-if="tab === 'plan'" title="我的取件计划" @close="tab = ''" :width="475">
    <div class="plan">
      <div class="hint" v-if="site && route && timing">
        <strong>{{ site.name }} · 约 {{ clock(timing.arrival) }} 到达</strong>
        <p>
          {{ timing.day === 0 ? '今天' : timing.day === 1 ? '明天' : timing.weekday }}
          {{ clock(timing.departure) }} 出发 · 步行 {{ route.distance }} 米 · 约 {{ route.walk }} 分钟
        </p>
        <p>营业 {{ clock(site.opens) }}–{{ clock(site.closes) }} · 当前排队 {{ site.waiting }} 人</p>
        <button class="link" @click="navigate"><Navigation :size="15" />查看步行路线</button>
      </div>
      <p v-else>{{ headline }}</p>
      <small
        >按校内路网估算往返，避开课程。半小时内出发参考当前排队，较晚时段仅计平均办理时间。建议不占用预约名额。</small
      >
      <h3>常用出发地</h3>
      <div class="line">
        <select aria-label="常用出发地" v-model="plan.source" @change="save">
          <option v-for="p in places" :key="p">{{ p }}</option>
        </select>
        <button
          class="star"
          :aria-label="fav ? '取消收藏' : '收藏地点'"
          :aria-pressed="fav"
          @click="favorite"
        >
          <Star :size="20" :fill="fav ? 'currentColor' : 'none'" />
        </button>
      </div>
      <div v-if="plan.favorites.length" class="chips">
        <button
          v-for="p in plan.favorites"
          :key="p"
          :aria-pressed="plan.source === p"
          @click="
            () => {
              plan.source = p
              save()
            }
          "
        >
          {{ p }}
        </button>
      </div>
      <h3>每周课程</h3>
      <div class="line lesson">
        <select aria-label="上课星期" v-model.number="weekday">
          <option v-for="(d, i) in days" :key="d" :value="i">{{ d }}</option>
        </select>
        <input aria-label="上课时间" type="time" v-model="start" />
        <input aria-label="下课时间" type="time" v-model="end" />
        <button class="star" aria-label="添加课程" @click="add"><Plus :size="19" /></button>
      </div>
      <p v-if="error" role="alert" class="error">{{ error }}</p>
      <div v-for="(c, i) in plan.courses" :key="c.weekday + '-' + c.start" class="line period">
        <span>{{ days[c.weekday] }}　{{ clock(c.start) }} – {{ clock(c.end) }}</span>
        <button
          @click="
            () => {
              plan.courses.splice(i, 1)
              save()
            }
          "
          aria-label="移除课程"
        >
          <X :size="17" />
        </button>
      </div>
      <small>仅在当前设备按账号保存时间和地点。取件导航会沿用选中的出发地。</small>
    </div>
  </Modal>
  <Modal v-if="tab === 'calendar'" title="取件日历" @close="tab = ''" :width="440">
    <div class="plan">
      <div class="line period">
        <button aria-label="上个月" @click="shift(-1)"><ChevronLeft /></button><b>{{ month }}</b>
        <button
          class="link"
          @click="
            () => {
              month = today().slice(0, 7)
              selected = today()
            }
          "
        >
          今天
        </button>
        <button aria-label="下个月" @click="shift(1)"><ChevronRight /></button>
      </div>
      <div class="calendar">
        <small v-for="d in '一二三四五六日'" :key="d">{{ d }}</small>
        <template v-for="(d, i) in grid" :key="i">
          <button
            v-if="d"
            @click="selected = d"
            :aria-pressed="d === selected"
            :aria-label="d + (dates.has(d) ? ' 已取件' : '') + (booked.has(d) ? ' 已预约' : '')"
          >
            {{ Number(d.slice(-2))
            }}<span><i v-if="dates.has(d)" /><i class="book" v-if="booked.has(d)" /></span>
          </button>
          <span v-else />
        </template>
      </div>
      <small><i /> 已取件　<i class="book" /> 预约与排队</small>
      <h3>{{ selected }} · {{ pickups.length }} 件已取</h3>
      <button v-for="v in visits" :key="v.id" class="event" @click="go('queue', 'site:' + v.site)">
        <Clock3 :size="17" />{{ v.name }} · {{ v.slot === null ? v.code : clock(v.slot)
        }}<ArrowUpRight :size="15" />
      </button>
      <button
        v-for="p in pickups"
        :key="p.id"
        class="event"
        @click="
          () => {
            tab = ''
            showParcel('detail', p)
          }
        "
      >
        {{ p.pickedAt?.slice(11, 16) }} · {{ p.carrier }} · 尾号 {{ p.tracking.slice(-4)
        }}<ChevronRight :size="15" />
      </button>
      <small v-if="!pickups.length && !visits.length">当天没有取件或预约记录</small>
    </div>
  </Modal>
</template>
<style scoped>
.student-life,
.life-tools,
.suggest,
.life-tools button,
.suggest span,
.plan,
.chips,
.line,
.event,
.period button,
.calendar button,
.hint button {
  display: flex;
  align-items: center;
}
.student-life {
  margin-top: var(--gap);
  gap: var(--gap);
  display: grid;
  grid-template-columns: 1.19fr 1fr;
}
.suggest,
.life-tools {
  height: 100%;
  border-radius: 26px;
  padding: 22px var(--pad);
  background: var(--surface);
  justify-content: space-between;
  gap: 8px;
}
.suggest {
  text-align: left;
  background:
    radial-gradient(circle at 95% -30%, #46bfef4d, transparent 62%),
    linear-gradient(112deg, light-dark(#edf4ff, #172838), light-dark(#e1edff, #123355));
  color: light-dark(#103763, #e4f1ff);
}
.suggest span {
  align-items: start;
  flex-direction: column;
  min-width: 0;
  gap: 4px;
  overflow-wrap: anywhere;
}
.suggest strong {
  font-size: clamp(19px, 2.4cqw, 24px);
  letter-spacing: -0.03em;
}
.suggest small {
  opacity: 0.8;
  font-size: 13px;
}
.life-tools button {
  flex: 1;
  gap: 8px;
  justify-content: center;
  flex-direction: column;
  font-size: 13px;
  white-space: nowrap;
}
.life-tools svg,
.hint button,
.event svg,
.star {
  color: var(--accent);
}
.plan {
  flex-direction: column;
  align-items: stretch;
  gap: 12px;
  font-size: 14px;
}
.line,
.chips,
.event,
.hint button {
  gap: 8px;
}
.period {
  justify-content: space-between;
}
.chips {
  flex-wrap: wrap;
}
.plan small,
.hint p {
  font-size: 13px;
  color: var(--muted);
  line-height: 1.65;
}
.plan h3 {
  font-size: 16px;
  margin-top: 6px;
}
.hint,
.event {
  padding: 15px;
  border-radius: 18px;
  background: color-mix(in srgb, var(--accent) 8%, transparent);
}
.hint p,
.hint button {
  margin-top: 5px;
}
.plan input,
.plan select,
.chips button,
.star {
  border: 0;
  border-radius: 12px;
  background: light-dark(#f1f4f7, #30333b);
  min-width: 0;
  padding: 8px;
  font-size: 14px;
  height: 40px;
}
.line select,
.line input {
  flex: 1;
  width: 0;
}
.chips button {
  font-size: 13px;
  height: auto;
}
.chips button[aria-pressed='true'],
.calendar button[aria-pressed='true'] {
  background: var(--accent);
  color: white;
}
.star[aria-pressed='true'] {
  color: #e29f15;
}
.calendar {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  text-align: center;
  gap: 5px;
}
.calendar button {
  height: 42px;
  flex-direction: column;
  justify-content: center;
  gap: 3px;
  border-radius: 14px;
  font-variant-numeric: tabular-nums;
  background: light-dark(#f6f7fa, #2a2b30);
}
.calendar button span {
  display: flex;
  gap: 3px;
  height: 5px;
}
.plan i {
  display: inline-block;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #27be85;
}
.plan i.book {
  background: #f09a14;
}
.plan button:hover,
.life-tools button:hover,
.suggest:hover {
  filter: brightness(0.95);
}
@container student (max-width:780px) {
  .student-life {
    grid-template-columns: 1fr;
  }
  .suggest,
  .life-tools {
    padding-block: 18px;
  }
}
@media (max-width: 440px) {
  .lesson {
    display: grid;
    grid-template-columns: 1fr 1fr 40px;
  }
  .lesson select {
    grid-column: span 3;
  }
  .lesson input,
  .lesson select {
    width: 100%;
  }
}
</style>
