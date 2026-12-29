<script setup lang="ts">
import { computed, reactive, ref, watch, onMounted } from 'vue'
import { KeyRound, Search } from '@lucide/vue'
import { roles, api, notify, refresh, state, type User } from './store'
import Modal from './Modal.vue'
import Pager from './Pager.vue'

onMounted(refresh)
const statuses = { all: '全部用户', active: '启用中', disabled: '已停用' }
const status = ref<keyof typeof statuses>('all')
const role = ref('')
const query = ref('')
const page = ref(1)
const size = 10
const hasDemoAccounts = computed(() => state.demo && state.admin && state.users.some((u) => u.demoAccount))

const filtered = computed(() => {
  const text = query.value.trim().toLowerCase()
  return state.users.filter(
    (user) =>
      (status.value === 'all' || user.enabled === (status.value === 'active')) &&
      (!role.value || user.role === role.value || (role.value === 'demo' && user.demoAccount)) &&
      (!text ||
        [user.username, user.name, user.phone, user.email, user.dorm, user.siteName].some((s) =>
          s.toLowerCase().includes(text),
        )),
  )
})
const rows = computed(() => filtered.value.slice((page.value - 1) * size, page.value * size))
watch([status, role, query], () => {
  page.value = 1
})
watch(
  () => filtered.value.length,
  (n) => {
    page.value = Math.min(page.value, Math.max(1, Math.ceil(n / size)))
  },
)

function clear() {
  status.value = 'all'
  role.value = query.value = ''
}

const selected = ref<User>()
const dialog = ref<'detail' | 'access' | 'password'>('detail')
const canSetPassword = computed(
  () => hasDemoAccounts.value && selected.value?.demoAccount && selected.value.role !== 'admin',
)
const passwords = reactive({ oldPassword: '', newPassword: '', confirmation: '' })
const busy = ref(false)
const error = ref('')
function open(user: User, confirm = false) {
  selected.value = user
  dialog.value = confirm ? 'access' : 'detail'
  error.value = ''
}
function close() {
  if (busy.value) return
  selected.value = undefined
  passwords.oldPassword = passwords.newPassword = passwords.confirmation = ''
  error.value = ''
}

async function setDemoPassword() {
  const user = selected.value
  if (!user || !canSetPassword.value || busy.value) return
  const { oldPassword, newPassword, confirmation } = passwords
  if (!newPassword.trim() || Array.from(newPassword).length < 8) {
    error.value = '演示密码至少需要 8 个字符，不能全为空格'
    return
  }
  if (newPassword !== confirmation) {
    error.value = '两次输入的演示密码不一致'
    return
  }
  if (newPassword === oldPassword) {
    error.value = '演示密码不能与管理员密码相同'
    return
  }
  error.value = ''
  busy.value = true
  try {
    await api('/users/' + user.id + '/demo-password', 'PATCH', { oldPassword, newPassword })
    notify(user.enabled ? '已为 ' + user.username + ' 设置演示密码' : '密码已设置，启用账号后可登录')
  } catch (e) {
    passwords.oldPassword = ''
    error.value = (e as Error).message
    return
  } finally {
    busy.value = false
  }
  close()
}

