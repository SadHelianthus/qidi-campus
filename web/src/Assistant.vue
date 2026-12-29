<script setup lang="ts">
import OpsPanel, { type OpsResult } from './OpsPanel.vue'
import Dictation from './Dictation.vue'
import Modal from './Modal.vue'
import { openBox } from './station'
import { computed, ref, onMounted, nextTick, onUnmounted } from 'vue'
import {
  History,
  ArrowRightLeft,
  ChartNoAxesColumn,
  Boxes,
  ClipboardList,
  TriangleAlert,
  Trash2,
  Box,
  MapPin,
  Send,
  Square,
  BellRing,
  Sparkles,
  PackageSearch,
  Clock3,
  ChartSpline,
  FilePenLine,
  ArrowUp,
  ArrowUpRight,
  Plus,
  Copy,
  LockKeyhole,
  Truck,
  ScanLine,
} from '@lucide/vue'
import { api, dateTime, state, notify, go } from './store'
type Site = { id: number; name: string }
type Target = {
  tracking: string
  id: number
  carrier: string
  shelf: string
  owner: number
  site: number
  station: string
  name: string
  username: string
  automatic: boolean
}
type Answer = {
  ops?: OpsResult
  graph: { label: string; received: number; picked: number }[]
  site?: number
  station?: string
  recipient?: number
  cards: {
    station?: string
    site?: number
    tracking: string
    id: number
    shelf: string
    status: string
    carrier: string
    stored: boolean
    late: boolean
  }[]
  targets: Target[]
  filter?: string
  historic?: boolean
  sent?: number
  question: string
  answer: string
  intent: string
  at: string
  facts: string[]
  generated: boolean
}
const business = ref(state.admin && !String(state.focus).startsWith('remind:'))
const analyses = [
  [ChartNoAxesColumn, '负荷与排班', '今天哪个驿站最忙，该怎么安排人员？'],
  [Boxes, '库存对比', '对比库存和库位使用率'],
  [ClipboardList, '每日简报', '生成今天的运营简报'],
  [ArrowRightLeft, '调拨草案', '根据容量预警生成调拨草案'],
  [TriangleAlert, '异常分析', '未结异常有哪些原因？'],
  [Sparkles, '综合研判', '今天有什么需要优先关注？'],
] as const
const prompts = state.admin
  ? ([
      [ChartSpline, '预测客流', '明天下午有多少人来取件？'],
      [BellRing, '超期提醒', '为超期包裹拟一份催取提醒'],
      [PackageSearch, '运营日报', '生成今天的日报，检查是否会满仓'],
      [FilePenLine, '拟公告', '起草一份包裹及时领取的公告'],
    ] as const)
  : ([
      [PackageSearch, '找包裹', '我的快递放在哪里？'],
      [Truck, '算运费', '寄 3 公斤的包裹需要多少钱？'],
      [ScanLine, '授权代取', '如何让同学帮我代取？'],
      [Clock3, '查时间', '驿站的营业时间是什么？'],
    ] as const)
type Thread = { id: string; messages: Answer[] }
let session = crypto.randomUUID() as string
const voice = ref(false),
  partial = ref(''),
  history = ref<Thread[]>([]),
  drawer = ref(false),
  proposal = ref<Answer>(),
  sending = ref(false),
  body = ref(''),
  targets = ref<Target[]>([]),
  deleting = ref(''),
  draftError = ref('')
const sites = ref<Site[]>([])
const focus = /^remind:(\d+)$/.exec(String(state.focus))
const studioQuestion =
  state.admin && String(state.focus).startsWith('studio:') ? String(state.focus).slice(7).trim() : ''
