<script setup lang="ts">
import { computed, ref, onMounted } from 'vue'
import { ScanBarcode, ArrowRight, Trash2, PackagePlus, CheckCheck, Layers } from '@lucide/vue'
import { state, api, carriers, notify, refresh, go, type Parcel } from './store'
import { infer, sizes, type Warehouse } from './station'
import Scanner from './Scanner.vue'
type Row = { tracking: string; carrier: string; recipientId: number; size: string }
const students = computed(() => state.users.filter((u) => u.enabled && u.role === 'student'))
const rows = ref<Row[]>([]),
  tracking = ref(''),
  error = ref(''),
  size = ref('S'),
  recipient = ref(0),
  busy = ref(false)
const scanner = ref<InstanceType<typeof Scanner>>()
const reading = ref(false)
const saved = ref<Parcel[]>([]),
  store = ref<Warehouse>()
async function load() {
  await refresh()
  try {
    store.value = await api<Warehouse>('/warehouse')
  } catch (e) {
    error.value = (e as Error).message
  }
}
onMounted(load)
function add(value: string) {
  if (busy.value) return
  const n = value.trim().toUpperCase()
  if (!/^[A-Z0-9-]{6,32}$/.test(n) || n.startsWith('QD1-')) {
    error.value = '请扫描 6 至 32 位运单号码'
    return
  }
  if (rows.value.some((r) => r.tracking === n)) {
    error.value = '已跳过重复单号 ' + n
    return
  }
  if (rows.value.length >= 50) {
    error.value = '本批次已满 50 件，请先提交'
    return
  }
  rows.value.push({ tracking: n, carrier: infer(n), recipientId: recipient.value, size: size.value })
  tracking.value = ''
  error.value = ''
  saved.value = []
}
async function submit() {
  if (busy.value) return
  const i = rows.value.findIndex((r) => !r.carrier || !r.recipientId)
  if (i >= 0) {
    error.value = '请补全第 ' + (i + 1) + ' 行的快递公司和收件人'
    return
  }
  scanner.value?.stop()
  busy.value = true
  error.value = ''
  try {
    saved.value = await api<Parcel[]>(
      '/batch',
      'POST',
      rows.value.map(({ size, ...r }) => ({ ...r, shelf: 'auto:' + size })),
    )
    rows.value = []
    recipient.value = 0
    notify('本批包裹已全部入库')
    await load()
  } catch (e) {
    error.value = (e as Error).message + '。本批次尚未入库。'
  } finally {
    busy.value = false
  }
}
function removeRow(i: number) {
  rows.value.splice(i, 1)
  error.value = ''
}
</script>
<template>
  <div class="page-heading">
    <h1>扫码入库</h1>
    <button class="btn" @click="go('warehouse')"><Layers :size="16" />查看库位</button>
  </div>
  <div class="intake">
    <section class="card capture">
      <div class="target">
        <ScanBarcode :size="65" :stroke-width="1.15" />
        <h2>连续扫描运单</h2>
        <p>支持扫码枪、相机与多张图片</p>
      </div>
      <Scanner ref="scanner" continuous @result="add" @reading="reading = $event" />
      <p v-if="reading" class="muted" role="status">正在识别图片…</p>
      <form @submit.prevent="add(tracking)">
        <input
          v-model="tracking"
          placeholder="扫描或输入运单号"
          aria-label="连续扫描运单"
          autocomplete="off"
          maxlength="32"
          autofocus
        /><button class="btn primary" aria-label="添加运单"><ArrowRight :size="17" /></button>
      </form>
      <label class="field"
        >后续扫描的收件人<select v-model="recipient">
          <option :value="0">逐件指定</option>
          <option v-for="u in students" :key="u.id" :value="u.id">
            {{ u.name }} · {{ u.phone.slice(-4) }}
          </option>
        </select></label
      >
      <label class="field"
        >包裹大小<select v-model="size">
          <option v-for="k in ['S', 'M', 'L']" :key="k" :value="k">
            {{ sizes[k] }} · {{ store?.recommended[k] || '暂无空位' }}
          </option>
        </select></label
      >
      <p class="muted">按包裹大小、货架余量和距服务台的位置分配空格。提交前请核对识别结果。</p>
    </section>
    <section class="card queue">
      <header class="card-header">
        <h2>
          {{ saved.length ? '入库回执' : '待入库清单' }}
          <small>{{ saved.length || rows.length }}{{ saved.length ? '' : ' / 50' }}</small>
        </h2>
        <button v-if="rows.length" class="btn primary" :disabled="busy || reading" @click="submit">
          <PackagePlus :size="16" />确认批量入库
        </button>
      </header>
      <p class="error" v-if="error" role="alert">{{ error }}</p>
      <div class="void" v-if="!rows.length && !saved.length">
        <PackagePlus :size="42" />
        <h3>等待第一张运单</h3>
        <p>扫描后自动填入运单号，并根据单号前缀匹配快递公司。</p>
      </div>
      <div class="receipt" v-for="p in saved" :key="p.id">
        <CheckCheck :size="16" />{{ p.tracking }} · {{ p.recipient }} <b>{{ p.shelf }}</b>
      </div>
      <div class="line" v-for="(row, i) in rows" :key="i">
        <div>
          <b>{{ i + 1 }}</b><input aria-label="运单号" v-model.trim="row.tracking" maxlength="32" /><button
            class="icon-btn"
            :disabled="busy"
            aria-label="移除运单"
            @click="removeRow(i)"
          >
            <Trash2 :size="16" />
          </button>
        </div>
        <div>
          <select aria-label="快递公司" v-model="row.carrier">
            <option value="">选择公司</option>
            <option v-for="c in carriers" :key="c">{{ c }}</option></select
          ><select aria-label="收件人" v-model="row.recipientId">
            <option :value="0">选择收件人</option>
            <option v-for="u in students" :key="u.id" :value="u.id">
              {{ u.name }} · {{ u.phone.slice(-4) }}
            </option></select
          ><select aria-label="大小" v-model="row.size">
            <option v-for="k in ['S', 'M', 'L']" :key="k" :value="k">{{ sizes[k] }}</option>
          </select>
        </div>
      </div>
    </section>
  </div>
