<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { Eye, EyeOff, LockKeyhole, ShieldCheck } from '@lucide/vue'
import { roles, api, notify, refresh, state, type User } from './store'
import Modal from './Modal.vue'

function fields() {
  const { name, phone, email, dorm } = state.user
  return { name, phone, email, dorm }
}

const draft = ref(fields())
const changed = computed(() => {
  const { name, phone, email, dorm } = draft.value
  const user = state.user
  return name !== user.name || phone !== user.phone || email !== user.email || dorm !== user.dorm
})
const saving = ref(false)
const error = ref('')

function reset() {
  draft.value = fields()
  error.value = ''
}

async function save() {
  if (saving.value || !changed.value) return
  if (draft.value.name.trim().length < 2) {
    error.value = '姓名至少需要 2 个字'
    return
  }
  error.value = ''
  saving.value = true
  try {
    state.user = await api<User>('/profile', 'PATCH', draft.value)
    reset()
    notify('个人资料已更新')
    await refresh()
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    saving.value = false
  }
}

const passwordModal = ref(false)
const passwords = reactive({ oldPassword: '', newPassword: '', confirmation: '' })
const passwordError = ref('')
const updating = ref(false)
const visible = ref(false)
const passwordFields = [
  { key: 'oldPassword', label: '原密码', hint: '请输入原密码', autocomplete: 'current-password' },
  { key: 'newPassword', label: '新密码', hint: '8 至 128 个字符', autocomplete: 'new-password' },
  { key: 'confirmation', label: '确认新密码', hint: '请再次输入新密码', autocomplete: 'new-password' },
] as const

function closePassword() {
  if (updating.value) return
  passwordModal.value = false
  passwords.oldPassword = passwords.newPassword = passwords.confirmation = ''
  visible.value = false
  passwordError.value = ''
}

async function updatePassword() {
  if (updating.value) return
  const { oldPassword, newPassword, confirmation } = passwords
  if (!newPassword.trim()) {
    passwordError.value = '新密码不能全为空格'
    return
  }
  if (newPassword !== confirmation) {
    passwordError.value = '两次输入的新密码不一致'
    return
  }
  if (newPassword === oldPassword) {
    passwordError.value = '新密码不能与原密码相同'
    return
  }
  passwordError.value = ''
  updating.value = true
  try {
    await api('/password', 'PATCH', { oldPassword, newPassword })
    notify('密码已更新，其他设备已退出登录')
  } catch (e) {
    passwordError.value = (e as Error).message
    return
  } finally {
    updating.value = false
  }
  closePassword()
}
</script>

<template>
  <div class="page-heading"><h1>个人设置</h1></div>
  <div class="settings">
    <section class="card identity">
      <div class="portrait">
        <img :src="state.admin ? '/admin.svg' : '/student.svg'" width="84" height="84" alt="" />
        <div>
          <h2>{{ state.user.name }}</h2>
          <p class="muted">@{{ state.user.username }}</p>
        </div>
      </div>
      <div class="role"><ShieldCheck :size="15" />{{ roles[state.user.role] }}</div>
    </section>
    <div class="options">
      <section class="card">
        <h2>个人资料</h2>
        <form @submit.prevent="save">
          <div class="form-grid">
            <label class="field">
              姓名
              <input
                v-model="draft.name"
                :disabled="saving"
                required
                minlength="2"
                maxlength="32"
                autocomplete="name"
                placeholder="请输入姓名"
              />
            </label>
            <label class="field">
              联系电话
              <input
                v-model="draft.phone"
                :disabled="saving"
                type="tel"
                minlength="7"
                maxlength="20"
                autocomplete="tel"
                placeholder="请输入联系电话"
              />
            </label>
            <label class="field">
              邮箱
              <input
                v-model="draft.email"
                :disabled="saving"
                type="email"
                maxlength="100"
                autocomplete="email"
                placeholder="请输入邮箱地址"
              />
            </label>
            <label class="field">
              所在楼栋
              <input
                v-model="draft.dorm"
                :disabled="saving"
                maxlength="60"
                :placeholder="state.admin ? '请输入办公地点' : '如同大公寓 3 栋 412'"
              />
            </label>
            <p v-if="error" class="error span-2" role="alert">{{ error }}</p>
          </div>
          <div class="actions">
            <button v-if="changed" type="button" class="btn" :disabled="saving" @click="reset">
              撤销修改
            </button>
            <button class="btn primary" :disabled="!changed || saving">
              {{ saving ? '保存中…' : '保存修改' }}
            </button>
          </div>
        </form>
      </section>
      <section class="card security">
        <h2>账号安全</h2>
        <div class="security-row">
          <span class="lock"><LockKeyhole :size="19" /></span>
          <div>
            <h3>登录密码</h3>
            <p class="muted">修改后，其他设备需要重新登录。</p>
          </div>
          <button class="btn" :disabled="saving" @click="passwordModal = true">修改密码</button>
        </div>
      </section>
    </div>
  </div>

  <Modal v-if="passwordModal" title="修改密码" :width="450" @close="closePassword">
    <form id="password" class="passwords" @submit.prevent="updatePassword">
      <input type="hidden" autocomplete="username" :value="state.user.username" />
      <label v-for="item in passwordFields" :key="item.key" class="field">
        {{ item.label }}
        <input
          v-model="passwords[item.key]"
          :type="visible ? 'text' : 'password'"
          :autocomplete="item.autocomplete"
          :placeholder="item.hint"
          :disabled="updating"
          :minlength="item.key === 'oldPassword' ? 1 : 8"
          maxlength="128"
          required
        />
      </label>
      <button type="button" class="reveal" :aria-pressed="visible" @click="visible = !visible">
        <component :is="visible ? EyeOff : Eye" :size="15" /> {{ visible ? '隐藏密码' : '显示密码' }}
      </button>
      <p v-if="state.demo && ['admin', 'student'].includes(state.user.username)" class="note">
        此账号用于演示，改密后需手动输入新密码登录。
      </p>
      <p v-if="passwordError" class="error" role="alert">{{ passwordError }}</p>
    </form>
    <template #footer>
      <button class="btn" :disabled="updating" @click="closePassword">取消</button>
      <button class="btn primary" form="password" :disabled="updating">
        {{ updating ? '提交中…' : '确认修改' }}
      </button>
    </template>
  </Modal>
