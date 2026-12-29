<script lang="ts">
import { api, carriers, dateTime, notify, state, type Order } from './store'

export const orderStatus = {
  pending: { label: '待接单', tone: 'orange' },
  accepted: { label: '待寄出', tone: 'blue' },
  shipped: { label: '已寄出', tone: 'green' },
  cancelled: { label: '已取消', tone: 'gray' },
}

const actions = {
  accept: { label: '确认接单', message: '接单后，学生将无法自行取消订单。', done: '已接单' },
  ship: { label: '标记已寄出', message: '请确认包裹已交给快递员。寄出后不可撤销。', done: '已标记为寄出' },
  pay: { label: '模拟支付', message: '本次支付仅用于流程演示，不会产生真实扣款。', done: '模拟支付成功' },
  cancel: { label: '取消订单', message: '取消后无法恢复这笔订单。', done: '订单已取消' },
}

type Action = keyof typeof actions
export type OrderView = 'create' | 'detail' | Action

export function actionFor(order: Order) {
  let view: Action
  if (state.admin && order.status === 'pending') view = 'accept'
  else if (state.admin && order.status === 'accepted' && order.paymentStatus === 'paid') view = 'ship'
  else if (
    !state.admin &&
    ['pending', 'accepted'].includes(order.status) &&
    order.paymentStatus === 'unpaid'
  )
    view = 'pay'
  else return
  return { view, label: actions[view].label }
}

export function paymentLabel(order: Order) {
  if (order.status === 'cancelled' && order.paymentStatus === 'unpaid') return '已关闭'
  return { paid: '已支付', refunded: '已退款', unpaid: '待支付' }[order.paymentStatus]
}
</script>

<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { CircleAlert, ClipboardCheck, Copy, Truck } from '@lucide/vue'
import Modal from './Modal.vue'

const props = defineProps<{ initial: OrderView; order?: Order }>()
const emit = defineEmits<{ close: []; saved: [order: Order] }>()
const view = ref(props.initial)
const action = computed(() =>
  view.value !== 'create' && view.value !== 'detail' ? actions[view.value] : null,
)
const title = computed(() => action.value?.label ?? (view.value === 'create' ? '我要寄件' : '寄件详情'))
const next = computed(() => props.order && actionFor(props.order))
const cancellable = computed(
  () => props.order?.status === 'pending' || (state.admin && props.order?.status === 'accepted'),
)
const busy = ref(false)
const error = ref('')
const draft = reactive({
  recipient: '',
  phone: '',
  address: '',
  carrier: carriers[0],
  weight: 1,
  note: '',
})
const draftKey = 'qidi.order.' + state.user.id
const restored = ref(false)
const blank = { ...draft }
function clearDraft() {
  Object.assign(draft, blank)
  restored.value = false
  try {
    sessionStorage.removeItem(draftKey)
  } catch {
    /* storage disabled */
  }
}
if (props.initial === 'create') {
  try {
    const value = JSON.parse(sessionStorage.getItem(draftKey) || 'null')
    if (value && value.expires > Date.now()) {
      for (const k of Object.keys(blank) as (keyof typeof blank)[])
        if (typeof value.data[k] === typeof blank[k]) Object.assign(draft, { [k]: value.data[k] })
      restored.value = true
    } else sessionStorage.removeItem(draftKey)
  } catch {
    /* storage disabled */
  }
  watch(
    draft,
    () => {
      try {
        sessionStorage.setItem(draftKey, JSON.stringify({ data: draft, expires: Date.now() + 3600000 }))
      } catch {
        /* storage disabled */
      }
    },
    { flush: 'sync' },
  )
}
const quote = computed(() =>
  draft.weight >= 0.01 && draft.weight <= 50
    ? '¥' + (10 + 3 * (Math.ceil(draft.weight) - 1)).toFixed(2)
    : '—',
)

async function copyNumber(value: string) {
  try {
    await navigator.clipboard.writeText(value)
    notify('订单号已复制')
  } catch {
    notify('复制失败，请选中订单号手动复制', 'error')
  }
}

function switchTo(value: OrderView) {
  error.value = ''
  view.value = value
}

