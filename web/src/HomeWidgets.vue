<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  ArrowDownRight,
  ArrowUpRight,
  ChevronLeft,
  ChevronRight,
  Check,
  LayoutGrid,
  GripHorizontal,
  Pencil,
  RotateCcw,
  PackagePlus,
  PackageCheck,
  PackageOpen,
  Truck,
} from '@lucide/vue'
import { go, notify, state } from './store'
import Portal from './Portal.vue'
import RollingNumber from './RollingNumber.vue'
import Spark from './Spark.vue'

const metrics = computed(() => {
  const { stats: s, trend: t } = state.report!
  let n = s.awaiting
  const stock = [...t]
    .reverse()
    .map((day) => {
      const end = n
      n -= day.received - day.picked - day.closed
      return end
    })
    .reverse()
  return {
    received: {
      icon: PackagePlus,
      color: '#1579ed',
      value: s.receivedToday,
      change: s.receivedChange,
      series: t.map((i) => i.received),
    },
    collected: {
      icon: PackageCheck,
      color: '#23a77c',
      value: s.pickedToday,
      change: s.pickedChange,
      series: t.map((i) => i.picked),
    },
    stored: {
      icon: PackageOpen,
      color: '#8162d9',
      value: s.awaiting,
      change: s.awaitingChange,
      series: stock,
    },
    today: {
      icon: Truck,
      color: '#ef923d',
      value: s.todayOrders,
      change: s.orderChange,
      series: t.map((i) => i.orders),
    },
  }
})
const labels = {
  received: '今日入库',
  collected: '今日取件',
  stored: '在库待取',
  today: '今日寄件',
  command: '指挥中心',
  insights: '运营洞察',
  team: '排班绩效',
  lab: '调度实验室',
}
type Key = keyof typeof labels
type Metric = keyof typeof metrics.value
const ids = Object.keys(labels) as Key[]
const sizes = ['标准', '宽版', '大号']
type Tile = { id: Key; size: number; hidden?: boolean }
const defaults = () => ids.map((id) => ({ id, size: 0 }))
const key = 'qidi.widgets.v1.' + state.user.id
function saved(): Tile[] {
  try {
    const data = JSON.parse(localStorage.getItem(key) || 'null')
    if (
      Array.isArray(data) &&
      data.length === ids.length &&
      data.some((x) => !x.hidden) &&
      ids.every((id) => data.some((x) => x.id === id && Number.isInteger(x.size) && sizes[x.size]))
    )
      return data
  } catch {
    /* Private browsing and malformed saved layouts use the standard grid. */
  }
  return defaults()
}
const components = ref<Tile[]>(saved())
const cards = computed(() =>
  components.value
    .filter((t) => !t.hidden)
    .map((t) =>
      t.id === 'command' || t.id === 'lab' || t.id === 'team' || t.id === 'insights'
        ? ({ ...t, portal: t.id, metric: null } as const)
        : ({ ...t, portal: null, metric: metrics.value[t.id as Metric] } as const),
    ),
)
const editing = ref(false)
const hint = ref('')
const grid = ref<HTMLElement>()
const held = ref<Key>()