const opsFocus = /^ops:(\d+)$/.exec(String(state.focus))
const selectedSite = ref(Number(focus?.[1] || opsFocus?.[1]) || 0)
const narrowSite = ref(0)
const narrowOwner = ref(0)
const matching = computed(
  () =>
    proposal.value?.targets.filter(
      (t) =>
        (!narrowSite.value || t.site === narrowSite.value) &&
        (!narrowOwner.value || t.owner === narrowOwner.value),
    ) ?? [],
)
const stations = computed(() => [...new Map(proposal.value?.targets.map((t) => [t.site, t.station]))])
const students = computed(() => [
  ...new Map(
    proposal.value?.targets
      .filter((t) => !narrowSite.value || t.site === narrowSite.value)
      .map((t) => [t.owner, t.name + ' · ' + t.username]),
  ),
])
const owners = computed(() => new Set(targets.value.map((t) => t.owner)).size)
function selectMatching() {
  targets.value = matching.value.slice()
  draftError.value = ''
}
function selectStation() {
  narrowOwner.value = 0
  selectMatching()
}
const peak = (item: Answer) => Math.max(1, ...item.graph.flatMap((v) => [v.received, v.picked]))
let request: AbortController | undefined
onUnmounted(() => request?.abort())
async function historyList() {
  try {
    history.value = await api<Thread[]>('/assistant/history')
    drawer.value = true
  } catch (e) {
    notify((e as Error).message, 'error')
  }
}
function resume(t: Thread) {
  session = t.id
  selectedSite.value = 0
  chat.value = t.messages
  drawer.value = false
  scroll()
}
async function forget(id: string) {
  if (deleting.value !== id) {
    deleting.value = id
    return
  }
  try {
    await api('/assistant/history/' + id, 'DELETE')
    history.value = history.value.filter((h) => h.id !== id)
    deleting.value = ''
    if (session === id) clearChat()
  } catch (e) {
    notify((e as Error).message, 'error')
  }
}
function preview(item: Answer) {
  proposal.value = item
  narrowSite.value = 0
  selectStation()
  draftError.value = ''
  body.value = '同学你好，你的包裹入库已超过 72 小时。请在营业时间内凭取件码领取，如有困难可授权同学代取。'
}
async function confirm() {
  if (!proposal.value || !targets.value.length || sending.value) return
  sending.value = true
  draftError.value = ''
  try {
    const res = await api<{ sent: number }>('/assistant/reminders', 'POST', {
      body: body.value,
      targets: targets.value,
    })
    proposal.value.sent = res.sent
    proposal.value = undefined
    notify('已发送 ' + res.sent + ' 条站内提醒')
  } catch (e) {
    draftError.value = (e as Error).message
  } finally {
    sending.value = false
  }
}
function discard() {
  if (!sending.value) proposal.value = undefined
}
const ready = ref(false),
  chat = ref<Answer[]>([]),
  text = ref(''),
  pending = ref(''),
  end = ref<HTMLDivElement>()
