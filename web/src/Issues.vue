<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'
import { Plus, PackageCheck, CircleDashed, CircleCheck, Clock3, ChevronRight, Search } from '@lucide/vue'
import { state, api, notify, refresh, dateTime, type Parcel } from './store'
import Modal from './Modal.vue'
import Pager from './Pager.vue'
import { openBox, useLive } from './station'
interface Ticket {
  id: number
  tracking: string
  parcelId: number
  note: string
  progress: string
  result: string
  stage: keyof typeof labels
  creator: string
  status: string
  outcome: string
  createdAt: string
  updatedAt: string
  kind: string
}
const labels = { open: '待受理', handling: '处理中', resolved: '已结案' }
const tickets = ref<Ticket[]>([]),
  filter = ref(''),
  query = ref(''),
  page = ref(1)
const detail = ref<Ticket>(),
  creating = ref(false),
  number = ref(''),
  kind = ref('破损'),
  note = ref(''),
  outcome = ref('恢复正常'),
  busy = ref(false),
  error = ref('')
const records = computed(() =>
  tickets.value.filter(
    (t) =>
      (!filter.value || t.stage === filter.value) &&
      [t.kind, t.tracking, t.note, t.creator]
        .join(' ')
        .toLowerCase()
        .includes(query.value.toLowerCase().trim()),
  ),
)
watch([query, filter], () => (page.value = 1))
async function load() {
  try {
    tickets.value = await api<Ticket[]>('/incidents')
    if (detail.value) detail.value = tickets.value.find((t) => t.id === detail.value?.id)
  } catch (e) {
    notify((e as Error).message, 'error')
  }
}
useLive(load, true)
onMounted(async () => {
  await load()
  if (String(state.focus).startsWith('case:')) {
    const id = Number(String(state.focus).slice(5))
    const record = tickets.value.find((t) => t.parcelId === id)
    if (record) open(record)
  }
  if (String(state.focus).startsWith('new:')) {
    const id = Number(String(state.focus).slice(4))
    const existing = tickets.value.find((t) => t.parcelId === id && t.stage !== 'resolved')
    if (existing) {
      open(existing)
      return
    }
    try {
      const p = await api<Parcel>('/parcels/' + id)
      open()
      number.value = p.tracking
    } catch (e) {
      notify((e as Error).message, 'error')
    }
  }
})
function open(t?: Ticket) {
  creating.value = !t
  detail.value = t
  error.value = note.value = number.value = ''
  outcome.value = '恢复正常'
}
function close() {
  if (!busy.value) {
    creating.value = false
    detail.value = undefined
  }
}
async function save() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    if (creating.value) {
      const text = number.value.trim().toUpperCase()
      const result = await api<{ items: Parcel[] }>(
        '/parcels/search?size=100&q=' + encodeURIComponent(text),
      )
      const p = result.items.find((row) => row.tracking === text)
      if (!p) throw new Error('未找到此运单，请输入完整单号')
      await api('/incidents', 'POST', { parcelId: p.id, kind: kind.value, note: note.value })
    } else if (detail.value) {
      await api('/incidents/' + detail.value.id, 'PATCH', {
        stage: detail.value.stage === 'open' ? 'handling' : 'resolved',
        note: note.value,
        outcome: detail.value.stage === 'handling' ? outcome.value : '',
      })
    }
    creating.value = false
    detail.value = undefined
    page.value = 1
    filter.value = query.value = ''
    await Promise.all([refresh(), load()])
    notify('异常记录已保存')
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <div class="page-heading">
    <h1>{{ state.admin ? '异常中心' : '我的反馈' }}</h1>
    <button class="btn primary" @click="open()"><Plus :size="16" />登记异常</button>
  </div>
  <div class="tiles">
    <button
      v-for="(label, key) in labels"
      :key="key"
      class="card"
      :class="[key, { selected: filter === key }]"
      @click="filter = filter === key ? '' : key"
    >
      <component :is="{ open: CircleDashed, handling: Clock3, resolved: CircleCheck }[key]" :size="20" />{{
        label
      }}
      <strong>{{ tickets.filter((t) => t.stage === key).length }}</strong>
    </button>
  </div>
  <section class="card">
    <div class="toolbar">
      <h2>异常记录</h2>
      <button class="link" v-if="filter" @click="filter = ''">显示全部</button
      ><label class="search-box"
        ><Search :size="15" /><input type="search" placeholder="运单号、类型、描述" v-model="query"
      /></label>
    </div>
    <div class="empty" v-if="!records.length">
      <PackageCheck :size="38" />{{ tickets.length ? '没有匹配的记录' : '暂无异常记录' }}
      <p v-if="!tickets.length">包裹破损、丢失、错领或需要退回时，可在这里登记。</p>
    </div>
    <button
      class="record"
      v-for="t in records.slice((page - 1) * 10, page * 10)"
      :key="t.id"
      @click="open(t)"
    >
      <span class="tag">{{ t.kind }}</span>
      <div>
        <b class="truncate">{{ t.tracking }}</b>
        <p class="truncate muted">{{ t.note }}</p>
      </div>
      <time>{{ dateTime(t.updatedAt) }}</time>
      <span class="badge" :class="{ open: 'orange', handling: 'blue', resolved: 'green' }[t.stage]">{{
        labels[t.stage]
      }}</span>
      <ChevronRight :size="16" />
    </button>
    <Pager v-if="records.length > 10" v-model="page" :total="records.length" :size="10" />
  </section>
  <Modal
    v-if="creating || detail"
    :title="creating ? '登记异常' : '异常记录 #' + detail?.id"
    @close="close"
  >
    <form id="case" @submit.prevent="save">
      <template v-if="creating">
        <label class="field"
          >关联运单<input v-model.trim="number" placeholder="输入完整运单号" maxlength="32" required
        /></label>
        <label class="field"
          >异常类型<select v-model="kind">
            <option v-for="v in ['破损', '丢失', '错领', '拒收', '退回', '其他']" :key="v">{{ v }}</option>
          </select></label
        >
        <p class="muted">登记后将暂停该包裹的取件与编辑，并作废已生成的二维码，直至处理完成。</p>
      </template>
      <template v-if="detail">
        <div>
          {{ detail.kind }}　<button type="button" class="link" @click="openBox(detail.parcelId)">
            {{ detail.tracking }}
          </button>
        </div>
        <div class="steps">
          <p>
            <b>{{ detail.creator }} 登记</b>　{{ dateTime(detail.createdAt) }}<br />{{ detail.note }}
          </p>
          <p v-if="detail.progress"><b>受理记录</b><br />{{ detail.progress }}</p>
          <p v-if="detail.result">
            <b>已结案 · {{ detail.outcome }}</b
            >　{{ dateTime(detail.updatedAt) }}<br />{{ detail.result }}
          </p>
        </div>
        <label class="field" v-if="state.admin && detail.stage === 'handling'"
          >处理结果<select v-model="outcome">
            <option>恢复正常</option>
            <option v-if="detail.status !== 'picked'">退回快递</option>
            <option v-if="detail.status !== 'picked'">确认丢失</option>
          </select></label
        >
        <p v-if="outcome !== '恢复正常'" class="error">该包裹将异常出库，取件码永久失效。请核对后结案。</p>
      </template>
      <label v-if="creating || (state.admin && detail?.stage !== 'resolved')" class="field"
        >{{ creating ? '异常说明' : detail?.stage === 'open' ? '受理记录' : '结案说明'
        }}<textarea
          required
          minlength="2"
          maxlength="400"
          v-model="note"
          placeholder="请填写具体情况"
        ></textarea>
      </label>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </form>
    <template #footer
      ><button class="btn" @click="close">关闭</button>
      <button
        v-if="creating || (state.admin && detail?.stage !== 'resolved')"
        class="btn primary"
        form="case"
        :disabled="busy"
      >
        {{ creating ? '提交异常' : detail?.stage === 'open' ? '确认受理' : '确认结案' }}
      </button></template
    >
  </Modal>
