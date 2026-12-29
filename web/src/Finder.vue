<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch } from 'vue'
import { ArrowUpRight, Megaphone, Package, Search, SearchX, Truck, X } from '@lucide/vue'
import { api, go, state, type Order, type Parcel } from './store'
import Modal from './Modal.vue'

const emit = defineEmits<{ close: [] }>()
const input = ref<HTMLInputElement>()
const list = ref<HTMLElement>()
const text = ref('')
const cursor = ref('')
const orders = shallowRef<Order[]>([])
const loading = ref(true)
const failed = ref(false)

async function loadOrders() {
  failed.value = false
  loading.value = true
  try {
    orders.value = await api<Order[]>('/orders')
  } catch {
    failed.value = true
  } finally {
    loading.value = false
  }
}
onMounted(loadOrders)

const categories = {
  parcels: { name: '包裹', icon: Package },
  orders: { name: '寄件订单', icon: Truck },
  notices: { name: '驿站公告', icon: Megaphone },
}
type Kind = keyof typeof categories
type Hit = { id: number; key: string; kind: Kind; title: string; subtitle: string }
const normalize = (value: string) => value.normalize('NFKC').toLowerCase().replace(/[\s-]/g, '')
const term = computed(() => normalize(text.value))

function group<T extends { id: number }>(
  kind: Kind,
  source: T[],
  fields: (item: T) => string[],
  describe: (item: T) => [string, string],
) {
  const items: Hit[] = []
  for (const item of source) {
    if (term.value && !fields(item).some((field) => normalize(field).includes(term.value))) continue
    const [title, subtitle] = describe(item)
    items.push({ id: item.id, key: kind + '-' + item.id, kind, title, subtitle })
    if (items.length === (term.value ? 4 : 2)) break
  }
  return { ...categories[kind], kind, items }
}

const parcels = shallowRef<Parcel[]>([])
const searching = ref(false),
  parcelError = ref(false)
watch(
  term,
  (q, _, onCleanup) => {
    let stale = false
    parcels.value = []
    searching.value = true
    parcelError.value = false
    const timer = setTimeout(
      async () => {
        try {
          const hits = await api<{ items: Parcel[] }>('/parcels/search?size=4&q=' + encodeURIComponent(q))
          if (!stale) parcels.value = hits.items
        } catch {
          if (!stale) parcelError.value = true
        } finally {
          if (!stale) searching.value = false
        }
      },
      q ? 120 : 0,
    )
    onCleanup(() => {
      stale = true
      clearTimeout(timer)
    })
  },
  { immediate: true },
)
const groups = computed(() =>
  [
    group(
      'parcels',
      parcels.value,
      (p) => [p.tracking, p.shelf, p.recipient, p.phone, p.carrier],
      (p) => [
        p.tracking,
        [p.carrier, p.recipient, p.shelf && '货架 ' + p.shelf].filter(Boolean).join(' · '),
      ],
    ),
    group(
      'orders',
      orders.value,
      (o) => [o.number, o.sender, o.senderPhone, o.recipient, o.phone, o.carrier],
      (o) => [o.number, o.carrier + ' · ' + o.sender + ' → ' + o.recipient],
    ),
    group(
      'notices',
      state.notices,
      (n) => [n.title, n.body],
      (n) => [n.title, n.body],
    ),
  ].filter((g) => g.items.length),
)
const results = computed(() => groups.value.flatMap((g) => g.items))
const active = computed(() => results.value.find((hit) => hit.key === cursor.value) ?? results.value[0])

watch(term, () => {
  cursor.value = ''
  if (list.value) list.value.scrollTop = 0
})
function open(hit: Hit) {
  emit('close')
  go(hit.kind, hit.id)
}
function handleKeys(event: KeyboardEvent) {
  if (event.isComposing || event.keyCode === 229 || !active.value) return
  if (event.key === 'Enter' && !searching.value) {
    event.preventDefault()
    open(active.value)
    return
  }
  if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return
  event.preventDefault()
  const rows = results.value
  const index = rows.indexOf(active.value)
  const next = rows[(index + rows.length + (event.key === 'ArrowDown' ? 1 : -1)) % rows.length]
  cursor.value = next.key
  document.getElementById(next.key)?.scrollIntoView({ block: 'nearest' })
}
function clearSearch() {
  text.value = ''
  input.value?.focus()
}
</script>

