<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { Plus, Trash2, Move, Check } from '@lucide/vue'
import { api, notify, dateTime } from './store'
import { type Warehouse, sizes } from './station'
import Modal from './Modal.vue'
import Scanner from './Scanner.vue'
const props = defineProps<{ mode: 'layout' | 'check'; warehouse: Warehouse; code: string; title: string }>()
const emit = defineEmits<{ close: []; saved: [] }>()
const revision = props.warehouse.rev
const site = props.warehouse.site
const racks = ref(props.warehouse.racks.filter((r) => r.capacity).map((r) => ({ ...r })))
const capacity = computed(() => racks.value.reduce((n, r) => n + r.capacity, 0))
const positions = computed(() =>
  Array.from({ length: 36 }, (_, n) => racks.value.find((r) => r.position === n)),
)
const selected = ref(props.code),
  selectedRack = computed(() => racks.value.find((r) => r.code === selected.value))
const working = ref(false),
  error = ref(''),
  text = ref(''),
  target = ref(props.code)
const codes = Array.from(
  { length: 36 },
  (_, n) => String.fromCharCode(65 + Math.floor(n / 6)) + '0' + ((n % 6) + 1),
)
const inputs = computed(() => [
  ...new Set(
    text.value
      .toUpperCase()
      .split(/[，,\s]+/)
      .filter(Boolean),
  ),
])
interface Report {
  expected: number
  actual: number
  missing: string[]
  extra: string[]
}
type Entry = { rack: string; operator: string; time: string; report: string }
const report = ref<Report>(),
  history = ref<Entry[]>([])
function move(n: number, swap = false) {
  const prior = selectedRack.value,
    other = positions.value[n]
  if (!prior || (!swap && other)) {
    selected.value = other?.code || ''
    return
  }
  if (other) other.position = prior.position
  prior.position = n
}
function add() {
  const code = codes.find((c) => !racks.value.some((r) => r.code === c))
  const at = positions.value.findIndex((r) => !r)
  if (!code || at === -1) return
  const prior = props.warehouse.racks.find((r) => r.code === code)
  racks.value.push(
    prior
      ? { ...prior, position: at }
      : { position: at, code, size: 'M', capacity: 18, used: 0, first: 1, turns: 0 },
  )
  selected.value = code
}
function remove() {
  const rack = selectedRack.value
  if (!rack || rack.used) return
  racks.value = racks.value.filter((r) => r.code !== rack.code)
  selected.value = racks.value[0]?.code || ''
}
function scan(value: string) {
  if (!inputs.value.includes(value.toUpperCase())) text.value += value + '\n'
}
async function load() {
  try {
    history.value = await api<Entry[]>('/checks?site=' + site)
  } catch (e) {
    error.value = (e as Error).message
  }
}
onMounted(() => {
  if (props.mode === 'check') void load()
})
async function save() {
  working.value = true
  error.value = ''
  try {
    if (props.mode === 'layout') {
      await api('/layout', 'PATCH', {
        site,
        rev: revision,
        racks: racks.value.map(({ code, size, position }) => ({ code, size, position })),
      })
      notify('仓库布局已保存')
      emit('saved')
    } else {
      report.value = await api<Report>('/checks', 'POST', { site, rack: target.value, scans: inputs.value })
      await load()
    }
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    working.value = false
  }
}
function reset() {
  report.value = undefined
  text.value = ''
}
</script>
<template>
  <Modal :title="mode === 'layout' ? '编辑仓库布局' : '货架盘点'" :width="720" @close="emit('close')">
    <div class="summary">
      <strong>{{ title }}</strong><span v-if="mode === 'layout'"
        >{{ racks.length }} 个货架 · {{ capacity }} 个货位</span
      >
    </div>
    <template v-if="mode === 'layout'">
      <p class="muted">拖动货架可交换位置，也可点选货架再点空位。移动货架会保留架上所有包裹。</p>
      <div class="places">
        <button
          v-for="(r, n) in positions"
          :key="n"
          :class="{ chosen: r?.code === selected, emptySlot: !r }"
          :style="{ gridRow: 6 - Math.floor(n / 6), gridColumn: (n % 6) + 1 }"
          :draggable="!!r"
          @dragstart="selected = r!.code"
          @dragover.prevent
          @drop.prevent="move(n, true)"
          @click="move(n)"
        >
          <template v-if="r"
            >{{ r.code }}<small>{{ sizes[r.size] }} · {{ r.used }}/{{ r.capacity }}</small></template
          ><Move v-else :size="13" />
        </button>
      </div>
      <div class="desk">服务台 · 入口</div>
      <div class="edit">
        <button class="btn small" :disabled="racks.length === 36" @click="add">
          <Plus :size="15" />新增货架
        </button>
        <template v-if="selectedRack"
          ><b>{{ selected }}</b
          ><select v-model="selectedRack.size" aria-label="货架分区">
            <option value="S">小件区</option>
            <option value="M">中件区</option>
            <option value="L">大件区</option>
          </select>
          <button class="btn small" :disabled="!!selectedRack.used || racks.length <= 1" @click="remove">
            <Trash2 :size="14" />移除空架
          </button></template
        >
      </div>
    </template>
    <template v-else>
      <div class="edit">
        <select aria-label="盘点货架" v-model="target" @change="reset">
          <option v-for="r in warehouse.racks" :key="r.code" :value="r.code">
            {{ r.code }} · 应有 {{ r.used }} 件
          </option></select
        ><Scanner continuous @result="scan" />
      </div>
      <label class="field"
        >实扫运单 · {{ inputs.length }} 件<textarea
          v-model="text"
          @input="report = undefined"
          placeholder="逐件扫码或粘贴运单号，每行一件，自动去重"
        ></textarea>
      </label>
      <p class="muted">盘点将保存差异报告，不会自动移动包裹或修改库存。</p>
      <div v-if="report" class="result">
        <b>实扫 {{ report.actual }} / 应有 {{ report.expected }}</b>
        <p v-if="!report.extra.length && !report.missing.length"><Check :size="16" />账实相符</p>
        <p v-if="report.missing.length">
          缺少 {{ report.missing.length }} 件　{{ report.missing.join('、') }}
        </p>
        <p v-if="report.extra.length">多出 {{ report.extra.length }} 件　{{ report.extra.join('、') }}</p>
      </div>
      <details v-if="history.length">
        <summary>查看近期盘点记录</summary>
        <div v-for="h in history" :key="h.time" class="record">
          <b>{{ h.rack }}</b>　{{ h.operator }}　{{ dateTime(h.time) }}
          <p>
            实扫 {{ JSON.parse(h.report).actual }} 件 · 缺少
            {{ JSON.parse(h.report).missing.join('、') || '0' }} · 多出
            {{ JSON.parse(h.report).extra.join('、') || '0' }}
          </p>
        </div>
      </details>
    </template>
    <p class="error" v-if="mode === 'layout' && capacity > 5000">站点容量最多为 5000 个货位。</p>
    <p class="error" v-if="error">{{ error }}</p>
    <template #footer
      ><button class="btn" @click="emit('close')">关闭</button
      ><button
        class="btn primary"
        :disabled="working || (mode === 'layout' && capacity > 5000)"
        @click="save"
      >
        {{ mode === 'layout' ? '保存布局' : '生成盘点报告' }}
      </button></template
    >
  </Modal>
