<script setup lang="ts">
import { ref, reactive, computed, watch, nextTick, onMounted } from 'vue'
import { Trash2, Pencil, Copy, ChevronDown, Search } from '@lucide/vue'
import { go, state, carriers, api, notify, refresh, type Parcel, type User } from './store'
import { panel, showParcel, parcelStatus } from './parcels'
import Modal from './Modal.vue'
import Carrier from './Carrier.vue'
import { infer, type Warehouse } from './station'
import Scanner from './Scanner.vue'
import Timeline from './Timeline.vue'
import Pass from './Pass.vue'
import GroupVerify from './GroupVerify.vue'
const groupToken = ref('')
function groupComplete() {
  groupToken.value = ''
  showParcel('')
  void refresh()
}
const { view, item } = panel
const title = {
  create: '快递入库',
  shelve: '上架入库',
  edit: '编辑包裹',
  detail: '包裹详情',
  delete: '删除包裹',
  pickup: '取件核验',
  '': '',
}[view]
const busy = ref(false),
  error = ref(''),
  code = ref(''),
  pending = ref(item?.status === 'pending')
const form = reactive({
  tracking: item?.tracking || '',
  carrier: item?.carrier || carriers[0],
  shelf: item?.shelf || '',
  recipientId: item?.recipientId || 0,
})
const search = ref(''),
  expanded = ref(false)
const students = computed(() => state.users.filter((u) => u.role === 'student' && u.enabled))
const recipient = computed(() => students.value.find((u) => u.id === form.recipientId))
const options = computed(() =>
  students.value.filter((u) =>
    [u.name, u.phone, u.username].some((value) => value.toLowerCase().includes(search.value.toLowerCase())),
  ),
)
// The student may have registered in a different browser while the desk was open.
onMounted(async () => {
  if (view !== 'create' && view !== 'edit') return
  const owner = state.user.id
  try {
    const users = await api<User[]>('/users')
    if (state.user.id === owner && state.admin) state.users = users
  } catch (e) {
    error.value = (e as Error).message
  }
})
const candidate = ref(item)
const qrToken = ref(''),
  holder = ref(''),
  size = ref('S'),
  warehouse = ref<Warehouse>()
const auto = ref(false)
onMounted(async () => {
  if (state.admin && ['create', 'shelve', 'edit'].includes(view)) {
    try {
      warehouse.value = await api<Warehouse>('/warehouse')
    } catch {
      /* Manual shelves remain available. */
    }
  }
})
function fillTracking(value: string) {
  error.value = ''
  if (!/^[a-z0-9-]{6,32}$/i.test(value) || value.startsWith('QD1-')) {
    error.value = '请扫描运单条码'
    return
  }
  form.tracking = value
}
watch(
  () => form.tracking,
  (v) => {
    const name = infer(v)
    if (name) form.carrier = name
  },
)
async function scanPickup(value: string) {
  if (checking.value) return
  error.value = ''
  if (/^\d{6}$/.test(value)) {
    code.value = value
    return
  }
  if (value.startsWith('QD2-')) {
    groupToken.value = value
    return
  }
  if (!value.startsWith('QD1-')) {
    error.value = '请扫描栖递取件码'
    return
  }
  checking.value = true
  try {
    const hit = await api<{ parcel: Parcel; holder: string }>('/verify', 'POST', { token: value })
    if (item && item.id !== hit.parcel.id) throw new Error('二维码与当前包裹不匹配')
    candidate.value = hit.parcel
    qrToken.value = value
    holder.value = hit.holder
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    checking.value = false
  }
}
function resetScan() {
  qrToken.value = ''
  code.value = ''
  holder.value = ''
  candidate.value = item
  error.value = ''
}
function flag() {
  if (item) go('issues', 'new:' + item.id)
}

