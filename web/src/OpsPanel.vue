<script lang="ts">
export interface OpsResult {
  metric: 'used' | 'handled' | 'cases'
  focus: number
  model: boolean
  rows: {
    id: number
    name: string
    capacity: number
    used: number
    waiting: number
    staff: number
    cases: number
    received: number
    picked: number
    handled: number
    incoming: number
    late: number
  }[]
  causes: [string, number][]
  draft: null | {
    from: number
    to: number
    source: string
    destination: string
    count: number
    sourceUsed: number
    sourceCapacity: number
    targetUsed: number
    targetCapacity: number
    reserved: number
    eligible: number
    headroom: number
    requested: number
  }
}
</script>
<script setup lang="ts">
import { computed, ref } from 'vue'
import { ArrowUpRight, ArrowRight, RefreshCw, Route, CalendarCheck2, Boxes, TriangleAlert } from '@lucide/vue'
import { go } from './store'
const props = defineProps<{ ops: OpsResult; intent: string; historic?: boolean; pending: boolean }>()
defineEmits<{ refresh: []; query: [q: string, site: number] }>()
const options = { handled: '业务量', used: '库位使用率', waiting: '排队', cases: '未结异常' } as const
type Key = keyof typeof options
const key = ref<Key>(props.ops.metric)
const active = ref(props.ops.focus)
const selected = computed(() => props.ops.rows.find((s) => s.id === active.value) || props.ops.rows[0])
type Row = OpsResult['rows'][number]
function score(s: Row) {
  return key.value === 'used' ? (100 * s.used) / Math.max(1, s.capacity) : s[key.value]
}
const rows = computed(() => props.ops.rows.slice().sort((a, b) => score(b) - score(a)))
const peak = computed(() => (key.value === 'used' ? 100 : Math.max(1, ...rows.value.map(score))))
function value(r: Row) {
  if (key.value === 'used') return score(r).toFixed(1) + '%'
  return score(r) + { handled: ' 次', waiting: ' 人', cases: ' 件' }[key.value]
}
const draft = computed(() => props.ops.draft)
</script>
<template>
  <section v-if="selected" class="ops" aria-label="运营数据快照">
    <div class="snapshot">
      <div class="tabs-ops" role="group" aria-label="图表指标">
        <button v-for="(label, k) of options" :key="k" :aria-pressed="key === k" @click="key = k">
          {{ label }}
        </button>
      </div>
      <div class="ranks" :aria-label="options[key] + '排序'">
        <button
          v-for="s in rows"
          :key="s.id"
          class="rank"
          :class="{ alert: key === 'used' && score(s) >= 85 }"
          :aria-pressed="active === s.id"
          @click="active = s.id"
        >
          <span class="name" :title="s.name">{{ s.name }}</span>
          <span class="track"
            ><span :style="{ width: Math.min(100, (100 * score(s)) / peak) + '%' }"></span
          ></span>
          <b>{{ value(s) }}</b>
        </button>
      </div>
      <div class="peek">
        <strong>{{ selected.name }}</strong>
        <span
          >在库 {{ selected.used }} / {{ selected.capacity }} · 排队 {{ selected.waiting }} 人 · 在岗
          {{ selected.staff }} 人</span
        >
        <span
          >今日入库 {{ selected.received }} 件 · 签收 {{ selected.picked }} 件 · 超 72 小时
          {{ selected.late }} 件</span
        >
      </div>
    </div>
    <div v-if="ops.causes.length" class="causes">
      <span v-for="[cause, n] in ops.causes" :key="cause">{{ cause }} · {{ n }} 件</span>
    </div>
    <div v-if="draft" class="plan">
      <div>
        <strong>{{ draft.source }}</strong><span
          >{{ draft.sourceUsed }} → {{ draft.sourceUsed - draft.count }} / {{ draft.sourceCapacity }} 件</span
        >
      </div>
      <b>{{ draft.count }} 件<ArrowRight :size="17" /></b>
      <div>
        <strong>{{ draft.destination }}</strong><span
          >{{ draft.targetUsed }} → {{ draft.targetUsed + draft.count }} / {{ draft.targetCapacity }} 件</span
        >
      </div>
      <p>
        仅计本次调拨。发出站可选 {{ draft.eligible }} 件，接收站已预扣 {{ draft.reserved }} 件在途调入，距 78%
        目标线还可接收 {{ draft.headroom }} 件。
      </p>
    </div>
    <div class="actions">
      <template v-if="!historic">
        <template v-if="intent === '调拨草案'">
          <button v-if="draft" class="primary" @click="go('network', 'site:' + draft.from + ':stock')">
            <Boxes :size="15" />去发出站选件
          </button>
          <button @click="go('lab', 'site:' + (draft?.from || active))"><Route :size="15" />模拟调拨</button>
        </template>
        <template v-else>
          <button v-if="key === 'cases'" @click="go('issues')"><TriangleAlert :size="15" />异常中心</button>
          <button
            v-else-if="key === 'used'"
            :disabled="pending"
            @click="$emit('query', '生成本站调拨草案', active)"
          >
            <Route :size="15" />测算本站调拨
          </button>
          <button v-else @click="go('team', 'site:' + active)"><CalendarCheck2 :size="15" />本站排班</button>
          <button @click="go('insights', 'site:' + active)">本站洞察<ArrowUpRight :size="14" /></button>
        </template>
      </template>
      <button :disabled="pending" @click="$emit('refresh')"><RefreshCw :size="14" />重新查询</button>
    </div>
  </section>