</template>
<style scoped>
.intake {
  display: grid;
  grid-template-columns: minmax(300px, 33%) 1fr;
  gap: 20px;
  align-items: start;
}
.capture {
  padding: 20px;
  display: grid;
  gap: 18px;
}
.target {
  background: radial-gradient(ellipse at top, var(--soft), var(--tint));
  color: var(--accent);
  border-radius: 13px;
  padding: 22px 8px;
  text-align: center;
}
.target svg {
  margin: auto;
  stroke-width: 1.15;
}
.target h2 {
  color: var(--ink);
  margin: 10px 0 4px;
}
p,
small {
  font-size: 13px;
  color: var(--muted);
  font-weight: 400;
}
form,
.line > div,
.receipt {
  display: flex;
  align-items: center;
  gap: 8px;
}
.queue {
  min-height: 525px;
  overflow: hidden;
}
.void {
  min-height: 410px;
  padding: 30px;
  display: grid;
  justify-items: center;
  align-content: center;
  text-align: center;
  gap: 10px;
}
.void svg {
  color: #efa571;
  margin-bottom: 10px;
}
.error {
  padding: 12px 20px;
  color: #ce4133;
  background: light-dark(#fff1ef, var(--tint));
}
.line,
.receipt {
  padding: 15px 20px;
  border-top: 1px solid var(--line);
}
.line input {
  height: 34px;
  border-color: transparent;
  padding-left: 4px;
  font-weight: 600;
}
.line input:focus {
  border-color: var(--accent);
}
.line > div + div {
  margin-top: 10px;
}
.line b {
  color: light-dark(#acb1bc, var(--muted));
  font-size: 12px;
}
.line select {
  flex: 1;
  height: 36px;
  padding: 0 6px;
  font-size: 13px;
}
.receipt {
  overflow-wrap: anywhere;
}
.receipt svg {
  color: var(--green);
}
.receipt b {
  margin-left: auto;
}
@media (max-width: 800px) {
  .intake {
    grid-template-columns: 1fr;
  }
  .capture {
    padding: 14px;
    gap: 12px;
  }
  .target {
    padding: 12px;
  }
  .target svg {
    width: 42px;
    height: 42px;
  }
  .queue,
  .void {
    min-height: 160px;
  }
  .line {
    padding: 12px;
  }
  .line select {
    font-size: 12px;
  }
  .line select:last-child {
    max-width: 67px;
  }
}
</style>
