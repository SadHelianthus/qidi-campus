<script setup lang="ts">
import { dark } from './theme'
import dayScene from './art/collection.png'
import nightScene from './art/collection-night.png'
import ThemeSwitch from './ThemeSwitch.vue'
import { reactive, ref, defineAsyncComponent } from 'vue'
import { Box, Image, Eye, EyeOff, GraduationCap, Store, ChevronRight } from '@lucide/vue'
import { signIn, demoLogin, state, notify } from './store'

const WelcomeScene = defineAsyncComponent(() => import('./WelcomeScene.vue'))
const scene = ref(localStorage.getItem('qidi.login.scene') === '3d')
function chooseScene(on: boolean) {
  scene.value = on
  localStorage.setItem('qidi.login.scene', on ? '3d' : 'product')
}
function fallback() {
  chooseScene(false)
  notify('此设备无法显示 3D 场景，已切换为产品图。')
}
const registering = ref(false)
const visible = ref(false)
const pending = ref<'submit' | 'admin' | 'student'>()
const error = ref('')
const form = reactive({ username: '', password: '', confirmation: '', name: '', phone: '' })

function changeMode() {
  registering.value = !registering.value
  error.value = ''
  visible.value = false
  form.password = form.confirmation = ''
}

async function submit(action: 'submit' | 'admin' | 'student') {
  if (pending.value) return
  const { username, password, confirmation, name, phone } = form
  if (registering.value && password !== confirmation) {
    error.value = '两次输入的密码不一致'
    return
  }
  error.value = ''
  pending.value = action
  try {
    if (action !== 'submit') await demoLogin(action)
    else if (registering.value) await signIn({ username, password, name, phone }, true)
    else await signIn({ username, password })
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    pending.value = undefined
  }
}
</script>

<template>
  <div class="entrance" :class="{ registering }">
    <header>
      <div class="login-bar">
        <div class="brand">
          <img src="/mark.svg" alt="" width="24" height="24" />栖递<span>校园驿站</span>
        </div>
        <button
          class="switch-scene"
          :aria-label="scene ? '切换到产品图' : '切换到 3D 场景'"
          @click="chooseScene(!scene)"
        >
          <component :is="scene ? Image : Box" :size="16" />{{ scene ? '产品图' : '3D 场景' }}
        </button>
        <ThemeSwitch />
      </div>
    </header>
    <main class="access" :aria-busy="!!pending">
      <div class="campus" :class="{ model: scene }">
        <WelcomeScene v-if="scene" @unavailable="fallback" />
        <picture v-else aria-hidden="true">
          <img :src="dark ? nightScene : dayScene" width="2172" height="724" alt="" fetchpriority="high" />
        </picture>
      </div>
      <div class="login-content">
        <h1>{{ registering ? '注册学生账号' : '登录栖递' }}</h1>
        <p class="switch">
          {{ registering ? '已有账号？' : '还没有账号？' }}
          <button class="link" :disabled="!!pending" @click="changeMode">
            {{ registering ? '返回登录' : '注册学生账号' }}
          </button>
        </p>
        <form :key="registering ? 'new' : 'existing'" @submit.prevent="submit('submit')">
          <div v-if="registering" class="pair">
            <label class="field">
              姓名
              <input
                v-model="form.name"
                name="name"
                required
                placeholder="真实姓名"
                autocomplete="name"
                minlength="2"
                maxlength="32"
                :disabled="!!pending"
              />
            </label>
            <label class="field">
              联系电话
              <input
                v-model="form.phone"
                name="phone"
                type="tel"
                required
                placeholder="联系电话"
                autocomplete="tel"
                minlength="7"
                maxlength="20"
                :disabled="!!pending"
              />
            </label>
          </div>
          <label class="field">
            <span :class="{ hidden: !registering }">用户名</span>
            <span class="entry">
              <input
                v-model="form.username"
                name="username"
                required
                autocomplete="username"
                minlength="3"
                maxlength="32"
                autocapitalize="off"
                spellcheck="false"
                :disabled="!!pending"
                :placeholder="registering ? '3–32 位，支持字母、数字、_、-' : '请输入用户名'"
              />
            </span>
          </label>
          <div class="field">
            <label :class="{ hidden: !registering }" for="login-password">密码</label>
            <div class="entry">
              <input
                id="login-password"
                v-model="form.password"
                name="password"
                required
                :type="visible ? 'text' : 'password'"
                :minlength="registering ? 8 : 1"
                maxlength="128"
                :placeholder="registering ? '8 至 128 个字符' : '请输入密码'"
                :disabled="!!pending"
                :autocomplete="registering ? 'new-password' : 'current-password'"
              />
              <button
                class="eye icon-btn"
                type="button"
                :aria-label="visible ? '隐藏密码' : '显示密码'"
                :aria-pressed="visible"
                @click="visible = !visible"
              >
                <component :is="visible ? EyeOff : Eye" :size="17" />
              </button>
            </div>
          </div>
          <label v-if="registering" class="field">
            确认密码
            <span class="entry">
              <input
                v-model="form.confirmation"
                name="confirmation"
                :type="visible ? 'text' : 'password'"
                required
                autocomplete="new-password"
                placeholder="请再次输入密码"
                maxlength="128"
                :disabled="!!pending"
              />
            </span>
          </label>
          <p v-if="error" role="alert" class="error">{{ error }}</p>
          <button class="btn primary submit" :disabled="!!pending">
            {{
              pending === 'submit'
                ? registering
                  ? '正在注册…'
                  : '正在登录…'
                : registering
                  ? '注册并登录'
                  : '登录'
            }}
          </button>
        </form>
        <template v-if="!registering && state.demo">
          <p class="divider">一键体验</p>
          <div class="demos">
            <button class="btn" :disabled="!!pending" @click="submit('admin')">
              <Store :size="19" />
              {{ pending === 'admin' ? '正在登录…' : '驿站管理员' }}<ChevronRight :size="15" />
            </button>
            <button class="btn" :disabled="!!pending" @click="submit('student')">
              <GraduationCap :size="20" />
              {{ pending === 'student' ? '正在登录…' : '学生' }}<ChevronRight :size="15" />
            </button>
          </div>
        </template>
      </div>
    </main>
  </div>