function start() {
  editing.value = true
  hint.value = ''
}
function finish(save: boolean) {
  if (save) {
    try {
      localStorage.setItem(key, JSON.stringify(components.value))
    } catch {
      notify('此浏览器无法保存布局，本次调整仅在当前页面生效', 'error')
    }
  } else components.value = saved()
  release()
  editing.value = false
}
function resize(index: number) {
  const item = components.value.find((t) => t.id === cards.value[index].id)!
  item.size = (item.size + 1) % sizes.length
  hint.value = labels[item.id] + '已调整为' + sizes[item.size]
}
function move(from: number, to: number) {
  if (from === to || from < 0 || to < 0 || to >= cards.value.length) return
  const source = components.value.findIndex((t) => t.id === cards.value[from].id)
  const dest = components.value.findIndex((t) => t.id === cards.value[to].id)
  const [item] = components.value.splice(source, 1)
  components.value.splice(dest, 0, item)
  hint.value = labels[item.id] + '已移至第 ' + (to + 1) + ' 位'
}
function preset(which: 'operations' | 'intake') {
  const first: Key[] =
    which === 'operations'
      ? ['command', 'insights', 'lab', 'team']
      : ['received', 'collected', 'stored', 'today']
  components.value = [...first, ...ids.filter((id) => !first.includes(id))].map((id, i) => ({
    id,
    size: i < 2 ? 1 : 0,
  }))
}
let pointer: number | undefined
let slots: DOMRect[] = []
let original: Tile[] = []
// Measure the slots once. Moving the order under the pointer must not make the
// destination oscillate when the displaced card has a different span.
function grab(e: PointerEvent, id: Key) {
  if (!e.isPrimary || e.button !== 0 || !grid.value) return
  grid.value.setPointerCapture(e.pointerId)
  pointer = e.pointerId
  original = components.value.slice()
  slots = Array.from(grid.value.querySelectorAll('[data-widget]'), (n) => {
    const r = n.getBoundingClientRect()
    return new DOMRect(r.left + scrollX, r.top + scrollY, r.width, r.height)
  })
  held.value = id
}
function drag(e: PointerEvent) {
  if (pointer !== e.pointerId || !held.value) return
  const x = e.pageX,
    y = e.pageY
  const i = slots.findIndex((r) => x > r.left - 5 && x < r.right + 5 && y > r.top - 5 && y < r.bottom + 5)
  if (i < 0) return
  move(
    cards.value.findIndex((t) => t.id === held.value),
    i,
  )
}
function drop(e: PointerEvent) {
  if (e.pointerId !== pointer) return
  drag(e)
  release()
}
function cancelDrag() {
  if (pointer !== undefined) components.value = original
  release()
}
function release() {
  held.value = undefined
  pointer = undefined
  original = []
  slots = []
}
</script>
<template>
  <div
    class="metrics"
    :class="{ editing }"
    ref="grid"
    @pointermove="drag"
    @pointerup="drop"
    @pointercancel="cancelDrag"
    @lostpointercapture="cancelDrag"
    @keydown.esc="editing && finish(false)"
  >
    <header class="overview">
      <h2>{{ editing ? '编辑组件' : '今日概览' }}</h2>
      <div v-if="editing" class="options">
        <button @click="components = defaults()"><RotateCcw :size="14" />重置</button>
        <button @click="finish(false)">取消</button>
        <button class="done" @click="finish(true)"><Check :size="15" />完成</button>
      </div>
      <button v-else @click="start"><Pencil :size="14" />编辑组件</button>
    </header>
    <p class="help" v-if="editing">按住手柄拖动排序，也可以使用箭头移动。点尺寸切换标准、宽版和大号。</p>
    <div v-if="editing" class="arrange">
      <div>
        <b>组合</b><button @click="preset('operations')">运营优先</button
        ><button @click="preset('intake')">收件优先</button>
      </div>
      <div>
        <b>显示</b
        ><button
          v-for="tile in components"
          :key="tile.id"
          :aria-pressed="!tile.hidden"
          :disabled="!tile.hidden && cards.length === 1"
          @click="tile.hidden = !tile.hidden"
        >
          {{ labels[tile.id] }}
        </button>
      </div>
    </div>
    <span class="assist" role="status">{{ hint }}</span>
    <TransitionGroup name="tile">
      <article
        v-for="(w, i) in cards"
        :key="w.id"
        :data-widget="w.id"
        :data-size="w.size"
        :class="{ held: held === w.id }"
      >
        <div v-if="editing" class="edit-row">
          <button
            class="grip"
            :aria-label="'移动' + labels[w.id] + '，按方向键排序'"
            title="拖动排序或使用方向键"
            @pointerdown="grab($event, w.id)"
            @keydown.left.prevent="move(i, i - 1)"
            @keydown.right.prevent="move(i, i + 1)"
            @keydown.up.prevent="move(i, i - 1)"
            @keydown.down.prevent="move(i, i + 1)"
          >
            <GripHorizontal :size="18" />
          </button>
          <button :disabled="!i" :aria-label="'前移' + labels[w.id]" @click="move(i, i - 1)">
            <ChevronLeft :size="16" />
          </button>
          <button
            :disabled="i === cards.length - 1"
            :aria-label="'后移' + labels[w.id]"
            @click="move(i, i + 1)"
          >
            <ChevronRight :size="16" />
          </button>
          <button
            class="size"
            :aria-label="'调整' + labels[w.id] + '大小，当前' + sizes[w.size]"
            @click="resize(i)"
          >
            <LayoutGrid :size="13" />{{ sizes[w.size] }}
          </button>
        </div>
        <div class="face" :inert="editing">
          <Portal v-if="w.portal" :kind="w.portal" />
          <button
            v-else
            class="metric card"
            :style="{ '--tone': w.metric.color }"
            :class="{ large: w.metric.value > 999 }"
            @click="go(w.id === 'today' ? 'orders' : 'parcels', w.id)"
          >
            <div class="metric-title">
              <i><component :is="w.metric.icon" :size="18" /></i>{{ labels[w.id] }}
            </div>
            <div class="value">
              <RollingNumber :value="w.metric.value.toLocaleString()" /><small>{{
                w.id === 'today' ? '单' : '件'
              }}</small>
            </div>
            <div class="delta">
              较昨日<span v-if="w.metric.change === null">—</span>
              <b v-else-if="w.metric.change" :class="{ negative: w.metric.change < 0 }">
                <component :is="w.metric.change > 0 ? ArrowUpRight : ArrowDownRight" :size="14" />{{
                  Math.abs(w.metric.change)
                }}%</b
              >
              <span v-else>持平</span>
            </div>
            <Spark
              class="spark"
              :values="w.metric.series"
              :bars="w.id === 'collected' || w.id === 'today'"
            />
          </button>
        </div>
      </article>
    </TransitionGroup>
  </div>