onMounted(async () => {
  try {
    const status = await api<{ available: boolean; voice: boolean; sites: Site[] }>('/assistant')
    ready.value = status.available
    voice.value = status.voice
    sites.value = status.sites
    if (studioQuestion && state.admin) {
      await ask(studioQuestion)
    } else if (opsFocus && state.admin) {
      if (selectedSite.value && !sites.value.some((s) => s.id === selectedSite.value))
        throw new Error('站点已变更，请重新选择')
      await ask(selectedSite.value ? '生成本站运营简报' : '生成全校运营简报')
    } else if (focus && state.admin) {
      const station = status.sites.find((s) => s.id === selectedSite.value)
      if (!station) throw new Error('站点已变更，请重新选择')
      await ask('为所选站点的超期包裹拟定催取提醒')
    }
  } catch (e) {
    notify((e as Error).message, 'error')
  }
})
async function scroll(focusOps = false) {
  await nextTick()
  const el = end.value?.parentElement
  if (!el) return
  el.scrollTop = el.scrollHeight
  if (focusOps) {
    const start = el.querySelector('article:last-of-type')?.getBoundingClientRect()
    if (start) el.scrollTop += Math.min(0, start.top - el.getBoundingClientRect().top - 8)
  }
}
async function ask(input: string, context = chat.value.at(-1), site = selectedSite.value) {
  const question = input.trim()
  if (!question || pending.value) return
  text.value = ''
  pending.value = question
  scroll()
  try {
    partial.value = ''
    request = new AbortController()
    const previous = chat.value
      .slice(-3)
      .map((a) => a.question)
      .join('\n')
      .slice(-700)
    const response = await fetch('/api/assistant/stream', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      signal: AbortSignal.any([request.signal, AbortSignal.timeout(95000)]),
      body: JSON.stringify({
        question,
        previous,
        filter: context?.filter,
        site: site || undefined,
        thread: session,
      }),
    })
    if (!response.ok || !response.body) throw new Error('无法连接助手，请刷新页面重试')
    const reader = response.body.pipeThrough(new TextDecoderStream()).getReader()
    let buffer = '',
      finished = false
    while (true) {
      const { value, done } = await reader.read()
      if (done) break
      const pieces = (buffer + value).split('\n')
      buffer = pieces.pop()!
      for (const line of pieces) {
        if (!line) continue
        const event = JSON.parse(line)
        if (event.error) throw new Error(event.error)
        if (event.delta) {
          partial.value += event.delta
          void scroll()
        }
        if (event.final) {
          chat.value.push(event.final)
          finished = true
        }
      }
    }
    if (!finished) throw new Error('回答已中断，请重新提问')
  } catch (e) {
    if (!request?.signal.aborted) notify((e as Error).message, 'error')
    text.value = question
  } finally {
    pending.value = ''
    scroll(!!chat.value.at(-1)?.ops)
  }
}
function key(e: KeyboardEvent) {
  if (!e.isComposing && !e.shiftKey) {
    e.preventDefault()
    ask(text.value)
  }
}
async function copy(reply: string) {
  try {
    await navigator.clipboard.writeText(reply)
    notify('回答已复制')
  } catch {
    notify('请选中文字复制', 'error')
  }
}
function clearChat() {
  session = crypto.randomUUID()
  selectedSite.value = 0
  chat.value = []
  text.value = ''
}
</script>
<template>
  <section class="assistant card">
    <header>
      <span :class="{ ready }"><i></i>{{ ready ? '本地千问 · Qwen2.5 1.5B' : '本地数据查询' }}</span>
      <div class="head-actions">
        <button
          class="studio-link"
          aria-label="智能运营"
          title="智能运营"
          :disabled="!!pending"
          v-if="state.admin"
          @click="go('insights', 'studio')"
        >
          <ChartSpline :size="17" /><b>智能运营</b>
        </button>
        <button
          class="icon-btn"
          :disabled="!!pending"
          aria-label="历史对话"
          title="历史对话"
          @click="historyList"
        >
          <History :size="18" /></button
        ><button class="btn small" :disabled="!!pending" @click="clearChat">
          <Plus :size="16" />新对话
        </button>
      </div>
    </header>
    <div v-if="!chat.length && !pending" class="hello" :class="{ business: state.admin }">
      <img class="orbit" src="./art/flight.svg" alt="" />
      <h1>{{ state.user.name }}，想了解什么？</h1>
      <p>
        {{
          state.admin
            ? business
              ? '默认汇总全校数据，选择站点可单独分析。'
              : '按校区、站点或学生姓名查件，或查看客流预测。'
            : '查找包裹、估算运费，或了解取件流程。'
        }}
      </p>
      <div v-if="state.admin" class="mode-switch" role="group" aria-label="助手问题分类">
        <button :aria-pressed="business" @click="business = true">运营分析</button>
        <button :aria-pressed="!business" @click="business = false">常用查询</button>
      </div>
      <div class="suggestions" :class="{ analytics: business }">
        <button
          v-for="([icon, label, q], i) in business ? analyses : prompts"
          :key="q"
          @click="ask(q)"
          :style="{ '--tone': ['#007aff', '#685bda', '#18a98b', '#aa56c6', '#ec7241', '#7756ec'][i] }"
        >
          <b><component :is="icon" :size="19" />{{ label }}<ArrowUpRight :size="16" /></b>{{ q }}
        </button>
      </div>
    </div>
    <div class="thread" v-else>
      <article v-for="(item, i) in chat" :key="i">
        <p class="question">{{ item.question }}</p>
        <div class="author">
          <Sparkles :size="18" />栖递助手
          <small
            >{{ item.ops?.model ? '千问研判 · ' : item.generated ? '本地千问 · ' : ''
            }}{{ item.intent }}　{{ dateTime(item.at) }}</small
          ><button class="icon-btn" @click="copy(item.answer)" aria-label="复制回答">
            <Copy :size="15" />
          </button>
        </div>
        <div class="answer">{{ item.answer }}</div>
        <small v-if="item.historic" class="muted">历史快照 · 如需最新数据，请重新提问</small>
        <button
          v-if="state.admin && item.site && ['客流估算', '运营日报'].includes(item.intent)"
          class="link insight-link"
          @click="go('insights', 'site:' + item.site)"
        >
          查看运营洞察<ArrowUpRight :size="15" />
        </button>
        <button
          class="link insight-link"
          v-if="state.admin && item.intent === '到件与排班预测'"
          @click="go('insights', 'studio')"
        >
          查看全校日报和排班建议<ArrowUpRight :size="15" />
        </button>
        <OpsPanel
          v-if="item.ops && state.admin"
          :key="item.at"
          :ops="item.ops"
          :intent="item.intent"
          :historic="item.historic"
          :pending="!!pending"
          @query="(q, site) => ask(q, item, site)"
          @refresh="ask(item.question, item, item.site || 0)"
        />
        <div v-if="item.graph.length" class="chart">
          <b>近 7 天包裹流量</b><small>入库 <em></em>　取件 <em></em></small>
          <div class="bars">
            <div
              v-for="pt in item.graph"
              :key="pt.label"
              :title="pt.label + ' 入库 ' + pt.received + ' 件，取件 ' + pt.picked + ' 件'"
            >
              <div>
                <i :style="{ height: (pt.received / peak(item)) * 100 + '%' }"></i
                ><i :style="{ height: (pt.picked / peak(item)) * 100 + '%' }"></i>
              </div>
              <small>{{ pt.label }}</small>
            </div>
          </div>
        </div>
        <div class="package-list" v-if="item.cards.length">
          <div class="package" v-for="p in item.cards" :key="p.id">
            <button @click="openBox(p.id)">
              <Box :size="17" /><span
                >{{ p.tracking }}<small>{{ p.carrier }} · {{ p.status }} {{ p.shelf }}</small
                ><small v-if="p.station">{{ p.station }}</small></span
              >
            </button>
            <button
              v-if="p.stored && state.admin"
              class="link"
              @click="go('warehouse', 'site:' + (p.site || 1) + ':' + p.id)"
            >
              <MapPin :size="14" />定位
            </button>
          </div>
        </div>
        <button v-if="item.targets.length && !item.sent" class="btn primary" @click="preview(item)">
          <BellRing :size="16" />核对提醒 · {{ item.targets.length }} 件
        </button>
        <p v-if="item.sent" class="muted">已发送 {{ item.sent }} 条站内提醒</p>
        <button
          v-if="item.intent === '超期件' && state.admin && !item.historic"
          class="btn small"
          @click="ask('给这些包裹拟定催取提醒', item, item.site || 0)"
        >
          生成提醒方案
        </button>

        <button
          v-if="['超期件', '待取包裹'].includes(item.intent) && !item.site && !item.recipient"
          class="link"
          @click="go('parcels', item.intent === '超期件' ? 'overdue' : 'stored')"
        >
          查看对应列表 <ArrowUpRight :size="14" />
        </button>
        <details v-if="item.facts.length">
          <summary>查询依据 · {{ item.station || (state.admin ? '全站' : '仅本人') }}</summary>
          <p v-for="f in item.facts" :key="f">{{ f }}</p>
        </details>
      </article>
      <template v-if="pending"
        ><p class="question">{{ pending }}</p>
        <div class="author"><Sparkles :size="18" />栖递助手</div>
        <div class="typing" aria-live="polite">{{ partial || '正在本机处理…' }}</div></template
      >
      <div ref="end"></div>
    </div>
    <footer>
      <form @submit.prevent="ask(text)">
        <textarea
          v-model="text"
          maxlength="360"
          rows="2"
          placeholder="向栖递助手提问…"
          aria-label="问题"
          @keydown.enter="key"
        ></textarea>
        <div>
          <label class="choose-site" v-if="sites.length > 1"
            ><MapPin :size="15" /><select
              v-model="selectedSite"
              :disabled="!!pending"
              aria-label="助手默认站点"
            >
              <option :value="0">自动识别站点</option>
              <option v-for="s in sites" :key="s.id" :value="s.id">{{ s.name }}</option>
            </select></label
          >
          <span class="privacy"><LockKeyhole :size="14" />仅在本机处理</span
          ><button v-if="pending" type="button" aria-label="停止生成" @click="request?.abort()">
            <Square :size="15" /></button
          ><template v-else
            ><Dictation :available="voice" @transcript="text = (text + $event).slice(0, 360)" /><button
              class="send"
              :disabled="!text.trim() || !!pending"
              aria-label="发送问题"
            >
              <ArrowUp :size="19" /></button
          ></template>
        </div>
      </form>
      <p>最近 80 条问答保存在本机。生成内容请核实，发送通知需确认。</p>
    </footer>
  </section>
  <Modal v-if="drawer" title="历史对话" @close="drawer = false">
    <p v-if="!history.length" class="empty">还没有保存的对话</p>
    <div class="session" v-for="t in history" :key="t.id">
      <button @click="resume(t)">
        <b>{{ t.messages[0].question }}</b><small
          >{{ dateTime(t.messages.at(-1)!.at) }} · {{ t.messages.length }} 轮</small
        >
      </button>
      <button class="link" aria-label="删除对话" @click="forget(t.id)">
        <Trash2 :size="16" />{{ deleting === t.id ? '确认删除' : '' }}
      </button>
    </div>
  </Modal>
  <Modal v-if="proposal" title="确认发送站内提醒" :width="610" @close="discard">
    <div class="confirm-reminders">
      <p>每件一条站内消息，正文前自动附上运单号、站点和货位。</p>
      <div class="narrow">
        <select
          aria-label="按站点筛选收件人"
          v-model="narrowSite"
          @change="selectStation"
          :disabled="sending"
        >
          <option :value="0">本批全部站点</option>
          <option v-for="[id, label] in stations" :key="id" :value="id">{{ label }}</option>
        </select>
        <select
          aria-label="按学生筛选收件人"
          v-model="narrowOwner"
          @change="selectMatching"
          :disabled="sending"
        >
          <option :value="0">本批全部学生</option>
          <option v-for="[id, label] in students" :key="id" :value="id">{{ label }}</option>
        </select>
      </div>
      <div class="selection">
        <b>已选 {{ owners }} 人 · {{ targets.length }} 件</b>
        <button
          class="link"
          :disabled="sending"
          @click="targets.length === matching.length ? (targets = []) : selectMatching()"
        >
          {{ targets.length === matching.length ? '取消全选' : '全选当前列表' }}
        </button>
      </div>
      <div class="targets">
        <label v-for="p in matching" :key="p.id">
          <input type="checkbox" v-model="targets" :value="p" :disabled="sending" />
          <span
            ><b>{{ p.name }} · {{ p.username }}</b
            ><small>{{ p.station }} · {{ p.shelf }}</small
            ><small>{{ p.carrier }} · {{ p.tracking }}</small></span
          >
          <em v-if="p.automatic">今日已自动提醒</em>
        </label>
      </div>
      <label class="field"
        >通知正文<textarea v-model.trim="body" maxlength="240" :disabled="sending"></textarea>
      </label>
      <p v-if="targets.length" class="preview">
        <b>首条预览</b>{{ targets[0].tracking }} · {{ targets[0].station }} · {{ targets[0].shelf }} ·
        {{ body }}
      </p>
      <p role="alert" v-if="draftError" class="error">{{ draftError }}</p>
    </div>
    <template #footer>
      <button class="btn" @click="discard" :disabled="sending">取消</button>
      <button
        class="btn primary"
        :disabled="sending || !targets.length || body.length < 4"
        @click="confirm"
      >
        <Send :size="15" />确认发送 {{ targets.length }} 条
      </button>
    </template>
  </Modal>
