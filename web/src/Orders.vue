<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { ArrowRight, CalendarDays, Plus, RefreshCw, Search } from '@lucide/vue'
import { api, dateTime, notify, refresh, state, today, type Order } from './store'
import ListSkeleton from './ListSkeleton.vue'
import Carrier from './Carrier.vue'
import Pager from './Pager.vue'
import OrderDialog, { actionFor, orderStatus, paymentLabel, type OrderView } from './OrderDialog.vue'

const orders = ref<Order[]>([])
const query = ref('')
const status = ref(state.focus === 'pending' ? 'pending' : '')
const todayOnly = ref(state.focus === 'today')
const payment = ref('')
const page = ref(1)
const size = 10
const loading = ref(false)
const error = ref('')
const view = ref<OrderView>()
const selected = ref<Order>()

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  const day = todayOnly.value ? today() : ''
  return orders.value.filter(
    (o) =>
      (!status.value || status.value === o.status) &&
      (!payment.value ||
        (o.paymentStatus === payment.value && (payment.value !== 'unpaid' || o.status !== 'cancelled'))) &&
      (!todayOnly.value || o.createdAt.startsWith(day)) &&
      (!q ||
        [o.number, o.carrier, o.sender, o.senderPhone, o.recipient, o.phone, o.address].some((s) =>
          s.toLowerCase().includes(q),
        )),
  )
})
const rows = computed(() => filtered.value.slice((page.value - 1) * size, page.value * size))
watch([status, payment, query, todayOnly], () => {
  page.value = 1
})
watch(
  () => filtered.value.length,
  (n) => {
    page.value = Math.min(page.value, Math.max(1, Math.ceil(n / size)))
  },
)

function resetFilters() {
  status.value = payment.value = query.value = ''
  todayOnly.value = false
  page.value = 1
}

function open(next: OrderView, order?: Order) {
  selected.value = order
  view.value = next
}

let initial = true
async function load() {
  if (loading.value) return
  loading.value = true
  error.value = ''
  try {
    orders.value = await api<Order[]>('/orders')
    if (!initial) return
    initial = false
    if (state.focus === 'new' && !state.admin) open('create')
    if (typeof state.focus === 'number' && state.focus > 0) {
      const order = orders.value.find((o) => o.id === state.focus)
      if (order) open('detail', order)
      else notify('未找到这笔寄件订单', 'error')
    }
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    loading.value = false
  }
}
onMounted(load)
watch(
  () => state.messages.find((message) => message.kind === 'order')?.id,
  () => {
    if (!view.value) load()
  },
)

function saved(order: Order) {
  const index = orders.value.findIndex((o) => o.id === order.id)
  if (index === -1) {
    resetFilters()
    orders.value.unshift(order)
  } else {
    orders.value[index] = order
  }
  selected.value = order
  refresh()
}
</script>

<template>
  <div class="page-heading">
    <h1>{{ state.admin ? '寄件订单' : '我的寄件' }}</h1>
    <button v-if="!state.admin" class="btn primary" :disabled="loading" @click="open('create')">
      <Plus :size="17" />我要寄件
    </button>
    <button
      v-if="state.admin || todayOnly"
      class="btn"
      :class="{ 'today-on': todayOnly }"
      :aria-pressed="todayOnly"
      @click="todayOnly = !todayOnly"
    >
      <CalendarDays :size="16" />今日寄件
    </button>
  </div>
  <section class="card orders">
    <div class="toolbar">
      <div class="tabs" role="group" aria-label="按订单状态筛选">
        <button :class="{ active: !status }" :aria-pressed="!status" @click="status = ''">全部</button>
        <button
          v-for="(s, key) in orderStatus"
          :key="key"
          :class="{ active: status === key }"
          :aria-pressed="status === key"
          @click="status = key"
        >
          {{ s.label }}
        </button>
      </div>
      <div class="order-search">
        <select v-model="payment" aria-label="按支付状态筛选">
          <option value="">全部支付状态</option>
          <option value="unpaid">待支付</option>
          <option value="paid">已支付</option>
          <option value="refunded">已退款</option>
        </select>
        <label class="search-box">
          <Search :size="16" />
          <input v-model="query" type="search" placeholder="订单号、姓名、电话" aria-label="搜索寄件订单" />
        </label>
        <button class="btn reload" aria-label="刷新订单" title="刷新订单" :disabled="loading" @click="load">
          <RefreshCw :size="15" />
        </button>
      </div>
    </div>
    <ListSkeleton v-if="loading" label="正在读取订单" />
    <div v-else-if="error" class="empty">
      <p class="error">{{ error }}</p>
      <button class="btn small" @click="load"><RefreshCw :size="14" />重新加载</button>
    </div>
    <div v-else-if="!rows.length" class="empty">
      <p>{{ orders.length ? '没有符合条件的寄件订单' : '暂无寄件订单' }}</p>
      <button v-if="orders.length" class="link" @click="resetFilters">清除筛选</button>
    </div>
    <template v-else>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>订单号</th>
              <th>快递公司</th>
              <th>寄件人 / 收件人</th>
              <th>运费</th>
              <th>订单状态</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="o in rows" :key="o.id">
              <td class="order-id">
                <button class="number" @click="open('detail', o)">{{ o.number }}</button>
                <small>{{ dateTime(o.createdAt) }}</small>
              </td>
              <td class="carrier">
                <Carrier :name="o.carrier" /><small>{{ o.weight }} kg</small>
              </td>
              <td class="route">
                <div>
                  <span>{{ o.sender }}</span><ArrowRight :size="15" class="muted" /><span>{{
                    o.recipient
                  }}</span>
                </div>
                <small :title="o.address">{{ o.address }}</small>
              </td>
              <td class="fee">
                ¥{{ o.fee.toFixed(2) }}
                <small :class="{ unpaid: o.paymentStatus === 'unpaid' && o.status !== 'cancelled' }">{{
                  paymentLabel(o)
                }}</small>
              </td>
              <td class="status">
                <span class="badge" :class="orderStatus[o.status].tone">{{
                  orderStatus[o.status].label
                }}</span>
              </td>
              <td class="actions">
                <button class="link" @click="open('detail', o)">详情</button>
                <button v-if="actionFor(o)" class="link" @click="open(actionFor(o)!.view, o)">
                  {{ actionFor(o)!.label }}
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <Pager v-model="page" :total="filtered.length" :size="size" />
    </template>
  </section>
  <OrderDialog v-if="view" :initial="view" :order="selected" @close="view = undefined" @saved="saved" />