</template>
<style scoped>
.tiles {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 15px;
  margin-bottom: 20px;
}
.tiles button,
.record {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 20px;
  color: light-dark(#505968, var(--secondary));
}
.tiles strong {
  font-size: 26px;
  margin-left: auto;
  color: var(--ink);
}
.tiles button.selected {
  border-color: var(--accent);
}
.open svg {
  color: var(--accent);
}
.handling svg {
  color: var(--blue);
}
.resolved svg {
  color: var(--green);
}
.toolbar .search-box {
  margin-left: auto;
}
.record {
  width: 100%;
  border-top: 1px solid var(--line);
  text-align: left;
}
.record:hover {
  background: light-dark(#fffbf8, var(--tint));
}
.record div {
  min-width: 0;
  flex: 1;
}
.record .truncate {
  display: block;
}
.record b {
  color: var(--ink);
}
time,
.muted {
  font-size: 13px;
  color: var(--muted);
}
time {
  margin-right: 30px;
}
.tag {
  padding: 10px;
  background: light-dark(#fff3e8, var(--tint));
  color: #e77827;
  border-radius: 10px;
  font-weight: 550;
}
form,
.steps {
  display: grid;
  gap: 16px;
}
.steps {
  background: var(--canvas);
  padding: 16px;
  border-radius: 12px;
  line-height: 1.8;
  overflow-wrap: anywhere;
}
@media (max-width: 620px) {
  .tiles {
    gap: 8px;
  }
  .tiles button {
    flex-direction: column;
    padding: 12px;
    gap: 6px;
  }
  .tiles strong {
    margin: 0;
  }
  time {
    display: none;
  }
  .record {
    gap: 8px;
    padding: 14px;
  }
  .toolbar .search-box {
    width: 100%;
  }
}
</style>