</template>
<style scoped>
.entrance {
  min-height: 100dvh;
  background: light-dark(white, black);
}
header {
  background: light-dark(#fafafc, #161617);
  border-bottom: 1px solid light-dark(#00000008, #ffffff0e);
}
.login-bar,
.brand,
.switch-scene {
  display: flex;
  align-items: center;
}
.login-bar {
  margin: auto;
  max-width: 1168px;
  height: 52px;
  padding: 0 24px;
  gap: 23px;
}
.brand {
  margin-right: auto;
  font-size: 20px;
  font-weight: 660;
  letter-spacing: -0.045em;
  gap: 6px;
}
.brand span {
  font-weight: 440;
  font-size: 14px;
  letter-spacing: 0;
  border-left: 1px solid var(--stroke);
  padding-left: 14px;
  margin-left: 9px;
  color: var(--subtle);
  line-height: 1.2;
}
.switch-scene {
  gap: 6px;
  font-size: 13px;
  height: 40px;
}
.switch-scene:hover {
  color: var(--accent);
}
.access {
  padding: clamp(36px, 8.4vh, 116px) 22px 52px;
  text-align: center;
  margin: auto;
}
.campus {
  position: relative;
  width: min(100%, 490px);
  aspect-ratio: 3;
  margin: 0 auto 26px;
  animation: appear 0.4s;
}
.campus img {
  display: block;
  width: 100%;
  height: auto;
  mask-image: linear-gradient(transparent, black 5%, black 96%, transparent);
}
.campus.model {
  min-height: 170px;
  aspect-ratio: 2.25;
}
.login-content {
  width: min(100%, 394px);
  margin: auto;
}
h1 {
  font-size: clamp(32px, 2.9vw, 42px);
  font-weight: 640;
  letter-spacing: -0.03em;
  line-height: 1.25;
}
.switch {
  font-size: 15px;
  color: var(--muted);
  margin-top: 12px;
}
.switch .link {
  font-weight: 440;
}
form {
  margin-top: 32px;
  text-align: left;
}
.hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
.entry {
  position: relative;
  display: block;
}
.eye {
  position: absolute;
  right: 10px;
  top: 50%;
  transform: translateY(-50%);
  z-index: 2;
  color: var(--muted);
}
.eye:active:enabled {
  transform: translateY(-50%) scale(0.94);
}
input {
  font-size: 16px;
  height: 55px;
  border: 1px solid light-dark(#86868b, #6e6e73);
  padding-inline: 17px;
  border-radius: 13px;
  background: transparent;
}
input::placeholder {
  color: var(--muted);
}
input:focus {
  position: relative;
  z-index: 1;
  border-color: var(--brand);
  box-shadow: 0 0 0 1px var(--brand);
}
.entrance:not(.registering) input[name='username'] {
  border-bottom-left-radius: 0;
  border-bottom-right-radius: 0;
}
.entrance:not(.registering) #login-password {
  margin-top: -1px;
  border-top-left-radius: 0;
  border-top-right-radius: 0;
}
#login-password {
  padding-right: 49px;
}
.submit.btn {
  width: 100%;
  height: 48px;
  margin-top: 23px;
  font-size: 17px;
  font-weight: 480;
  border-radius: 99px;
}
.divider {
  color: var(--muted);
  font-size: 13px;
  display: flex;
  align-items: center;
  gap: 16px;
  margin: 38px 0 14px;
}
.divider::before,
.divider::after {
  content: '';
  height: 1px;
  background: var(--line);
  flex: 1;
}
.demos {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}
.demos .btn:not(.primary) {
  color: var(--accent);
  background: transparent;
  box-shadow: none;
  border: 0;
  padding: 0;
  height: 46px;
  gap: 6px;
  font-size: 15px;
  font-weight: 480;
}
.demos .btn:hover:enabled {
  background: var(--soft);
}
.registering .access {
  padding-top: 34px;
}
.registering .campus {
  width: min(100%, 335px);
  margin-bottom: 16px;
}
.registering form {
  display: grid;
  gap: 13px;
  margin-top: 24px;
}
.registering input {
  height: 46px;
  font-size: 15px;
}
.registering .submit {
  margin-top: 9px;
}
.pair {
  display: grid;
  grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
  gap: 12px;
}
@media (max-width: 550px) {
  .login-bar {
    gap: 12px;
    padding: 0 16px;
  }
  .brand span {
    font-size: 12px;
    padding-left: 9px;
    margin-left: 4px;
  }
  .access {
    padding-top: clamp(40px, 10dvh, 84px);
  }
  .campus {
    margin-bottom: 32px;
  }
  .registering input {
    font-size: 16px;
    padding-inline: 11px;
  }
  .registering input::placeholder {
    font-size: 13px;
  }
}
@media (max-width: 360px) {
  .brand span {
    display: none;
  }
  .demos .btn:not(.primary) {
    font-size: 14px;
    gap: 4px;
  }
}
@media (max-height: 740px) {
  .access {
    padding-top: 28px;
    padding-bottom: 20px;
  }
  .campus {
    max-width: 380px;
    margin-bottom: 17px;
  }
  .divider {
    margin-top: 24px;
  }
}
</style>