</template>
<style scoped>
.ops {
  container-type: inline-size;
  margin: 14px 0;
  display: grid;
  gap: 10px;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.snapshot {
  padding: 15px;
  border: 1px solid var(--line);
  border-radius: 20px;
  background: linear-gradient(165deg, color-mix(in srgb, var(--accent) 4%, var(--paper)), var(--paper) 48%);
}
.tabs-ops,
.actions,
.actions button,
.causes {
  display: flex;
  gap: 6px;
  align-items: center;
  flex-wrap: wrap;
}
.tabs-ops {
  padding: 4px;
  gap: 2px;
  background: var(--tint);
  width: fit-content;
  border-radius: 16px;
}
.tabs-ops button,
.actions button {
  font-size: 12px;
  border-radius: 14px;
  padding: 7px 11px;
  white-space: nowrap;
  min-width: 0;
}
.tabs-ops button {
  color: var(--muted);
  font-weight: 530;
}
.tabs-ops button[aria-pressed='true'] {
  color: var(--ink);
  background: var(--paper);
  box-shadow: 0 2px 8px #192e4b11;
}
.ranks {
  display: grid;
  gap: 2px;
  max-height: 247px;
  overflow: auto;
  margin: 10px -4px 8px;
}
.rank {
  display: grid;
  grid-template-columns: minmax(105px, 32%) minmax(30px, 1fr) 60px;
  gap: 12px;
  align-items: center;
  width: 100%;
  padding: 8px;
  text-align: left;
  border-radius: 10px;
}
.rank .name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.rank[aria-pressed='true'],
.rank:hover {
  background: color-mix(in srgb, var(--accent) 7%, transparent);
  color: var(--accent);
}
.rank b {
  font-weight: 590;
  text-align: right;
}
.track,
.track span {
  height: 7px;
  border-radius: 6px;
  display: block;
}
.track {
  background: var(--line);
}
.track span {
  background: linear-gradient(90deg, #128df5, #6773f3);
  transition: width 0.35s;
}
.alert .track span {
  background: linear-gradient(90deg, #ff9448, #f44a63);
}
.peek {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 16px;
  border-top: 1px solid var(--line);
  padding: 10px 4px 0;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.65;
}
.peek strong {
  color: var(--ink);
  font-size: 13px;
  width: 100%;
}
.actions button,
.causes span {
  background: var(--tint);
  color: var(--accent);
}
.actions .primary {
  background: #0071e3;
  color: white;
}
.actions button:hover {
  filter: brightness(0.94);
}
.causes span {
  border-radius: 16px;
  padding: 6px 10px;
  font-size: 12px;
}
.plan {
  padding: 16px;
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  gap: 12px;
  border-radius: 18px;
  background: color-mix(in srgb, #936def 8%, var(--paper));
  border: 1px solid #936def22;
}
.plan div,
.plan b {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 4px;
}
.plan div:nth-child(3) {
  text-align: right;
}
.plan b {
  align-items: center;
  color: light-dark(#7045cd, #cca9ff);
}
.plan p,
.plan span {
  font-size: 12px;
  color: var(--muted);
  line-height: 1.6;
}
.plan p {
  grid-column: 1/-1;
}
@container (max-width:445px) {
  .snapshot {
    padding: 10px;
  }
  .rank {
    grid-template-columns: minmax(0, 1fr) 25% 46px;
    gap: 6px;
    padding: 8px 5px;
    font-size: 12px;
  }
  .tabs-ops {
    display: grid;
    grid-template-columns: 1fr 1fr;
    width: 100%;
  }
  .tabs-ops button {
    padding: 6px 4px;
  }
  .plan {
    padding: 12px;
    gap: 8px;
  }
  .actions button {
    padding: 7px 9px;
  }
}
</style>