<template>
  <Modal title="全局搜索" :width="566" @close="emit('close')">
    <div class="search-box finder">
      <Search :size="18" />
      <input
        ref="input"
        v-model="text"
        role="combobox"
        aria-label="搜索包裹、寄件订单、公告"
        aria-autocomplete="list"
        aria-expanded="true"
        aria-controls="finder-results"
        :aria-activedescendant="active?.key"
        autocomplete="off"
        enterkeyhint="search"
        maxlength="128"
        placeholder="单号、货架号、姓名、手机或公告"
        @keydown="handleKeys"
      />
      <button v-if="text" class="clear" aria-label="清空搜索" @click="clearSearch()">
        <X :size="16" />
      </button>
    </div>
    <div id="finder-results" ref="list" role="listbox" aria-label="搜索结果" class="results">
      <div v-for="g in groups" :key="g.kind" role="group" :aria-label="g.name">
        <p>{{ term ? g.name : '最近的' + g.name }}</p>
        <button
          v-for="item in g.items"
          :id="item.key"
          :key="item.key"
          type="button"
          role="option"
          :aria-selected="item.key === active?.key"
          tabindex="-1"
          @mousedown.prevent
          @click="open(item)"
        >
          <span class="symbol" :class="g.kind"><component :is="g.icon" :size="18" /></span>
          <span class="copy">
            <strong class="truncate">{{ item.title }}</strong>
            <small class="truncate">{{ item.subtitle }}</small>
          </span>
          <ArrowUpRight class="jump" :size="17" />
        </button>
      </div>
    </div>
    <div v-if="loading || searching" class="status" role="status">正在搜索…</div>
    <div v-else-if="parcelError" class="status" role="alert">暂时无法搜索包裹，请稍后重试</div>
    <div v-else-if="failed" class="status" role="alert">
      暂时无法搜索寄件订单 <button class="link" @click="loadOrders">重试</button>
    </div>
    <div v-else-if="!results.length" class="empty" role="status">
      <SearchX :size="28" />{{ term ? '没有匹配的结果，请尝试其他关键词' : '暂无记录' }}
    </div>
    <div class="tip">
      <span>↑ ↓ 选择　Enter 打开　Esc 关闭</span><span v-if="term">每类最多显示 4 条</span>
    </div>
  </Modal>
</template>

<style scoped>
.finder {
  display: flex;
  height: 46px;
  gap: 10px;
}
.clear {
  display: grid;
  place-items: center;
  height: 32px;
  width: 32px;
  margin-right: -6px;
  color: light-dark(#757c88, var(--muted));
}
.results {
  max-height: min(48dvh, 440px);
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
.results p {
  color: var(--muted);
  font-size: 12px;
  margin: 16px 8px 5px;
}
.results button {
  display: flex;
  align-items: center;
  text-align: left;
  padding: 9px 10px;
  gap: 12px;
  width: 100%;
  border-radius: 10px;
}
.results button:hover {
  background: var(--canvas);
}
.results [aria-selected='true'] {
  background: light-dark(#fff6ef, var(--tint));
}
.symbol {
  flex-shrink: 0;
  display: grid;
  place-items: center;
  width: 35px;
  height: 35px;
  border-radius: 10px;
  background: var(--soft);
  color: var(--accent);
}
.orders {
  background: light-dark(#eaf2ff, var(--tint));
  color: var(--blue);
}
.notices {
  background: light-dark(#e6f8f1, var(--tint));
  color: var(--green);
}
.copy {
  min-width: 0;
  flex: 1;
}
.copy strong,
.copy small {
  display: block;
}
.copy strong {
  font-weight: 550;
}
.copy small {
  color: light-dark(#777e8a, var(--muted));
  font-size: 12px;
  margin-top: 2px;
}
.jump {
  color: #c1c6cf;
}
[aria-selected='true'] .jump,
.results button:hover .jump {
  color: var(--accent);
}
.tip,
.status {
  color: var(--muted);
  font-size: 12px;
  margin-top: 14px;
}
.tip {
  display: flex;
  justify-content: space-between;
  padding-top: 12px;
  border-top: 1px solid var(--line);
}
@media (max-width: 560px) {
  .tip {
    display: none;
  }
  .finder input {
    font-size: 16px;
  }
  .finder input::placeholder {
    font-size: 13px;
  }
  .results button {
    padding-inline: 6px;
    gap: 9px;
  }
}
</style>