async function submit() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    if (view.value === 'create') {
      const order = await api<Order>('/orders', 'POST', draft)
      clearDraft()
      emit('saved', order)
      notify('寄件申请已提交')
      switchTo('pay')
    } else if (props.order && action.value) {
      const url = '/orders/' + props.order.id
      const result =
        view.value === 'pay'
          ? await api<Order>(url + '/pay', 'POST', {})
          : await api<Order>(url, 'PATCH', {
              status:
                view.value === 'accept' ? 'accepted' : view.value === 'ship' ? 'shipped' : 'cancelled',
            })
      emit('saved', result)
      notify(result.paymentStatus === 'refunded' ? '已取消订单并模拟退款' : action.value.done)
      emit('close')
    }
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Modal :title="title" :width="540" @close="!busy && emit('close')">
    <form v-if="view === 'create'" id="order-draft" class="form-grid" @submit.prevent="submit">
      <div class="span-2 muted" v-if="restored">
        已恢复此标签页的寄件草稿　<button type="button" class="link" @click="clearDraft">清空草稿</button>
      </div>
      <div class="sender-box span-2">
        <span class="pin">寄</span>
        <b>{{ state.user.name }}</b>
        <span class="muted">{{ state.user.phone }}</span>
      </div>
      <label class="field"
        >收件人
        <input
          v-model.trim="draft.recipient"
          placeholder="收件人姓名"
          required
          minlength="2"
          maxlength="32"
        />
      </label>
      <label class="field"
        >联系电话
        <input
          v-model.trim="draft.phone"
          type="tel"
          placeholder="收件人电话"
          required
          minlength="7"
          maxlength="20"
        />
      </label>
      <label class="field span-2"
        >收件地址
        <input
          v-model.trim="draft.address"
          placeholder="省、市、区及详细门牌号"
          required
          minlength="4"
          maxlength="160"
        />
      </label>
      <label class="field"
        >快递公司
        <select v-model="draft.carrier" required>
          <option v-for="name in carriers" :key="name">{{ name }}</option>
        </select>
      </label>
      <label class="field"
        >包裹重量（kg）
        <input
          v-model.number="draft.weight"
          type="number"
          inputmode="decimal"
          min="0.01"
          max="50"
          step="0.01"
          required
        />
      </label>
      <label class="field span-2"
        >备注（选填）
        <textarea
          v-model.trim="draft.note"
          rows="2"
          placeholder="物品类型或寄件要求"
          maxlength="200"
        ></textarea>
      </label>
      <div class="quote span-2">
        <div>预估运费<small>首重 1 kg 10 元，续重每 1 kg 3 元，不足 1 kg 按 1 kg 计</small></div>
        <b>{{ quote }}</b>
      </div>
    </form>
    <template v-else-if="order">
      <div class="order-banner">
        <div>
          <span class="badge" :class="orderStatus[order.status].tone">{{
            orderStatus[order.status].label
          }}</span>
          <div class="serial">
            {{ order.number }}
            <button aria-label="复制订单号" title="复制订单号" @click="copyNumber(order.number)">
              <Copy :size="14" />
            </button>
          </div>
        </div>
        <Truck :size="36" :stroke-width="1.4" />
      </div>
      <div class="addresses">
        <span class="pin">寄</span>
        <div>
          <b>{{ order.sender }}</b><span class="muted">{{ order.senderPhone }}</span>
        </div>
        <span class="pin to">收</span>
        <div>
          <b>{{ order.recipient }}</b><span class="muted">{{ order.phone }}</span>
          <p>{{ order.address }}</p>
        </div>
      </div>
      <dl>
        <dt>申请时间</dt>
        <dd>{{ dateTime(order.createdAt) }}</dd>
        <dt>快递公司</dt>
        <dd>{{ order.carrier }} · {{ order.weight }} kg</dd>
        <template v-if="order.note"
          ><dt>备注</dt>
          <dd>{{ order.note }}</dd></template
        >
        <template v-if="order.paidAt"
          ><dt>支付时间</dt>
          <dd>{{ dateTime(order.paidAt) }}</dd></template
        >
        <dt>运费</dt>
        <dd>
          {{ paymentLabel(order) }}<strong>¥{{ order.fee.toFixed(2) }}</strong>
        </dd>
      </dl>
      <div v-if="action" class="info" :class="{ warning: view === 'cancel' }">
        <CircleAlert :size="16" />
        <span
          >{{ action.message
          }}<template v-if="view === 'cancel' && order.paymentStatus === 'paid'"
            >已支付的运费将自动模拟退款。</template
          ></span
        >
      </div>
      <div v-else-if="order.status === 'accepted' && order.paymentStatus === 'unpaid'" class="info">
        <ClipboardCheck :size="16" />{{
          state.admin ? '学生支付运费后即可标记寄出。' : '驿站已接单，请支付运费。'
        }}
      </div>
    </template>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <template #footer>
      <template v-if="view === 'create'">
        <button class="btn" :disabled="busy" @click="emit('close')">取消</button>
        <button class="btn primary" type="submit" form="order-draft" :disabled="busy">提交申请</button>
      </template>
      <template v-else-if="action">
        <button v-if="view === 'pay'" class="btn" :disabled="busy" @click="emit('close')">稍后支付</button>
        <button v-else class="btn" :disabled="busy" @click="switchTo('detail')">返回详情</button>
        <button
          class="btn"
          :class="view === 'cancel' ? 'danger' : 'primary'"
          :disabled="busy"
          @click="submit"
        >
          {{ view === 'cancel' ? '确认取消订单' : view === 'pay' ? '确认模拟支付' : action.label }}
        </button>
      </template>
      <template v-else>
        <button v-if="cancellable" class="btn danger" @click="switchTo('cancel')">取消订单</button>
        <button v-if="next" class="btn primary" @click="switchTo(next.view)">{{ next.label }}</button>
        <button v-else class="btn" @click="emit('close')">关闭</button>
      </template>
    </template>
  </Modal>
