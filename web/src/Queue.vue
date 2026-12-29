<script setup lang="ts">
import { useAmbience } from './ambience'
import CampusSky from './CampusSky.vue'
import SceneControl from './SceneControl.vue'
import RollingNumber from './RollingNumber.vue'
import { computed, ref, onMounted, onUnmounted, watch } from 'vue'
import {
  SlidersHorizontal,
  CalendarClock,
  Check,
  ChevronRight,
  Clock3,
  MapPin,
  PackageCheck,
  Radio,
  ScanLine,
  Ticket,
  Users,
  Volume2,
  VolumeX,
  ArrowUpRight,
} from '@lucide/vue'
import { api, state, notify, refresh, go, can } from './store'
import { openBox, siteLabel, useBranches, clock as fmt } from './station'
import Modal from './Modal.vue'
import { showParcel } from './parcels'
type Slot = { start: number; count: number; disabled: boolean; load: number; past: number }
type Visit = {
  id: number
  code: string
  name: string
  stage: 'booked' | 'waiting' | 'called'
  day: string
  slot: number | null
  ahead: number
  joined: string
  parcels: { id: number; tracking: string; shelf: string }[]
}
type Settings = { site: number; opens: number; closes: number; rev: number; quota: number }
type Snapshot = Omit<Settings, 'quota'> & {
  today: string
  day: string
  minute: number
  slots: Slot[]
  tickets: Visit[]
  waiting: number
  serving?: string
  minutes: number
  walkIn: boolean
  capacity: number
}
const { sites, site, branch, title, loadSites } = useBranches()
const operator = computed(() => state.admin || (state.user.role === 'manager' && can('manage_queue')))
const times = Array.from({ length: 49 }, (_, i) => i * 30)
const settings = ref<Settings>()
const pickup = ref(false)
const pin = ref('')
const dialogError = ref('')
const q = ref<Snapshot>(),
  day = ref(''),
  error = ref(''),
  busy = ref(false),
  selected = ref<number>(),
  ids = ref<number[]>([]),
  voice = ref(true),
  showAll = ref(false)
const weekdays = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']
const days = computed(() =>
  Array.from({ length: 7 }, (_, i) => {
    const d = new Date((q.value?.today || '2000-01-01') + 'T00:00:00Z')
    d.setUTCDate(d.getUTCDate() + i)
    return {
      day: d.toISOString().slice(0, 10),
      label: i === 0 ? '今天' : i === 1 ? '明天' : weekdays[d.getUTCDay()],
    }
  }),
)
const labels = { booked: '待签到', waiting: '排队中', called: '请到服务台' }
const eligible = computed(() =>
  state.parcels.filter((p) => p.status === 'stored' && !p.blocked && p.siteId === site.value),
)
const tickets = computed(() => q.value?.tickets || [])
const mine = computed(() => (!operator.value ? tickets.value[0] : undefined))
const active = computed(() => tickets.value.find((t) => t.stage === 'called'))
const next = computed(() => tickets.value.find((t) => t.stage === 'waiting'))
const reserved = computed(() => tickets.value.filter((t) => t.stage === 'booked').length)
const suggestion = computed(
  () => q.value?.slots.filter((s) => !s.disabled).sort((a, b) => a.load - b.load || a.past - b.past)[0],
)
const slots = computed(() => q.value?.slots.filter((s) => showAll.value || !s.disabled || operator.value))
const checkin = computed(
  () =>
    q.value &&
    mine.value?.slot != null &&
    q.value.today === mine.value.day &&
    q.value.minute + 10 >= mine.value.slot,
)
const otherSites = computed(() => {
  const counts = new Map<number, number>()
  for (const p of state.parcels) {
    if (p.status === 'stored' && !p.blocked) counts.set(p.siteId, (counts.get(p.siteId) || 0) + 1)
  }
  return counts
})
const allSelected = computed(() => ids.value.length === Math.min(50, eligible.value.length))
function label(b: (typeof sites.value)[number]) {
  if (operator.value) return siteLabel(b)
  const n = otherSites.value.get(b.id)
  return siteLabel(b) + (b.active ? ' · 已取号' : n ? ' · ' + n + ' 件' : '')
}
const range = (n: number | null) => (n === null ? '现场取号' : fmt(n) + ' – ' + fmt(n + 30))
let version = 0,
  timer = 0