</template>

<style scoped>
.settings {
  display: grid;
  grid-template-columns: minmax(224px, 1fr) minmax(0, 3fr);
  gap: 20px;
  align-items: start;
  max-width: 1160px;
}
.options {
  display: grid;
  gap: 20px;
}
.options .card {
  padding: 26px;
}
.identity {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 20px;
  padding: 36px 20px;
  text-align: center;
  position: relative;
  isolation: isolate;
  overflow: hidden;
  background: radial-gradient(ellipse at top right, #425476, #151518 70%);
  border-color: transparent;
  color: #f5f5f7;
  padding-bottom: 83px;
}
.identity::before {
  content: '';
  z-index: -1;
  position: absolute;
  inset: 0;
  background: url('./art/skyline.svg') bottom center / 118% auto no-repeat;
  opacity: 0.26;
}
.portrait .muted {
  color: #dce3ef;
}
.portrait {
  min-width: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
}
.portrait img {
  border-radius: 50%;
  border: 4px solid white;
  box-shadow: 0 6px 18px #00000014;
}
.portrait h2,
.portrait p {
  overflow-wrap: anywhere;
}
.portrait h2 {
  font-size: 20px;
}
.portrait p,
.security p {
  font-size: 13px;
  margin-top: 6px;
}
.role {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 13px;
  color: #deebfa;
  background: #f5f5f716;
  border: 1px solid #fafaff40;
  padding: 6px 11px;
  border-radius: 20px;
}
.options h2 {
  margin-bottom: 24px;
}
.options .form-grid {
  gap: 22px;
}
.actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 12px;
  margin-top: 26px;
}
.security-row {
  display: flex;
  align-items: center;
  gap: 14px;
}
.lock {
  display: grid;
  place-items: center;
  width: 42px;
  height: 42px;
  border-radius: 12px;
  color: var(--green);
  background: light-dark(var(--soft), var(--tint));
}
.security-row .btn {
  margin-left: auto;
  flex-shrink: 0;
}
.passwords {
  display: grid;
  gap: 16px;
}
.reveal {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--muted);
  font-size: 13px;
  justify-self: start;
}
.reveal:hover {
  color: var(--accent);
}
.note {
  color: var(--accent);
  background: var(--soft);
  border-radius: 9px;
  font-size: 13px;
  line-height: 1.6;
  padding: 10px 14px;
}
@media (max-width: 1000px) {
  .settings {
    grid-template-columns: minmax(0, 1fr);
  }
  .identity,
  .portrait {
    flex-direction: row;
    text-align: left;
    flex-wrap: wrap;
  }
  .identity {
    justify-content: space-between;
    padding: 20px;
  }
  .identity::before {
    background-position: right -30px bottom;
    background-size: 330px;
    opacity: 0.14;
  }
  .portrait {
    flex-wrap: nowrap;
  }
  .portrait img {
    width: 64px;
    height: 64px;
  }
  .portrait h2 {
    font-size: 18px;
  }
}
@media (max-width: 640px) {
  .settings,
  .options,
  .options .form-grid {
    gap: 16px;
  }
  .options .form-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .options .card,
  .identity {
    padding: 18px;
  }
  .identity,
  .portrait {
    gap: 12px;
  }
  .portrait img {
    width: 52px;
    height: 52px;
  }
  .role {
    font-size: 12px;
  }
  .lock {
    display: none;
  }
  .security p {
    line-height: 1.5;
    font-size: 12px;
  }
}
</style>