</template>

<style scoped>
.sender-box,
.order-banner,
.quote,
.serial,
.info {
  display: flex;
  align-items: center;
  gap: 10px;
}
.sender-box,
.order-banner,
.quote,
.info {
  background: light-dark(#f7f8fa, var(--tint));
  padding: 14px 16px;
  border-radius: 12px;
}
.sender-box {
  flex-wrap: wrap;
  overflow-wrap: anywhere;
}
.pin {
  display: grid;
  place-items: center;
  flex: none;
  height: 25px;
  width: 25px;
  font-size: 12px;
  font-weight: 600;
  border-radius: 50%;
  color: #fff;
  background: #303442;
}
.pin.to {
  background: var(--accent);
}
textarea {
  min-height: 66px;
}
@media (min-width: 360px) and (max-width: 480px) {
  #order-draft {
    grid-template-columns: minmax(0, 0.9fr) minmax(0, 1.1fr);
    gap: 12px;
  }
  #order-draft input {
    padding-inline: 8px;
  }
}
.order-banner,
.quote {
  justify-content: space-between;
  background: var(--soft);
}
.quote b,
dd strong {
  font-size: 19px;
  letter-spacing: -0.5px;
  color: var(--accent);
  white-space: nowrap;
}
.quote small {
  display: block;
  color: #8d6750;
  font-size: 12px;
  line-height: 1.6;
  margin-top: 4px;
}
.order-banner > svg {
  color: var(--accent);
  flex-shrink: 0;
}
.serial {
  margin-top: 8px;
  font-weight: 600;
  overflow-wrap: anywhere;
}
.serial button {
  color: var(--muted);
  display: inline-flex;
}
.serial button:hover {
  color: var(--accent);
}
.addresses {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 20px 12px;
  position: relative;
  margin: 24px 0;
  line-height: 25px;
  overflow-wrap: anywhere;
}
.addresses::before {
  content: '';
  border-left: 1px dashed #ccd0d7;
  height: 14px;
  position: absolute;
  top: 28px;
  left: 12px;
}
.addresses b {
  margin-right: 12px;
}
.addresses p {
  margin-top: 4px;
  line-height: 1.6;
  font-size: 13px;
}
dl {
  border-top: 1px solid var(--line);
  margin: 0;
  padding-top: 18px;
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 12px;
  font-size: 13px;
  align-items: center;
}
dt {
  color: var(--muted);
}
dd {
  margin: 0;
  text-align: right;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
dd strong {
  margin-left: 10px;
  vertical-align: middle;
}
.info {
  font-size: 13px;
  line-height: 1.6;
  color: light-dark(#5a6375, var(--secondary));
  padding: 12px;
}
.info svg {
  flex-shrink: 0;
}
.info,
.error {
  margin-top: 16px;
}
.warning {
  background: light-dark(#fff2f1, var(--tint));
  color: #b63a35;
}
</style>