</template>
<style scoped>
.summary {
  display: flex;
  gap: 8px;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  margin-bottom: 12px;
  overflow-wrap: anywhere;
}
.summary strong {
  color: var(--accent);
}
.summary span {
  font-size: 13px;
  color: var(--muted);
}
.places button {
  transition:
    background 0.2s var(--ease-out),
    transform 0.2s var(--ease-out);
}
.places button:hover {
  background: var(--soft);
  transform: translateY(-2px);
}
.places {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 7px;
  margin: 17px 0 10px;
}
.places button {
  background: var(--tint);
  padding: 9px 0;
  border: 1px solid var(--line);
  border-radius: 10px;
  font-weight: 600;
  cursor: grab;
}
.places small {
  display: block;
  font-weight: 400;
  color: var(--muted);
}
.places .chosen {
  background: var(--soft);
  color: var(--accent);
  border-color: var(--accent);
}
.places .emptySlot {
  min-height: 48px;
  display: grid;
  place-items: center;
  cursor: pointer;
  color: var(--muted);
  border: 1px dashed var(--stroke);
}
.desk {
  text-align: center;
  font-size: 12px;
  background: var(--canvas);
  border-radius: 8px;
  padding: 6px;
}
.edit,
.result p {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  margin: 14px 0;
}
.result,
.record {
  padding: 14px;
  margin-top: 12px;
  border-radius: 12px;
  background: var(--canvas);
  overflow-wrap: anywhere;
}
.result p {
  color: var(--accent);
}
details {
  margin-top: 12px;
  font-size: 13px;
}
summary {
  cursor: pointer;
  color: var(--muted);
}
@media (max-width: 520px) {
  .places {
    gap: 4px;
  }
  .places button {
    font-size: 12px;
  }
  .places small {
    font-size: 9px;
  }
}
</style>