async function load(d = day.value) {
  const v = ++version
  const changed = day.value !== d
  if (changed) busy.value = true
  try {
    await loadSites()
    const result = await api<Snapshot>('/queue?site=' + site.value + (d ? '&day=' + d : ''))
    if (v !== version) return
    q.value = result
    if (branch.value && !operator.value) branch.value.active = !!result.tickets.length
    day.value = result.day
    error.value = ''
    if (!result.slots.some((s) => s.start === selected.value && !s.disabled)) selected.value = undefined
  } catch (e) {
    if (v === version) error.value = (e as Error).message
  } finally {
    if (changed && v === version) busy.value = false
  }
}
function editHours() {
  if (!q.value) return
  const { site, opens, closes, capacity, rev } = q.value
  settings.value = { site, opens, closes, quota: capacity, rev }
  dialogError.value = ''
}
function closeDialog() {
  if (busy.value) return
  pickup.value = false
  settings.value = undefined
  dialogError.value = pin.value = ''
}
async function apply() {
  if (busy.value || !q.value) return
  const edit = settings.value
  if (
    edit &&
    (edit.opens >= edit.closes || !Number.isInteger(edit.quota) || edit.quota < 1 || edit.quota > 200)
  ) {
    dialogError.value = '请检查营业时间，预约名额应为 1 至 200 的整数'
    return
  }
  if (!edit && !/^\d{6}$/.test(pin.value)) {
    dialogError.value = '请输入 6 位数字取件码'
    return
  }
  dialogError.value = ''
  busy.value = true
  try {
    if (edit) {
      await api('/branches', 'PATCH', edit)
    } else {
      await api('/network', 'POST', { action: 'pickup', site: site.value, body: pin.value })
    }
    notify(edit ? '本站营业设置已更新' : '取件成功')
    busy.value = false
    closeDialog()
    await load()
    if (!edit) await refresh()
  } catch (e) {
    dialogError.value = (e as Error).message
    if (edit) await load()
  } finally {
    busy.value = false
  }
}
function pickDate(d: string) {
  if (busy.value) return
  selected.value = undefined
  void load(d)
}
function speak(code: string) {
  if (!('speechSynthesis' in window)) {
    notify('当前浏览器不支持语音播报', 'error')
    return
  }
  const speech = new SpeechSynthesisUtterance(
    '请 ' + code.split('').join(' ') + ' 号，到' + title.value + '服务台取件',
  )
  speech.lang = 'zh-CN'
  speech.rate = 0.85
  speech.onerror = (e) => {
    if (!['canceled', 'interrupted'].includes(e.error)) notify('语音播放失败，请检查系统语音设置', 'error')
  }
  window.speechSynthesis.cancel()
  window.speechSynthesis.speak(speech)
}
async function submit(action: string, t?: Visit) {
  if (busy.value || !q.value) return
  busy.value = true
  try {
    const result = t
      ? await api<{ code: string }>('/queue/' + t.id, 'PATCH', { action })
      : await api<{ code: string }>('/queue', 'POST', {
          site: site.value,
          parcels: ids.value,
          day: action === 'walk' ? q.value.today : day.value,
          slot: action === 'walk' ? null : selected.value,
        })
    if (action === 'call' && voice.value) speak(result.code)
    ids.value = []
    selected.value = undefined
    await load(action === 'walk' ? '' : day.value)
    await refresh()
    if (!operator.value) window.scrollTo({ top: 0 })
    notify(
      (
        {
          call: '已叫号',
          book: '已预约',
          walk: '已取号',
          cancel: '已取消',
          skip: '已过号',
          checkin: '签到成功，已加入队列',
          finish: '服务已结束，包裹以实际核验为准',
        } as Record<string, string>
      )[action],
    )
  } catch (e) {
    notify((e as Error).message, 'error')
    await load()
  } finally {
    busy.value = false
  }
}
watch(eligible, (list) => {
  ids.value = ids.value.filter((id) => list.some((p) => p.id === id))
})
watch(
  () => mine.value?.stage,
  (v, old) => {
    if (v === 'called' && old) notify('轮到你了，请到服务台取件')
    if (old && !v) void refresh()
  },
)
onMounted(async () => {
  timer = window.setInterval(() => {
    if (!busy.value && !document.hidden)
      void load(
        day.value && day.value < new Date(Date.now() + 28800000).toISOString().slice(0, 10)
          ? ''
          : day.value,
      )
  }, 3500)
  await load()
  if (!operator.value) await refresh()
})
onUnmounted(() => {
  clearInterval(timer)
  version++
})
const { phase, weather } = useAmbience()
</script>
<template>
  <div class="page-heading branch-header">
    <div class="branch-title">
      <h1>{{ operator ? '预约与叫号' : '预约取件' }}</h1>
      <select
        v-if="sites.length > 1"
        :value="site"
        :disabled="busy"
        aria-label="选择取件站点"
        @change="go('queue', 'site:' + ($event.target as HTMLSelectElement).value)"
      >
        <option v-for="b in sites" :key="b.id" :value="b.id">{{ label(b) }}</option>
      </select>
    </div>
    <div v-if="operator" class="actions">
      <button class="btn small" @click="voice = !voice">
        <component :is="voice ? Volume2 : VolumeX" :size="16" />语音播报{{ voice ? '开' : '关' }}
      </button>
      <button class="btn small" :disabled="!q || busy" @click="editHours">
        <SlidersHorizontal :size="16" />营业设置
      </button>
    </div>
  </div>
  <Modal v-if="settings || pickup" :title="settings ? '营业设置' : '取件核验'" @close="closeDialog">
    <form id="branch-form" @submit.prevent="apply">
      <p class="address"><MapPin :size="15" />{{ title }}</p>
      <template v-if="settings">
        <div class="hours">
          <label class="field"
            >开始营业
            <select v-model.number="settings.opens">
              <option v-for="n in times.slice(0, -1)" :key="n" :value="n">{{ fmt(n) }}</option>
            </select>
          </label>
          <label class="field"
            >结束营业
            <select v-model.number="settings.closes">
              <option v-for="n in times.slice(1)" :key="n" :value="n" :disabled="n <= settings.opens">
                {{ fmt(n) }}
              </option>
            </select>
          </label>
        </div>
        <label class="field"
          >每半小时预约名额
          <input
            v-model.number="settings.quota"
            type="number"
            min="1"
            max="200"
            required
            inputmode="numeric"
          />
        </label>
        <p v-if="settings.opens < settings.closes && settings.quota > 0" class="capacity">
          每天 {{ (settings.closes - settings.opens) / 30 }} 个时段，最多接待
          <b>{{ ((settings.closes - settings.opens) / 30) * settings.quota }}</b> 人次预约。
        </p>
        <p class="muted">设置仅对本站生效。若影响已有预约，系统会保留原设置。</p>
      </template>
      <template v-else>
        <label class="field"
          >取件码<input
            v-model="pin"
            required
            inputmode="numeric"
            maxlength="6"
            pattern="[0-9]{6}"
            placeholder="请输入 6 位数字取件码"
        /></label>
        <p class="muted">请在交付包裹时核验。确认后，系统会将对应包裹标记为已取件。</p>
      </template>
      <p v-if="dialogError" class="error" role="alert">{{ dialogError }}</p>
    </form>
    <template #footer>
      <button class="btn" :disabled="busy" @click="closeDialog">取消</button>
      <button type="submit" form="branch-form" class="btn primary" :disabled="busy">
        {{ settings ? '保存设置' : '确认取件' }}
      </button>
    </template>
  </Modal>
  <p v-if="error" class="problem">{{ error }}</p>
  <div v-if="q" class="queue-page">
    <section class="ticker">
      <CampusSky :phase="phase" :weather="weather" />
      <SceneControl :phase="phase" :weather="weather" />
      <div class="queuesign"><Radio :size="17" />{{ title }}</div>
      <div class="desk-hours">
        {{ fmt(q.opens) }} – {{ fmt(q.closes) }}<span>每半小时可约 {{ q.capacity }} 人</span>
      </div>
      <div class="totals">
        <div>
          <p>正在叫号</p>
          <strong>{{ q.serving || '—' }}</strong>
        </div>
        <div>
          <p>现场等候</p>
          <strong><RollingNumber :value="q.waiting" /></strong> 人
        </div>
        <div>
          <p>预计等候</p>
          <strong><RollingNumber :value="(q.waiting + (q.serving ? 1 : 0)) * q.minutes" /></strong> 分钟
        </div>
      </div>
      <div class="call" v-if="operator">
        <template v-if="q.day === q.today">
          <button v-if="active" class="btn primary" :disabled="busy" @click="speak(active.code)">
            <Volume2 :size="16" />重新播报
          </button>
          <button v-else class="btn primary" :disabled="busy || !next" @click="submit('call', next)">
            <Radio :size="16" />呼叫下一位
          </button>
          <button
            v-if="can('manage_stock')"
            class="ghost"
            @click="state.admin && site === 1 ? showParcel('pickup') : (pickup = true)"
          >
            <ScanLine :size="17" />取件核验
          </button></template
        >
        <button v-else class="ghost" @click="pickDate(q.today)">返回今天</button>
      </div>
      <div class="call" v-else-if="!mine">
        <button class="btn primary" :disabled="!ids.length || !q.walkIn || busy" @click="submit('walk')">
          <Ticket :size="16" />现场取号
        </button>
      </div>
    </section>
    <small class="muted"
      >按近 14 天平均服务用时估算，每人约 {{ q.minutes }} 分钟，无记录时按 3 分钟计。{{
        state.demo ? '演示模式支持全天现场取号。' : ''
      }}</small
    >
    <div class="two" :class="{ staff: operator }">
      <section v-if="operator" class="card panel line-up">
        <header>
          <h2><Users />服务队列</h2>
          <small>{{ day.slice(5) }}　预约待签到 {{ reserved }}</small>
        </header>
        <div class="empty" v-if="!tickets.length">
          <Ticket :size="38" />暂无排队或预约记录
          <p>学生预约后将在这里显示，签到后按顺序叫号。</p>
        </div>
        <div v-for="t in tickets" :key="t.id" class="visit" :class="t.stage">
          <header>
            <strong>{{ t.code }}</strong><b>{{ t.name }}</b
            ><small>{{ range(t.slot) }}</small
            ><span
              class="badge"
              :class="t.stage === 'called' ? 'orange' : t.stage === 'waiting' ? 'green' : 'blue'"
              >{{ labels[t.stage] }}</span
            >
          </header>
          <div class="tools">
            <template v-for="p in t.parcels" :key="p.id">
              <button v-if="state.admin" class="btn small" @click="openBox(p.id)">
                {{ p.shelf }} · {{ p.tracking.slice(-4) }} <ChevronRight :size="13" />
              </button>
              <span v-else class="parcel-tag">{{ p.shelf }} · {{ p.tracking.slice(-4) }}</span>
            </template>
            <button
              v-if="can('manage_stock')"
              class="link"
              @click="go('warehouse', 'site:' + site + ':' + t.parcels.map((p) => p.id).join(','))"
            >
              规划拣货 <ArrowUpRight :size="14" />
            </button>
          </div>
          <div class="tools" v-if="t.stage === 'called'">
            <button class="btn small" :disabled="busy" @click="submit('skip', t)">过号</button
            ><button class="btn primary small" :disabled="busy" @click="submit('finish', t)">
              结束服务</button
            ><small>交付前请核验取件码</small>
          </div>
        </div>
      </section>
      <section v-else-if="mine" class="card stub">
        <header>
          <span><Ticket />电子取号凭证</span><span class="badge orange">{{ labels[mine.stage] }}</span>
        </header>
        <div class="tear">
          <strong>{{ mine.code }}</strong>
          <p><MapPin :size="16" />{{ title }}　{{ mine.day.slice(5) }}　{{ range(mine.slot) }}</p>
        </div>
        <div v-if="mine.stage === 'waiting'">
          前方 {{ mine.ahead + (q.serving ? 1 : 0) }} 人 · 预计等候
          {{ (mine.ahead + (q.serving ? 1 : 0)) * q.minutes }} 分钟
        </div>
        <p v-if="mine.stage === 'called'" role="status">轮到你了，请点击下方包裹出示取件码。</p>
        <p v-if="mine.stage === 'booked'">请于预约开始前 10 分钟至时段结束前到站签到，过期自动释放。</p>
        <button v-for="p in mine.parcels" :key="p.id" class="parcel" @click="openBox(p.id)">
          {{ p.tracking }} · {{ p.shelf }}<ChevronRight :size="16" />
        </button>
        <div class="tools">
          <button
            v-if="mine.stage === 'booked'"
            class="btn primary"
            :disabled="!checkin || busy"
            @click="submit('checkin', mine)"
          >
            到站签到</button
          ><button
            class="btn"
            v-if="mine.stage !== 'called'"
            :disabled="busy"
            @click="submit('cancel', mine)"
          >
            取消{{ mine.stage === 'waiting' ? '排队' : '预约' }}
          </button>
        </div>
      </section>
      <section v-else class="card panel pick">
        <header>
          <h2><PackageCheck />选择包裹</h2>
          <button
            v-if="eligible.length"
            class="link"
            @click="ids = allSelected ? [] : eligible.slice(0, 50).map((p) => p.id)"
          >
            {{ allSelected ? '取消全选' : eligible.length > 50 ? '选前 50 件' : '全选' }}
          </button>
        </header>
        <div v-if="!eligible.length" class="empty">
          本站暂无可预约包裹
          <template v-for="b in sites" :key="b.id">
            <button v-if="otherSites.get(b.id)" class="link" @click="go('queue', 'site:' + b.id)">
              {{ label(b) }} <ArrowUpRight :size="14" />
            </button>
          </template>
        </div>
        <label v-for="p in eligible" :key="p.id" class="parcel" :class="{ on: ids.includes(p.id) }"
          ><input
            type="checkbox"
            :disabled="ids.length >= 50 && !ids.includes(p.id)"
            :value="p.id"
            v-model="ids"
          /><span
            >{{ p.carrier }}<small>{{ p.tracking }}</small></span
          ><b>{{ p.shelf }}</b></label
        >
        <div v-if="eligible.length" class="summary">
          已选 {{ ids.length }} 件 <b>{{ selected !== undefined ? range(selected) : '请选择时段' }}</b>
        </div>
        <button
          v-if="eligible.length"
          class="btn primary wide"
          :disabled="busy || !ids.length || selected === undefined"
          @click="submit('book')"
        >
          确认预约
        </button>
      </section>
      <section class="card panel calendar" v-if="!mine">
        <header>
          <h2><CalendarClock />{{ operator ? '预约分布' : '选择取件时段' }}</h2>
          <small>{{ day.slice(5).replace('-', '/') }} · 每时段 {{ q.capacity }} 人</small>
        </header>
        <div class="dates">
          <button
            v-for="d in days"
            :key="d.day"
            :disabled="busy"
            @click="pickDate(d.day)"
            :class="{ on: day === d.day }"
          >
            {{ d.label }}<b>{{ d.day.slice(5).replace('-', '/') }}</b>
          </button>
        </div>
        <button
          v-if="suggestion"
          class="suggestion"
          :disabled="busy || operator"
          @click="selected = suggestion.start"
        >
          <Clock3 :size="17" />推荐 {{ range(suggestion.start) }} <small>预计较空闲</small>
        </button>
        <p class="muted">综合近 14 天同一时段取件量和已预约人数估算拥挤程度。</p>
        <div class="slots">
          <button
            v-for="s in slots"
            :key="s.start"
            :disabled="busy || s.disabled || operator"
            :class="{ on: selected === s.start, ended: s.disabled }"
            @click="selected = s.start"
            :title="'近两周取件 ' + s.past + ' 件，已约 ' + s.count + ' 人'"
          >
            <b>{{ fmt(s.start) }} <Check v-if="selected === s.start" :size="14" /></b>
            <small
              >{{ s.count }} / {{ q.capacity }} ·
              {{
                s.count >= q.capacity
                  ? '已满'
                  : s.disabled
                    ? '结束'
                    : s.load > 74
                      ? '繁忙'
                      : s.load > 44
                        ? '适中'
                        : '空闲'
              }}</small
            ><i
              ><em
                :style="{
                  width: s.load + '%',
                  background: s.load > 74 ? '#ed775a' : s.load > 44 ? '#edb661' : '#16ae92',
                }"
              ></em
            ></i>
          </button>
        </div>
        <p v-if="!slots?.length" class="muted">当前时段已结束，请选择其他日期。</p>
        <button class="link" v-if="!operator" @click="showAll = !showAll">
          {{ showAll ? '隐藏不可选时段' : '显示全部时段' }}
        </button>
      </section>
      <section v-else class="card panel guide">
        <h2><Clock3 />取件流程</h2>
        <p>01　按预约时间到站，在电子凭证中签到。</p>
        <p>02　等候叫号，留意站内通知。</p>
        <p>03　向工作人员出示包裹取件码或二维码。</p>
        <small>排队号码仅用于叫号，不能替代取件码。</small>
      </section>
    </div>
  </div>
  <div class="loading-panel" v-else-if="!error"></div>