</template>
<style scoped>
.metrics {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: var(--gap);
}
.overview,
.options,
.overview button,
.edit-row,
.edit-row button,
.metric-title,
.value,
.delta,
.delta b {
  display: flex;
  align-items: center;
}
.overview {
  grid-column: 1/-1;
  justify-content: space-between;
  gap: 8px;
}
.overview h2 {
  font-size: clamp(23px, 2.4cqw, 31px);
  letter-spacing: -0.04em;
}
.options {
  gap: 7px;
}
.overview button {
  gap: 6px;
  border-radius: 999px;
  background: var(--paper);
  box-shadow: 0 2px 9px #0f2e4910;
  padding: 8px 15px;
  font-size: 13px;
  font-weight: 520;
  color: var(--subtle);
}
.overview button:hover,
.edit-row button:hover {
  color: var(--accent);
}
.overview .done,
.overview .done:hover {
  background: #0071e3;
  color: white;
}
.help {
  grid-column: 1/-1;
  font-size: 13px;
  color: var(--subtle);
  margin-top: -4px;
}
.assist {
  position: absolute;
  clip-path: inset(50%);
  width: 1px;
  height: 1px;
  overflow: hidden;
}
article {
  display: flex;
  flex-direction: column;
  min-width: 0;
  container-type: inline-size;
  border-radius: 23px;
}
article[data-size='1'] {
  grid-column: span 2;
}
article[data-size='2'] {
  grid-column: 1/-1;
}
article[data-size='2'] .face {
  min-height: 180px;
}
.tile-move {
  transition: transform 0.35s var(--ease-out);
}
.face {
  flex: 1;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  transition:
    transform 0.32s var(--ease-out),
    box-shadow 0.32s;
  border-radius: inherit;
}
.face :deep(.card) {
  border-radius: inherit;
  box-shadow:
    0 3px 15px #1d305805,
    0 1px 4px #172c4106;
}
@media (hover: hover) {
  .face:not([inert]):hover {
    transform: translateY(-4px);
    box-shadow: 0 10px 26px #162e5510;
  }
}
.editing article {
  outline: 1px solid var(--line);
  background: var(--paper);
}
article.held {
  opacity: 0.63;
}
article.held {
  outline: 3px solid var(--brand);
  outline-offset: 2px;
}
.edit-row {
  justify-content: center;
  gap: 4px;
  padding: 6px;
}
.edit-row button {
  justify-content: center;
  width: 30px;
  height: 30px;
  border-radius: 22px;
  background: var(--canvas);
  color: var(--subtle);
}
.edit-row .grip {
  margin-right: auto;
  touch-action: none;
  cursor: grab;
}
.grip:active {
  cursor: grabbing;
}
.edit-row .size {
  font-size: 12px;
  gap: 5px;
  width: auto;
  padding-inline: 10px;
  color: var(--accent);
}
.metric {
  position: relative;
  min-width: 0;
  text-align: left;
  padding: clamp(16px, 8cqw, 25px);
  overflow: hidden;
}
.metric-title {
  gap: 8px;
  color: var(--subtle);
  font-weight: 550;
  font-size: 15px;
}
.metric-title i {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  border-radius: 10px;
  color: var(--tone);
  background: color-mix(in srgb, var(--tone) 12%, var(--paper));
}
.value {
  align-items: baseline;
  font-weight: 620;
  font-size: clamp(30px, 14cqw, 45px);
  letter-spacing: -0.045em;
  line-height: 1.12;
  margin: 13px 0 6px;
}
.value small {
  font-size: 13px;
  letter-spacing: 0;
  color: var(--muted);
  font-weight: 450;
  margin-left: 6px;
}
.delta {
  font-size: 12px;
  gap: 6px;
  color: var(--muted);
}
.delta b {
  font-weight: 550;
  color: var(--green);
}
.delta b.negative {
  color: light-dark(#c83e3b, #ff9388);
}
.spark {
  position: absolute;
  width: min(39%, calc(100% - 139px));
  height: clamp(32px, 18cqw, 72px);
  right: 8%;
  bottom: 23%;
  color: var(--tone);
}
.large .spark {
  width: min(39%, calc(100% - 213px));
}
.large .value {
  font-size: clamp(19px, 12cqw, 37px);
}
@container (max-width: 860px) {
  .metrics {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@container (max-width: 580px) {
  .overview {
    flex-wrap: wrap;
  }
  .overview button {
    padding: 8px 11px;
    font-size: 12px;
  }
  .overview h2 {
    font-size: 21px;
  }
  .options {
    gap: 4px;
  }
  .metrics {
    gap: 12px;
  }
  article {
    border-radius: 19px;
  }
}
@container (max-width: 220px) {
  .metric {
    padding: 14px 12px;
  }
  .metric-title {
    gap: 6px;
    font-size: 13px;
  }
  .metric-title i {
    width: 25px;
    height: 25px;
    border-radius: 8px;
  }
  .metric-title i svg {
    width: 15px;
  }
  .value {
    font-size: 28px;
  }
  .value small {
    font-size: 11px;
    margin-left: 4px;
  }
  .delta {
    font-size: 11px;
    gap: 4px;
    flex-wrap: wrap;
  }
  .edit-row {
    gap: 1px;
    padding: 6px 3px;
  }
  .edit-row button {
    width: 24px;
    height: 28px;
  }
  .edit-row .size {
    padding-inline: 6px;
    gap: 0;
    font-size: 11px;
  }
  .edit-row .size svg {
    display: none;
  }
  .spark {
    width: max(0px, calc(100% - 128px));
    right: 10px;
  }
  .large .spark {
    display: none;
  }
}
@container (max-width: 164px) {
  .spark {
    display: none;
  }
}
@container (min-width: 400px) {
  .spark {
    width: min(50%, 540px);
    bottom: 28%;
  }
  .metric {
    padding-inline: 30px;
  }
}
.arrange {
  grid-column: 1/-1;
  display: grid;
  gap: 10px;
  font-size: 13px;
}
.arrange div {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
}
.arrange b {
  font-size: 12px;
  color: var(--muted);
  margin-right: 8px;
}
.arrange button {
  border: 1px solid var(--line);
  padding: 6px 11px;
  background: var(--paper);
  border-radius: 22px;
}
.arrange button[aria-pressed='true'] {
  background: var(--soft);
  color: var(--accent);
  border-color: color-mix(in srgb, var(--accent) 25%, transparent);
}
.metrics:not(.editing) {
  grid-auto-flow: row dense;
}
</style>