</template>
<style scoped>
.assistant {
  height: calc(100dvh - var(--top) - 50px);
  min-height: 580px;
  background:
    radial-gradient(ellipse 40% 53% at 38% 18%, #e3f2ff99, transparent),
    radial-gradient(ellipse 40% 45% at 67% 28%, #f0ebffa6, transparent), var(--paper);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
header,
.author,
.suggestions b,
header span,
form div,
form button {
  display: flex;
  align-items: center;
  gap: 9px;
}
header {
  padding: 18px 22px;
  justify-content: space-between;
}
header span {
  font-size: 12px;
  color: light-dark(#62697b, var(--secondary));
}
i {
  border-radius: 50%;
  background: #c3c6cf;
  width: 7px;
  height: 7px;
}
.ready i {
  background: var(--green);
  box-shadow: 0 0 0 4px color-mix(in srgb, var(--green) 12%, transparent);
}
.hello,
.thread,
footer {
  width: min(760px, 92%);
  margin: 0 auto;
}
.hello {
  text-align: center;
  margin: auto;
  overflow: auto;
  padding: 15px 5px;
}
.orbit {
  display: block;
  margin: 0 auto 15px;
  width: 215px;
  max-width: 65%;
  filter: drop-shadow(0 9px 10px #3463f630);
}
.hello h1 {
  font-size: clamp(24px, 2.55vw, 39px);
  letter-spacing: -0.026em;
  overflow-wrap: anywhere;
}
.hello p,
footer p {
  color: var(--muted);
  margin-top: 10px;
}
.suggestions {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  margin-top: 32px;
}
.suggestions button {
  background: #ffffffc9;
  border: 1px solid var(--line);
  box-shadow: var(--elevation);
  text-align: left;
  color: var(--muted);
  font-size: 13px;
  border-radius: 17px;
  padding: 18px 20px;
}
.suggestions button:hover {
  border-color: var(--tone);
  transform: translateY(-2px);
  box-shadow: var(--elevation);
}
.suggestions b {
  color: var(--ink);
  margin-bottom: 9px;
  font-size: 15px;
}
.suggestions svg,
.author svg:first-child {
  color: var(--tone, var(--accent));
}
.suggestions svg:last-child {
  margin-left: auto;
  color: light-dark(#9da2b0, var(--muted));
}
footer {
  padding: 14px 0 20px;
  text-align: center;
  font-size: 12px;
}
form {
  background: light-dark(white, var(--paper));
  padding: 13px 16px 10px;
  box-shadow:
    0 8px 32px #142d380c,
    0 1px 6px #142d3805;
  border-radius: 21px;
  border: 1px solid var(--stroke);
}
form:focus-within {
  border-color: var(--brand);
  box-shadow:
    0 0 0 3px #007aff14,
    0 7px 24px #1c2a450a;
}
form div {
  color: var(--muted);
}
form textarea {
  border: 0;
  box-shadow: none;
  min-height: 40px;
  height: 48px;
  resize: none;
  padding: 0;
  font-size: 15px;
}
form button {
  margin-left: auto;
  background: #0071e3;
  border-radius: 12px;
  color: white;
  padding: 8px;
}
.thread {
  flex: 1;
  overflow: auto;
  padding: 12px 3%;
  overflow-wrap: anywhere;
}
.question {
  margin: 10px 0 20px auto;
  background: light-dark(var(--soft), var(--tint));
  border-radius: 17px 17px 4px 17px;
  padding: 12px 16px;
  max-width: 84%;
  width: fit-content;
}
.author {
  font-weight: 650;
}
.author small {
  color: var(--muted);
  font-weight: 400;
}
.author button {
  margin-left: auto;
}
.answer {
  line-height: 1.65;
  white-space: pre-wrap;
  margin: 10px 0;
}
details {
  font-size: 13px;
  color: light-dark(#737988, var(--muted));
  margin: 14px 0 22px;
  line-height: 1.9;
}
summary {
  cursor: pointer;
}
@media (max-width: 580px) {
  .suggestions {
    gap: 7px;
    margin-top: 18px;
  }
  .suggestions button {
    padding: 12px;
    font-size: 12px;
  }
  .suggestions b {
    font-size: 13px;
  }
  .orbit {
    width: 166px;
  }
  .hello p {
    font-size: 12px;
  }
  header {
    padding: 13px;
  }
  .hello h1 {
    font-size: 20px;
  }
  footer p {
    font-size: 11px;
  }
}

.head-actions,
.package,
.package button,
.session,
.targets label {
  display: flex;
  align-items: center;
  gap: 10px;
}
.typing {
  white-space: pre-wrap;
  line-height: 1.8;
  margin: 12px 0;
}
.typing:after {
  content: '';
  display: inline-block;
  background: var(--accent);
  width: 6px;
  height: 14px;
  animation: pulse 0.8s alternate infinite;
}
@keyframes pulse {
  to {
    opacity: 0.3;
  }
}
.orbit {
  animation: breathe 4.5s ease-in-out infinite alternate;
}
@keyframes breathe {
  to {
    transform: translateY(-5px) rotate(2deg);
  }
}
form .send {
  margin-left: 0;
}
.package-list {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(255px, 100%), 1fr));
  gap: 8px;
  margin: 12px 0;
}
.package,
.session,
.chart {
  padding: 13px;
  background: var(--tint);
  border: 1px solid var(--line);
  border-radius: 12px;
}
.package,
.session {
  justify-content: space-between;
  min-width: 0;
  font-size: 13px;
}
.package button:first-child,
.session button:first-child {
  text-align: left;
  min-width: 0;
  overflow-wrap: anywhere;
}
.package small,
.session small {
  display: block;
  color: var(--muted);
  margin-top: 3px;
}
.package svg {
  color: var(--accent);
}
.chart {
  margin: 14px 0;
}
.chart > small {
  float: right;
}
.chart i,
.chart em {
  display: inline-block;
  background: #007aff;
  width: 9px;
  height: 9px;
  border-radius: 3px;
}
.chart i + i,
.chart em + em {
  background: #7366e5;
}
.bars,
.bars > div > div {
  display: flex;
  align-items: flex-end;
  justify-content: space-around;
}
.bars > div {
  text-align: center;
}
.bars > div > div {
  gap: 4px;
  justify-content: center;
  height: 100px;
}
.bars {
  margin-top: 14px;
}
.bars small {
  color: var(--muted);
  font-size: 11px;
}
.session {
  margin: 8px 0;
}
.targets {
  max-height: 245px;
  overflow: auto;
  margin: 14px 0;
}
.targets label {
  padding: 9px;
  border-bottom: 1px solid var(--line);
  font-size: 13px;
}
.targets input {
  height: 16px;
  width: 16px;
  accent-color: var(--accent);
}
form textarea {
  background: transparent;
}
.thread article {
  padding-bottom: 20px;
}
@media (max-width: 580px) {
  .author small {
    font-size: 10px;
  }
  .head-actions {
    gap: 1px;
  }
  .head-actions .btn {
    padding: 6px;
    font-size: 11px;
  }
  .assistant header {
    padding: 10px;
  }
  .assistant header span {
    font-size: 10px;
  }
  .assistant {
    min-height: 490px;
  }
  .bars i {
    width: 6px;
  }
  .bars small {
    font-size: 9px;
  }
  form div {
    gap: 4px;
    font-size: 10px;
  }
}
@media (max-height: 760px) {
  .orbit {
    width: 138px;
    margin-bottom: 6px;
  }
  .suggestions {
    margin-top: 18px;
  }
  .suggestions button {
    padding-block: 12px;
  }
  .hello {
    padding-block: 8px;
  }
  .hello h1 {
    font-size: clamp(20px, 2vw, 27px);
  }
}
@media (max-width: 390px) {
  .suggestions button {
    padding: 12px 10px;
  }
}

.choose-site,
.privacy,
.selection {
  display: flex;
  align-items: center;
  gap: 6px;
}
.choose-site {
  min-width: 0;
  max-width: 55%;
  color: var(--accent);
}
.choose-site select {
  font-size: 13px;
  height: 30px;
  border: 0;
  max-width: 100%;
  padding-inline: 2px;
  background: transparent;
  color: inherit;
}
.choose-site + .privacy {
  margin-left: 5px;
  padding-left: 13px;
  border-left: 1px solid var(--line);
}
.narrow {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin: 16px 0;
}
.confirm-reminders > p:first-child,
.preview {
  font-size: 13px;
  color: var(--muted);
  line-height: 1.65;
}
.preview {
  background: var(--tint);
  padding: 12px 15px;
  border-radius: 14px;
  overflow-wrap: anywhere;
  margin-top: 13px;
}
.preview b,
.targets small {
  display: block;
}
.preview b {
  color: var(--ink);
  margin-bottom: 4px;
}
.targets {
  margin: 4px 0 16px;
  max-height: min(230px, 28dvh);
}
.targets label {
  cursor: pointer;
  padding: 10px 4px;
  gap: 12px;
}
.targets small {
  font-size: 12px;
  color: var(--muted);
}
.targets span {
  overflow-wrap: anywhere;
}
.targets em {
  font-size: 11px;
  font-style: normal;
  margin-left: auto;
  color: var(--muted);
  flex-shrink: 0;
}
.targets input {
  flex-shrink: 0;
}
.selection {
  justify-content: space-between;
  font-size: 13px;
}
.insight-link {
  font-size: 13px;
  margin: 6px 0 12px;
}
@media (max-width: 600px) {
  .choose-site + .privacy {
    display: none;
  }
  .choose-site {
    max-width: 65%;
  }
  .assistant {
    height: calc(100dvh - var(--top) - 107px - env(safe-area-inset-bottom));
  }
  .narrow {
    gap: 6px;
  }
  .narrow select {
    padding-inline: 6px;
    font-size: 12px;
  }
  .targets em {
    max-width: 48px;
  }
}

.business .orbit {
  width: 105px;
  margin-bottom: 6px;
}
.business h1 {
  font-size: clamp(22px, 2.2vw, 32px);
}
.mode-switch {
  display: flex;
  gap: 3px;
  padding: 4px;
  margin: 20px auto 0;
  width: fit-content;
  background: var(--tint);
  border: 1px solid var(--line);
  border-radius: 22px;
}
.mode-switch button {
  border-radius: 20px;
  padding: 7px 18px;
  font-size: 13px;
  color: var(--muted);
}
.mode-switch button[aria-pressed='true'] {
  background: var(--paper);
  color: var(--ink);
  font-weight: 580;
  box-shadow: 0 2px 7px #21324a13;
}
.business .suggestions {
  margin-top: 15px;
}
.suggestions.analytics {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.analytics button {
  box-shadow: 0 3px 8px #20385d06;
  border-radius: 19px;
  background: light-dark(#ffffffea, var(--tint));
  padding: 16px;
  line-height: 1.45;
}
.analytics b {
  letter-spacing: -0.02em;
}
@media (max-width: 720px) {
  .suggestions.analytics {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .business .orbit {
    width: 75px;
  }
  .mode-switch {
    margin-top: 14px;
  }
  .analytics button {
    padding: 12px;
    font-size: 12px;
  }
  .analytics b {
    gap: 4px;
  }
}
@media (max-width: 390px), (max-height: 730px) {
  .business .orbit {
    display: none;
  }
  .analytics b svg:last-child {
    display: none;
  }
  .analytics button {
    padding: 9px 10px;
  }
}
.studio-link {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 8px 12px;
  border-radius: 30px;
  font-size: 13px;
  color: var(--accent);
  background: var(--soft);
}
.studio-link b {
  font-weight: 550;
}
@media (max-width: 540px) {
  .studio-link b {
    display: none;
  }
  .studio-link {
    padding: 8px;
  }
}
</style>