async function changeAccess() {
  const user = selected.value
  if (!user || user.role === 'admin' || busy.value) return
  busy.value = true
  error.value = ''
  try {
    const updated = await api<User>('/users/' + user.id, 'PATCH', { enabled: !user.enabled })
    selected.value = undefined
    notify(updated.enabled ? '已启用该账号' : '已停用该账号')
    await refresh()
  } catch (e) {
    if (selected.value) error.value = (e as Error).message
    else notify((e as Error).message, 'error')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="page-heading"><h1>用户管理</h1></div>
  <section class="card directory">
    <div class="toolbar">
      <div class="tabs" role="group" aria-label="账号状态">
        <button
          v-for="(label, key) in statuses"
          :key="key"
          :class="{ active: status === key }"
          :aria-pressed="status === key"
          @click="status = key"
        >
          {{ label }}
        </button>
      </div>
      <div class="filters">
        <select v-model="role" aria-label="按角色筛选">
          <option value="">全部角色</option>
          <option v-if="hasDemoAccounts" value="demo">演示账号</option>
          <option value="admin">超级管理员</option>
          <option value="manager">站点管理员</option>
          <option value="driver">配送员</option>
          <option value="courier">快递员</option>
          <option value="student">学生</option>
        </select>
        <label class="search-box">
          <Search :size="16" />
          <input
            v-model="query"
            type="search"
            aria-label="搜索用户"
            placeholder="姓名、账号、电话、楼栋或站点"
          />
        </label>
      </div>
    </div>
    <div v-if="!rows.length" class="empty">
      <p>暂无匹配的用户</p>
      <button class="link" @click="clear">清除筛选</button>
    </div>
    <template v-else>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>用户</th>
              <th>角色</th>
              <th>联系方式</th>
              <th>楼栋或站点</th>
              <th>账号状态</th>
              <th>操作</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="user in rows" :key="user.id">
              <td class="identity">
                <button class="person" @click="open(user)">
                  <img v-if="user.role === 'admin'" src="/admin.svg" width="36" height="36" alt="" />
                  <span v-else class="initial" :class="'tint-' + (user.id % 5)" aria-hidden="true">{{
                    Array.from(user.name)[0]
                  }}</span>
                  <span class="truncate"
                    ><strong>{{ user.name }}</strong
                    ><small>{{ user.username }}</small></span
                  >
                </button>
              </td>
              <td class="role">{{ roles[user.role] }}<small v-if="user.demoAccount">演示账号</small></td>
              <td class="contact">
                {{ user.phone.replace(/^(.{3}).+(.{3})$/, '$1••••$2') || '—' }}
                <small class="truncate">{{ user.email.replace(/^(.).*@/, '$1•••@') || '—' }}</small>
              </td>
              <td class="dorm">
                <span class="truncate">{{
                  user.siteName || user.dorm.replace(/(栋|楼|幢).+$/, '$1 ···') || '—'
                }}</span>
              </td>
              <td class="status">
                <span class="badge" :class="user.enabled ? 'green' : 'gray'">{{
                  user.enabled ? '启用中' : '已停用'
                }}</span>
              </td>
              <td class="actions">
                <button class="link" @click="open(user)">详情</button>
                <button
                  v-if="user.role !== 'admin'"
                  class="link"
                  :class="{ disable: user.enabled }"
                  @click="open(user, true)"
                >
                  {{ user.enabled ? '停用' : '启用' }}
                </button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <Pager v-model="page" :total="filtered.length" :size="size" />
    </template>
  </section>

  <Modal v-if="selected && dialog === 'detail'" title="用户详情" :width="440" @close="close">
    <div class="summary">
      <h2>{{ selected.name }}</h2>
      <span class="badge" :class="selected.enabled ? 'green' : 'gray'">{{
        selected.enabled ? '启用中' : '已停用'
      }}</span>
    </div>
    <dl>
      <dt>用户名</dt>
      <dd>{{ selected.username }}</dd>
      <dt>角色</dt>
      <dd>{{ roles[selected.role] }}</dd>
      <dt>手机号</dt>
      <dd>{{ selected.phone || '未填写' }}</dd>
      <dt>邮箱</dt>
      <dd>{{ selected.email || '未填写' }}</dd>
      <dt>{{ selected.site ? '所属站点' : '所在楼栋' }}</dt>
      <dd>{{ selected.siteName || selected.dorm || '未填写' }}</dd>
    </dl>
    <button v-if="canSetPassword" class="demo-key" @click="dialog = 'password'">
      <KeyRound :size="16" aria-hidden="true" />
      设置演示密码
    </button>
    <template #footer>
      <button v-if="selected.role !== 'admin'" class="btn" @click="dialog = 'access'">
        {{ selected.enabled ? '停用账号' : '启用账号' }}
      </button>
      <button class="btn primary" @click="close">关闭</button>
    </template>
  </Modal>
  <Modal
    v-else-if="selected && dialog === 'password' && canSetPassword"
    title="设置演示密码"
    :width="440"
    @close="close"
  >
    <form id="demo-password" class="password-form" @submit.prevent="setDemoPassword">
      <div class="demo-target">
        <strong>{{ selected.name }} · {{ selected.username }}</strong>
        <p>
          {{
            selected.enabled ? '保存后，该演示账号会退出所有设备。' : '该账号已停用，启用后才能用新密码登录。'
          }}
        </p>
      </div>
      <input hidden type="hidden" autocomplete="section-admin username" :value="state.user.username" />
      <label class="field">
        管理员当前密码
        <input
          type="password"
          v-model="passwords.oldPassword"
          autocomplete="section-admin current-password"
          :disabled="busy"
          placeholder="输入你的登录密码以确认身份"
          required
        />
      </label>
      <input hidden type="hidden" autocomplete="section-demo username" :value="selected.username" />
      <label class="field">
        演示账号新密码
        <input
          type="password"
          v-model="passwords.newPassword"
          autocomplete="section-demo new-password"
          :disabled="busy"
          minlength="8"
          maxlength="128"
          placeholder="8 至 128 个字符"
          required
        />
      </label>
      <label class="field">
        确认新密码
        <input
          type="password"
          v-model="passwords.confirmation"
          autocomplete="section-demo new-password"
          :disabled="busy"
          minlength="8"
          maxlength="128"
          placeholder="再次输入演示密码"
          required
        />
      </label>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </form>
    <template #footer>
      <button class="btn" :disabled="busy" @click="close">取消</button>
      <button class="btn primary" form="demo-password" :disabled="busy">
        {{ busy ? '保存中…' : '确认设置' }}
      </button>
    </template>
  </Modal>
  <Modal
    v-else-if="selected && dialog === 'access'"
    :title="selected.enabled ? '停用账号' : '启用账号'"
    :width="410"
    @close="close"
  >
    <p class="explain">
      <strong>{{ selected.name }}（{{ selected.username }}）</strong>
    </p>
    <p class="explain">
      {{
        selected.enabled
          ? '停用后，该用户会退出所有设备，在重新启用前无法登录。历史包裹和订单仍会保留。'
          : '启用后，该用户可以使用原密码重新登录，继续使用原有功能。'
      }}
    </p>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <template #footer>
      <button class="btn" :disabled="busy" @click="close">取消</button>
      <button
        class="btn"
        :class="selected.enabled ? 'danger' : 'primary'"
        :disabled="busy"
        @click="changeAccess"
      >
        {{ busy ? '处理中…' : selected.enabled ? '确认停用' : '确认启用' }}
      </button>
    </template>
  </Modal>
</template>

<style scoped>
.directory {
  container-type: inline-size;
}
.filters {
  display: flex;
  align-items: center;
  margin-left: auto;
  min-width: 0;
  gap: 10px;
}
.filters select {
  width: auto;
  font-size: 13px;
}
.filters .search-box {
  min-width: 0;
}
.person,
.summary {
  display: flex;
  align-items: center;
  gap: 12px;
  text-align: left;
}
.person {
  max-width: 100%;
}
.person:hover strong {
  color: var(--accent);
}
.person strong {
  font-weight: 600;
}
.person img,
.initial {
  width: 36px;
  height: 36px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  font-size: 14px;
  font-weight: 600;
  flex-shrink: 0;
}
.tint-0 {
  background: light-dark(#f1ecfc, var(--tint));
  color: light-dark(#7358b0, #c8b5f4);
}
.tint-1 {
  background: light-dark(#fff0e3, var(--tint));
  color: var(--accent);
}
.tint-2 {
  background: light-dark(#e3f4ee, var(--tint));
  color: var(--green);
}
.tint-3 {
  background: light-dark(#e8f0ff, var(--tint));
  color: var(--blue);
}
.tint-4 {
  background: light-dark(#ffeaf0, var(--tint));
  color: light-dark(#ac4962, #fea5bb);
}
.directory small {
  display: block;
  margin-top: 4px;
  font-size: 12px;
  color: var(--muted);
}
.truncate {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 12cqw;
}
.contact small {
  max-width: 17cqw;
}
.actions button + button {
  margin-left: 16px;
}
.actions .disable {
  color: var(--muted);
}
.actions .disable:hover {
  color: light-dark(#c54236, #ff9a8f);
}
.empty p {
  margin-bottom: 10px;
}
.summary {
  margin-bottom: 18px;
}
.summary h2,
.explain,
dd {
  overflow-wrap: anywhere;
}
.summary .badge {
  flex-shrink: 0;
}
dl {
  margin: 0;
  display: grid;
  grid-template-columns: 5em minmax(0, 1fr);
  gap: 16px;
}
dt {
  color: var(--muted);
}
dd {
  margin: 0;
}
.explain {
  line-height: 1.8;
}
.explain + .explain {
  margin-top: 8px;
}
.demo-key {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 22px;
  padding: 11px 15px;
  border-radius: 14px;
  background: var(--tint);
  color: var(--accent);
  font-weight: 600;
}
.demo-key:hover {
  background: color-mix(in srgb, var(--accent) 12%, var(--tint));
}
.password-form {
  display: grid;
  gap: 16px;
}
.demo-target {
  border-radius: 16px;
  padding: 14px 16px;
  background: var(--tint);
  overflow-wrap: anywhere;
}
.demo-target p {
  margin-top: 6px;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.5;
}
@container (max-width: 820px) {
  .directory table,
  .directory tbody {
    display: block;
    min-width: 0;
  }
  .directory thead {
    display: none;
  }
  .directory tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 12px;
    padding: 18px;
    grid-template-areas: 'identity status' 'contact contact' 'dorm role' 'actions actions';
    align-items: center;
    border-top: 1px solid var(--line);
  }
  .directory tr td {
    padding: 0;
    border: 0;
    height: auto;
    text-align: left;
  }
  .directory .identity {
    grid-area: identity;
  }
  .directory .status {
    grid-area: status;
    text-align: right;
  }
  .directory .contact {
    grid-area: contact;
  }
  .directory .dorm {
    grid-area: dorm;
  }
  .directory .role {
    grid-area: role;
    color: var(--muted);
    text-align: right;
  }
  .directory .actions {
    grid-area: actions;
    text-align: right;
  }
  .directory .truncate {
    max-width: 100%;
  }
}
@container (max-width: 700px) {
  .filters {
    width: 100%;
  }
  .filters .search-box {
    flex: 1;
    width: auto;
  }
  .filters input {
    min-width: 0;
  }
}
</style>
