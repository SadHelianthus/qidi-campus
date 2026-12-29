<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { api } from './store'
import Modal from './Modal.vue'
import { QrCode, Download, ShieldCheck, Maximize2 } from '@lucide/vue'
const props = defineProps<{ id: number }>()
const enlarged = ref(false)
const image = ref(''),
  left = ref(0),
  delegate = ref(false),
  name = ref(''),
  error = ref(''),
  busy = ref(false),
  holder = ref('')
let timer = 0,
  expires = 0,
  disposed = false
function toggle() {
  delegate.value = !delegate.value
  image.value = ''
  expires = 0
  error.value = ''
  holder.value = ''
  if (!delegate.value) void issue()
}
async function issue() {
  if (busy.value || disposed) return
  if (delegate.value && !name.value.trim()) {
    error.value = '请先填写代取人姓名'
    return
  }
  busy.value = true
  error.value = ''
  image.value = ''
  try {
    const qr = await import('qrcode')
    const p = await api<{ token: string; expires: number; holder: string }>('/passes/' + props.id, 'POST', {
      holder: delegate.value ? name.value.trim() : '',
    })
    expires = p.expires
    left.value = expires - Math.floor(Date.now() / 1000)
    holder.value = p.holder
    image.value = await qr.toDataURL(p.token, { scale: 10, margin: 4, color: { dark: '#122524' } })
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
async function revoke() {
  busy.value = true
  try {
    await api('/passes/' + props.id, 'DELETE')
    image.value = ''
    holder.value = ''
    error.value = '代取授权已撤销'
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
onMounted(() => {
  issue()
  timer = window.setInterval(() => {
    left.value = Math.max(0, expires - Math.floor(Date.now() / 1000))
    if (!image.value || busy.value) return
    if (delegate.value) {
      if (!left.value) {
        image.value = ''
        error.value = '代取码已过期'
      }
    } else if (left.value <= 5 && !document.hidden) void issue()
  }, 1000)
})
onUnmounted(() => {
  disposed = true
  clearInterval(timer)
})
</script>
<template>
  <section class="pass">
    <header>
      <b><QrCode :size="17" />{{ delegate ? '一次性代取码' : '动态取件码' }}</b
      ><button type="button" class="link" :disabled="busy" @click="toggle">
        {{ delegate ? '本人取件' : '授权代取' }}
      </button>
    </header>
    <div v-if="delegate && !image" class="assign">
      <input placeholder="代取人姓名" v-model="name" maxlength="24" @keydown.enter.prevent="issue" /><button
        type="button"
        class="btn primary"
        :disabled="busy"
        @click="issue"
      >
        生成代取码
      </button>
    </div>
    <button
      v-if="image && left > 0"
      class="code-preview"
      type="button"
      aria-label="放大二维码"
      @click="enlarged = true"
    >
      <img :src="image" alt="取件二维码" /><Maximize2 :size="14" />
    </button>
    <p v-if="busy">正在签发…</p>
    <p v-else-if="image">
      {{ holder ? '代取人 ' + holder + ' · ' : '' }}{{ left }} 秒后{{
        delegate ? '过期' : '失效，自动刷新'
      }}
    </p>
    <p v-if="error" class="error">{{ error }}</p>
    <template v-if="delegate"
      ><p>请只发给本人，10 分钟内可用一次。重新生成将作废上一个代取码。</p>
      <div class="share">
        <a v-if="image" :href="image" class="link" download="栖递代取码.png"
          ><Download :size="14" />保存代取码</a
        ><button type="button" class="link" :disabled="busy" @click="revoke">撤销代取</button>
      </div></template
    >
    <button type="button" class="link" v-else-if="error" @click="issue">重试</button>
    <p v-else><ShieldCheck :size="14" />请向驿站工作人员出示</p>
  </section>
  <Modal
    v-if="enlarged"
    :title="delegate ? '一次性代取码' : '动态取件码'"
    :width="410"
    @close="enlarged = false"
  >
    <div class="full-code">
      <img v-if="image && left > 0" :src="image" alt="放大的取件二维码" />
      <p v-if="busy">正在刷新…</p>
      <p v-else-if="error" class="error">{{ error }}</p>
      <p v-else-if="left > 0">
        {{ holder ? '代取人 ' + holder + ' · ' : '' }}{{ left }} 秒后{{
          delegate ? '过期' : '失效，自动刷新'
        }}
      </p>
      <p v-else>二维码已过期</p>
    </div>
  </Modal>
</template>
<style scoped>
.pass {
  border: 1px solid var(--line);
  border-radius: 17px;
  background: var(--tint);
  padding: 16px;
  text-align: center;
}
header,
header b,
p,
.share,
.assign {
  display: flex;
  align-items: center;
  gap: 8px;
  justify-content: center;
}
header {
  justify-content: space-between;
}
img {
  display: block;
  width: 164px;
  margin: 0 auto;
  border-radius: 11px;
}
.code-preview {
  position: relative;
  margin: 12px auto;
  cursor: zoom-in;
  box-shadow: 0 2px 9px #1225340c;
  border-radius: 12px;
}
.code-preview svg {
  position: absolute;
  right: -21px;
  bottom: 2px;
  color: var(--muted);
}
.full-code {
  text-align: center;
  overflow-wrap: anywhere;
}
.full-code img {
  width: min(100%, 360px, 55dvh);
  margin: 0 auto 14px;
}
.full-code p {
  font-size: 14px;
}
p {
  overflow-wrap: anywhere;
}
p,
.link {
  font-size: 12px;
}
p:not(.error) {
  color: var(--muted);
  margin-top: 4px;
}
.share,
.assign {
  margin: 12px 0;
}
.share {
  gap: 25px;
  margin-bottom: 0;
}
.share a {
  text-decoration: none;
}
</style>