const checking = ref(false)
const studentInput = ref<HTMLInputElement>()
watch(expanded, async (value) => {
  if (value) {
    await nextTick()
    studentInput.value?.focus()
  }
})
watch(code, async (value) => {
  if (item) return
  candidate.value = undefined
  checking.value = false
  if (!/^\d{6}$/.test(value)) return
  checking.value = true
  try {
    const match = await api<Parcel>('/parcels/lookup', 'POST', { pickupCode: value })
    if (code.value === value) candidate.value = match
  } catch (e) {
    if (code.value === value) error.value = (e as Error).message
  } finally {
    if (code.value === value) checking.value = false
  }
})
function close() {
  if (!busy.value) showParcel('')
}
async function copyCode(value: string) {
  try {
    await navigator.clipboard.writeText(value)
    notify('取件码已复制')
  } catch {
    error.value = '复制失败，请长按取件码复制'
  }
}
async function save() {
  if (!state.admin || busy.value || checking.value) return
  busy.value = true
  error.value = ''
  try {
    const url = '/parcels'
    const path = url + '/' + candidate.value?.id
    let message = ''
    if (view === 'create' || view === 'edit') {
      if (!recipient.value) throw new Error('请选择收件人')
      const payload = {
        ...form,
        shelf: pending.value ? '' : auto.value ? 'auto:' + size.value : form.shelf,
      }
      if (view === 'create')
        await api<Parcel>(url, 'POST', { ...payload, status: pending.value ? 'pending' : 'stored' })
      else await api<Parcel>(path, 'PATCH', payload)
      message =
        view === 'edit'
          ? '包裹信息已更新'
          : pending.value
            ? '包裹已登记，等待入库'
            : '入库成功，已向收件人发送通知'
    } else if (view === 'shelve') {
      await api(path, 'PATCH', { status: 'stored', shelf: auto.value ? 'auto:' + size.value : form.shelf })
      message = '上架成功，已生成取件码'
    } else if (view === 'pickup') {
      if (!candidate.value) throw new Error('未找到对应的待取包裹，请核对取件码')
      if (qrToken.value) await api('/verify', 'POST', { token: qrToken.value, confirm: candidate.value.id })
      else await api(path, 'PATCH', { status: 'picked', pickupCode: code.value })
      message = '核验成功，包裹已取件'
    } else if (view === 'delete') {
      await api(path, 'DELETE')
      message = '包裹已删除'
    } else return
    showParcel('')
    notify(message)
    await refresh()
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
function toggleStudents() {
  expanded.value = !expanded.value
  search.value = ''
}
function chooseStudent(id: number) {
  form.recipientId = id
  expanded.value = false
}
</script>
<template>
  <GroupVerify
    v-if="groupToken"
    :token="groupToken"
    :expected="item?.id"
    @close="groupToken = ''"
    @success="groupComplete"
  />
  <Modal v-else :title="title" :width="474" @close="close">
    <form id="parcel-form" @submit.prevent="save">
      <div v-if="view === 'pickup'" class="verify">
        <template v-if="!qrToken">
          <Scanner @result="scanPickup" />

          <p>扫描单件或合并二维码，或输入 6 位取件码</p>
          <input
            aria-label="取件码"
            :disabled="checking && code.length !== 6"
            autocomplete="off"
            type="text"
            inputmode="numeric"
            pattern="[0-9]{6}"
            maxlength="6"
            placeholder="000000"
            required
            v-model.trim="code"
            @input="error = ''"
          /> </template
        ><template v-else>
          <b>{{ holder ? '请核对代取人姓名 · ' + holder : '本人取件码已匹配' }}</b>
          <button type="button" class="link" style="margin-left: 12px" @click="resetScan">
            重扫
          </button></template
        >
      </div>
      <template v-if="view === 'create' || view === 'edit'">
        <div class="tabs" v-if="view === 'create'">
          <button type="button" :class="{ active: !pending }" @click="pending = false">直接入库</button>
          <button type="button" :class="{ active: pending }" @click="pending = true">预登记</button>
        </div>
        <Scanner @result="fillTracking" />
        <label class="field"
          >运单号<input
            v-model.trim="form.tracking"
            placeholder="扫描或输入运单号"
            required
            maxlength="32"
            minlength="6"
            autocomplete="off"
        /></label>
        <label class="field"
          >快递公司<select v-model="form.carrier">
            <option v-for="name in carriers" :key="name">{{ name }}</option>
          </select></label
        >
        <div class="field">
          收件人
          <button
            class="recipient"
            type="button"
            aria-label="选择收件人"
            :aria-expanded="expanded"
            @click="toggleStudents()"
          >
            <span v-if="recipient" class="truncate"
              >{{ recipient.name }}　{{ recipient.phone }}　{{ recipient.dorm }}</span
            ><span v-else class="muted">选择学生</span><ChevronDown :size="16" />
          </button>
          <div class="students" v-if="expanded">
            <label class="search-box"
              ><Search :size="16" /><input
                ref="studentInput"
                placeholder="搜索姓名、手机号、用户名"
                v-model.trim="search"
                @keydown.enter.prevent
            /></label>
            <div>
              <button v-for="u in options" :key="u.id" type="button" @click="chooseStudent(u.id)">
                <b class="truncate">{{ u.name }}</b> {{ u.phone }}
                <small class="truncate">{{ u.dorm || u.username }}</small>
              </button>
              <p v-if="!options.length" class="muted">没有匹配的学生</p>
            </div>
          </div>
        </div>
        <p class="hint" v-if="item && form.recipientId !== item.recipientId && !pending">
          更换收件人将生成新的取件码，原取件码将失效。
        </p>
      </template>
      <template v-else-if="candidate">
        <section class="summary">
          <div>
            <Carrier :name="candidate.carrier" /><span
              class="badge"
              :class="parcelStatus[candidate.status].color"
              >{{ parcelStatus[candidate.status].label }}</span
            >
          </div>
          <p>{{ candidate.tracking }}</p>
        </section>
        <dl>
          <dt>所属站点</dt>
          <dd>{{ candidate.site }}</dd>
          <dt>收件人</dt>
          <dd>{{ candidate.recipient }}</dd>
          <dt>联系电话</dt>
          <dd>{{ candidate.phone || '未填写' }}</dd>
          <template v-if="candidate.shelf"
            ><dt>货架位置</dt>
            <dd>
              <b>{{ candidate.shelf }}</b>
            </dd></template
          >
        </dl>
        <template v-if="view === 'detail'">
          <div class="ticket-code" v-if="!state.admin && !candidate.blocked && candidate.pickupCode">
            <span>取件码</span><strong>{{ candidate.pickupCode }}</strong>
            <button
              type="button"
              class="icon-btn"
              aria-label="复制取件码"
              @click="copyCode(candidate.pickupCode)"
            >
              <Copy :size="16" />
            </button>
          </div>
          <p v-if="candidate.service" class="warning">正在办理站点服务，柜台取件暂时停用。</p>
          <p v-else-if="candidate.blocked" class="warning">
            该包裹有未结异常，已暂停操作。请在异常中心查看进度。
          </p>
          <Pass
            v-if="!candidate.blocked && !state.admin && candidate.status === 'stored'"
            :id="candidate.id"
          />
          <button
            type="button"
            v-if="candidate.status === 'stored' && !candidate.blocked"
            class="link"
            @click="go('network', candidate.id)"
          >
            {{ state.admin ? '调拨或存柜' : '申请送到宿舍' }} →
          </button>
          <Timeline :id="candidate.id" />
        </template>
        <p class="warning" v-if="view === 'delete'">删除后将移除包裹记录和相关通知，此操作无法撤销。</p>
      </template>
      <label v-if="view === 'shelve' || (['edit', 'create'].includes(view) && !pending)" class="field">
        <div class="location">
          货架位置<button type="button" class="link" @click.prevent="auto = !auto">
            {{ auto ? '手动指定' : '智能推荐' }}
          </button>
        </div>
        <select v-if="auto" v-model="size" aria-label="选择包裹大小">
          <option v-for="(label, key) in { S: '小件', M: '中件', L: '大件' }" :key="key" :value="key">
            {{ label }} · {{ warehouse?.recommended[key] || '暂无空位' }}
          </option>
        </select>
        <input
          v-else
          v-model.trim="form.shelf"
          placeholder="例如 A03-12"
          required
          minlength="2"
          maxlength="16"
        />
      </label>
      <p class="hint" v-if="view === 'create'">
        {{
          pending
            ? '到站后可在「待入库」列表中上架并生成取件码。'
            : '入库后自动生成六位取件码，并通知收件人。'
        }}
      </p>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </form>
    <template #footer>
      <template v-if="view === 'detail' && item">
        <button v-if="!state.admin" type="button" class="link" @click="go('network', 'ticket:' + item.id)">
          提交工单
        </button>
        <button v-if="item.service" type="button" class="link" @click="go('network', item.id)">
          查看站点服务
        </button>
        <button v-else-if="item.status !== 'closed'" type="button" class="link" @click="flag">
          {{ item.blocked ? '查看异常' : '反馈异常' }}
        </button>
        <button v-else type="button" class="link" @click="go('issues', 'case:' + item.id)">
          查看结案记录
        </button>
        <template v-if="!item.blocked && state.admin && ['pending', 'stored'].includes(item.status)">
          <button
            class="icon-btn delete"
            aria-label="删除包裹"
            title="删除包裹"
            @click="showParcel('delete', item)"
          >
            <Trash2 :size="17" />
          </button>
          <button class="btn" v-if="item.siteId === 1" @click="showParcel('edit', item)">
            <Pencil :size="15" />编辑
          </button>
          <button v-if="item.status === 'pending'" class="btn primary" @click="showParcel('shelve', item)">
            上架入库
          </button>
          <button v-else class="btn primary" @click="showParcel('pickup', item)">取件核验</button>
        </template>
        <button v-else class="btn" @click="close">关闭详情</button>
      </template>
      <template v-else>
        <button class="btn" type="button" @click="close" :disabled="busy">取消</button>
        <button
          class="btn"
          :class="view === 'delete' ? 'danger' : 'primary'"
          type="submit"
          form="parcel-form"
          :disabled="busy || checking || (view === 'pickup' && !candidate)"
        >
          {{
            checking
              ? '查找中…'
              : busy
                ? '处理中…'
                : view === 'delete'
                  ? '确认删除'
                  : view === 'pickup'
                    ? '确认取件'
                    : view === 'edit'
                      ? '保存修改'
                      : view === 'create' && pending
                        ? '确认登记'
                        : '确认入库'
          }}
        </button>
      </template>
    </template>
  </Modal>
</template>
<style scoped>
form {
  display: grid;
  gap: 17px;
  grid-template-columns: minmax(0, 1fr);
}
.tabs {
  justify-self: start;
}
.recipient,
.students button,
.summary div,
.ticket-code,
.flow p {
  display: flex;
  align-items: center;
  gap: 9px;
}
.recipient,
.students {
  border-radius: 9px;
  border: 1px solid var(--stroke);
  padding: 0 12px;
  background: light-dark(white, var(--paper));
}
.recipient {
  height: 40px;
  justify-content: space-between;
  text-align: left;
}
.students {
  padding: 8px;
  box-shadow: 0 8px 20px #1f273609;
}
.students label {
  width: 100%;
}
.students div {
  max-height: 138px;
  overflow: auto;
  margin-top: 6px;
}
.students button {
  font-size: 13px;
  width: 100%;
  padding: 9px;
  border-radius: 6px;
  text-align: left;
}
.students button:hover {
  background: var(--soft);
}
.students small {
  margin-left: auto;
  color: var(--muted);
}
.students p,
.hint,
.warning {
  font-size: 13px;
  line-height: 1.8;
  color: var(--muted);
}
.summary {
  padding: 16px;
  background: var(--canvas);
  border-radius: 12px;
  overflow-wrap: anywhere;
}
.summary div {
  justify-content: space-between;
}
.summary p {
  font-size: 17px;
  font-weight: 600;
  margin-top: 10px;
}
dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 13px;
}
dt,
time {
  color: var(--muted);
}
dd {
  text-align: right;
  overflow-wrap: anywhere;
}
.flow {
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
.flow p {
  margin-block: 5px;
}
.flow p:first-child svg {
  color: var(--green);
}
time {
  font-size: 13px;
  margin-left: auto;
}
.delete {
  margin-right: auto;
  color: #d45c54;
}
.warning {
  color: light-dark(#bf3932, #ff9b94);
}
.ticket-code,
.verify {
  color: var(--accent);
  border-radius: 12px;
  padding: 15px 18px;
  background: var(--soft);
}
.ticket-code strong {
  margin-left: auto;
  font-size: clamp(19px, 6vw, 25px);
  letter-spacing: 0.08em;
}
.verify {
  text-align: center;
}
.verify svg {
  margin: auto;
}
.verify p {
  font-size: 13px;
  color: light-dark(#924825, #ffceb4);
  margin: 11px 0;
}
.verify input {
  height: 53px;
  letter-spacing: 0.35em;
  text-indent: 0.35em;
  border-color: light-dark(#f9c9a4, #8c6044);
  text-align: center;
  font-size: 23px;
  font-weight: 650;
}
.location {
  display: flex;
  justify-content: space-between;
}
.location .link {
  font-size: 13px;
}
@media (max-width: 440px) {
  form {
    gap: 13px;
  }
  dl {
    gap: 8px;
  }
  .ticket-code {
    padding: 10px 14px;
    gap: 6px;
    font-size: 13px;
  }
  .ticket-code .icon-btn {
    width: 27px;
  }
}
</style>