</template>

<style scoped>
.today-on {
  color: var(--accent);
  border-color: currentColor;
  background: var(--soft);
}
.order-search {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-left: auto;
  min-width: 0;
}
.order-search select {
  width: auto;
  font-size: 13px;
}
.order-search .search-box {
  min-width: 0;
}
.order-search .reload {
  padding-inline: 10px;
}
.orders small {
  display: block;
  color: var(--muted);
  margin-top: 5px;
  font-size: 12px;
}
.orders small.unpaid {
  color: var(--accent);
}
.orders .number {
  font-variant-numeric: tabular-nums;
  font-weight: 600;
}
.orders .number:hover {
  color: var(--accent);
}
.route div {
  display: flex;
  align-items: center;
  gap: 7px;
}
.route span,
.route small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.route span {
  max-width: 6em;
}
.route small {
  max-width: min(18em, 15vw);
}
.actions button + button {
  margin-left: 15px;
}
.empty p {
  margin-bottom: 12px;
}
@container (max-width: 860px) {
  .order-search {
    margin-left: 0;
  }
}
.orders {
  container-type: inline-size;
}
@container (max-width: 780px) {
  .order-search {
    width: 100%;
  }
  .order-search .search-box {
    flex: 1;
    width: auto;
  }
  .order-search input {
    min-width: 0;
  }
  .orders table,
  .orders tbody {
    display: block;
    min-width: 0;
  }
  .orders thead {
    display: none;
  }
  .orders tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas: 'id status' 'route route' 'carrier fee' 'actions actions';
    align-items: center;
    gap: 12px;
    padding: 18px;
    border-top: 1px solid var(--line);
  }
  .orders tr td {
    padding: 0;
    border: 0;
    text-align: left;
    height: auto;
  }
  .orders .order-id {
    grid-area: id;
    min-width: 0;
  }
  .orders .number {
    white-space: normal;
    overflow-wrap: anywhere;
    text-align: left;
  }
  .orders .carrier {
    grid-area: carrier;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    column-gap: 8px;
  }
  .orders .fee {
    grid-area: fee;
    text-align: right;
  }
  .orders .route {
    grid-area: route;
    min-width: 0;
  }
  .orders .route small {
    max-width: 100%;
  }
  .orders .status {
    grid-area: status;
    text-align: right;
  }
  .orders .fee small {
    display: inline;
    margin-left: 6px;
  }
  .orders .actions {
    grid-area: actions;
    text-align: right;
  }
  .orders .actions .link {
    min-height: 30px;
  }
}
@container (max-width: 420px) {
  .order-search {
    display: grid;
    grid-template-columns: 1fr auto;
  }
  .order-search .search-box {
    grid-column: 1 / -1;
    grid-row: 1;
  }
}
@container (max-width:780px) {
  .actions button.link {
    background: var(--canvas);
    padding: 6px 13px;
    min-height: 34px;
    border-radius: 8px;
  }
  .actions button.link + button.link {
    margin-left: 8px;
    background: var(--soft);
  }
}
td.fee {
  font-weight: 600;
  color: var(--ink);
}
td.fee small {
  font-weight: 450;
}
.route svg {
  color: var(--muted);
}
@container (min-width:781px) {
  .orders .carrier small {
    margin-left: 34px;
    margin-top: 1px;
  }
}
</style>