</template>
<style scoped>
.queue-page {
  display: grid;
  gap: 13px;
  container-type: inline-size;
}
.ticker {
  position: relative;
  isolation: isolate;
  background: radial-gradient(ellipse at 90% 0, #394967, transparent 65%), #101013;
  color: #f5f9fb;
  padding: 28px 32px 30px;
  border-radius: 26px;
  overflow: hidden;
}
.ticker::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  background: linear-gradient(99deg, #101a30f2 3%, #0a1734ba 39%, #10264817 90%);
}
.queuesign,
.tools,
.call,
header,
.totals,
.suggestion,
h2,
.stub span,
.stub p,
.parcel,
.summary {
  display: flex;
  align-items: center;
  gap: 10px;
}
.queuesign svg {
  color: #79c4ff;
}
.call {
  position: absolute;
  right: 3%;
  bottom: 36px;
}
.ghost {
  color: white;
  background: #17171bc9;
  backdrop-filter: blur(12px);
  border: 1px solid #ffffff42;
  display: flex;
  gap: 7px;
  padding: 8px 14px;
  border-radius: 99px;
  align-items: center;
}
.ghost:hover {
  background: #303035;
}
.call .btn:disabled {
  background: #2a425f;
  border: 1px solid #ffffff17;
  color: #c4d6ed;
  opacity: 1;
}
.two {
  display: grid;
  grid-template-columns: minmax(300px, 36%) 1fr;
  gap: 18px;
  align-items: start;
}
.two.staff {
  grid-template-columns: minmax(0, 0.92fr) minmax(0, 1.13fr);
}
.panel,
.stub {
  padding: clamp(18px, 2.2cqw, 30px);
  min-width: 0;
}
header,
.parcel,
.summary {
  justify-content: space-between;
  flex-wrap: wrap;
}
h2 svg {
  color: var(--accent);
  width: 19px;
}
small,
.muted {
  font-size: 12px;
  color: var(--muted);
}
.dates,
.slots {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 6px;
  margin: 20px 0 15px;
}
.dates button,
.slots button,
.parcel {
  padding: 12px 4px;
  border: 1px solid var(--line);
  border-radius: 12px;
  cursor: pointer;
  font-size: 12px;
}
.dates b,
.parcel small {
  display: block;
  margin-top: 4px;
}
.parcel.on,
.called {
  background: var(--soft);
  border-color: var(--accent);
  color: var(--accent);
}
.suggestion {
  color: var(--green);
  font-size: 13px;
  font-weight: 600;
  margin: 14px 0 5px;
}
.slots {
  grid-template-columns: repeat(auto-fit, minmax(105px, 1fr));
  gap: 9px;
}
.slots button {
  padding: 12px;
  text-align: left;
  background: var(--tint);
  border-color: transparent;
  border-radius: 14px;
}
.slots button:disabled,
.suggestion:disabled {
  opacity: 1;
  cursor: default;
}
.slots button.ended {
  opacity: 0.56;
}
.slots b {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 16px;
}
.slots i {
  display: block;
  margin-top: 8px;
  height: 3px;
  border-radius: 5px;
  background: var(--line);
}
em {
  display: block;
  height: 100%;
  border-radius: 5px;
}
.parcel {
  width: 100%;
  margin: 12px 0;
  justify-content: flex-start;
  padding: 12px;
  font-size: 14px;
  overflow-wrap: anywhere;
}
.parcel b,
.parcel svg {
  margin-left: auto;
}
.parcel input {
  accent-color: var(--accent);
  height: 17px;
  width: 17px;
}
.wide {
  width: 100%;
}
.summary {
  margin: 20px 0;
}
.visit {
  border: 1px solid var(--line);
  margin-top: 14px;
  border-radius: 14px;
  padding: 16px;
}
.visit header {
  justify-content: flex-start;
}
.visit strong {
  font-size: 22px;
}
.visit .badge {
  margin-left: auto;
}
.tools {
  flex-wrap: wrap;
  margin-top: 16px;
}
.stub {
  background: linear-gradient(var(--soft), transparent 220px), var(--paper);
}
.tear {
  border-block: 1px dashed var(--line);
  padding: 26px 0;
  margin: 20px 0;
  text-align: center;
}
.tear strong {
  font-size: 52px;
  letter-spacing: 0.1em;
}
.tear p {
  justify-content: center;
  overflow-wrap: anywhere;
  line-height: 1.6;
}
.guide p {
  margin: 22px 0;
}
.ticker .campus-sky {
  z-index: -2;
  --celestial: 69%;
  --line: 96%;
}
.ticker :deep(.scene-control) {
  position: absolute;
  right: 3%;
  top: 17px;
}
.branch-header,
.branch-title,
.actions,
.address,
.desk-hours {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
}
.branch-title {
  min-width: 0;
  gap: 16px;
}
.branch-title select {
  max-width: min(295px, 100%);
  height: 36px;
  font-weight: 500;
  font-size: 13px;
  border-radius: 99px;
  border: 0;
  padding-inline: 14px;
  box-shadow: var(--elevation);
}
.address {
  color: var(--accent);
  margin-bottom: 14px;
  overflow-wrap: anywhere;
}
.hours {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px;
}
.capacity {
  margin: 14px 0 7px;
}
.capacity b {
  color: var(--accent);
}
.parcel-tag {
  font-size: 13px;
  background: var(--tint);
  padding: 6px 10px;
  border-radius: 10px;
}
.queuesign {
  font-weight: 600;
  color: #fff;
  font-size: 17px;
  margin-right: 140px;
  overflow-wrap: anywhere;
}
.desk-hours {
  color: #dee9f9;
  font-size: 12px;
  margin-top: 5px;
  gap: 4px 12px;
}
.desk-hours span {
  padding-left: 12px;
  border-left: 1px solid #ffffff4d;
}
.totals {
  max-width: 60%;
  gap: clamp(22px, 6cqw, 86px);
  margin-top: 30px;
}
.totals > div {
  white-space: nowrap;
  font-size: 13px;
}
.totals p {
  color: #c6cfdf;
  font-size: 12px;
  margin-bottom: 6px;
}
.totals strong {
  letter-spacing: -0.045em;
  font-variant-numeric: tabular-nums;
  line-height: 1.1;
  font-size: clamp(31px, 4.5cqw, 54px);
  font-weight: 600;
}
.dates button {
  border-color: transparent;
  border-radius: 16px;
  color: var(--muted);
}
.dates b {
  color: var(--ink);
  font-size: 13px;
  letter-spacing: -0.025em;
}
.dates .on,
.dates .on b {
  color: white;
  background: var(--brand);
}
.dates button:not(.on):hover,
.slots button:enabled:not(.on):hover,
label.parcel:not(.on):hover {
  background: var(--tint);
}
.suggestion {
  border-radius: 12px;
  padding: 10px 12px;
  background: color-mix(in srgb, var(--green) 8%, transparent);
  flex-wrap: wrap;
  gap: 6px;
}
.suggestion small {
  font-weight: 400;
}
.calendar .muted {
  margin-top: 10px;
}
.slots .on {
  color: var(--accent);
  background: var(--soft);
  border-color: var(--accent);
}
.slots small {
  font-size: 11px;
}
.pick .empty .link {
  display: flex;
  align-items: center;
  gap: 4px;
  margin: 10px auto;
}
@container (max-width:830px) {
  .call {
    position: static;
    margin-top: 14px;
  }
  .pick {
    order: 2;
  }
  .calendar {
    order: 1;
  }
  .ticker :deep(.scene-control) {
    top: 11px;
    padding: 0;
  }
  .ticker .campus-sky {
    --celestial: 72%;
    --radius: 26px;
  }
  .ticker :deep(.scene-control span) {
    display: none;
  }
  .two,
  .two.staff {
    grid-template-columns: minmax(0, 1fr);
  }
  .queuesign {
    margin-right: 42px;
    font-size: 15px;
  }
  .totals {
    justify-content: space-between;
    max-width: 420px;
    gap: 8px;
    margin-top: 21px;
  }
  .totals strong {
    font-size: clamp(22px, 7cqw, 32px);
  }
  .ticker {
    padding: 19px;
  }
  .slots {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .slots button {
    padding: 9px 6px;
  }
  .dates {
    gap: 3px;
  }
  .dates b {
    font-size: 11px;
  }
  .dates button {
    padding: 10px 0;
    font-size: 11px;
    border-radius: 12px;
  }
}
@container (max-width:370px) {
  .desk-hours {
    font-size: 11px;
    gap: 4px 6px;
  }
  .desk-hours span {
    padding-left: 6px;
  }
  .totals > div {
    font-size: 11px;
  }
  .call .btn,
  .ghost {
    font-size: 12px;
    padding-inline: 10px;
  }
  .dates {
    gap: 1px;
  }
  .dates b {
    font-size: 10px;
  }
  .slots {
    gap: 6px;
  }
}
@media (max-width: 600px) {
  .actions {
    gap: 6px;
  }
  .branch-title {
    gap: 8px;
  }
  .branch-title select {
    max-width: min(53vw, 210px);
  }
}
</style>
