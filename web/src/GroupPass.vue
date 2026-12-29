<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted, watch } from 'vue'
import { api, type Parcel } from './store'
import Modal from './Modal.vue'
import { QrCode, RotateCw } from '@lucide/vue'
const props = defineProps<{ items: Parcel[] }>()
const emit = defineEmits<{ close: [] }>()
const selected = ref(props.items.slice(0, 24).map((p) => p.id))
const keys = computed(() => props.items.map((p) => p.id).join(','))
const busy = ref(false),
  error = ref(''),
  image = ref(''),
  seconds = ref(0)
let expires = 0,
  timer = 0,
  disposed = false
watch(keys, () => emit('close'))
async function issue() {
  if (busy.value || selected.value.length < 2) return
  busy.value = true
  error.value = ''
  image.value = ''
  const ids = [...selected.value]
  try {
    const qr = await import('qrcode')
    if (disposed) return
    const pass = await api<{ token: string; expires: number }>('/student/group', 'POST', { ids })
    const encoded = await qr.toDataURL(pass.token, { margin: 3, width: 400, errorCorrectionLevel: 'M' })
    if (disposed) return
    expires = pass.expires * 1000
    seconds.value = Math.max(0, Math.min(60, Math.ceil((expires - Date.now()) / 1000)))
    if (!seconds.value) throw Error('请确认设备时间正确，再生成合并码')
    image.value = encoded
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
function hide(event: Event) {
  if (event.type === 'pagehide' || document.hidden) emit('close')
}
onMounted(() => {
  document.addEventListener('visibilitychange', hide)
  window.addEventListener('pagehide', hide)
  timer = window.setInterval(() => {
    if (!image.value) return
    seconds.value = Math.max(0, Math.min(60, Math.ceil((expires - Date.now()) / 1000)))
    if (!seconds.value) {
      image.value = ''
      error.value = '已过期，请重新生成合并码'
    }
  }, 500)
})
onUnmounted(() => {
  disposed = true
  clearInterval(timer)
  document.removeEventListener('visibilitychange', hide)
  window.removeEventListener('pagehide', hide)
})
</script>
<template>
  <Modal title="合并取件" @close="emit('close')" :width="425">
    <div class="group-pass">
      <p>{{ items[0]?.site }} · {{ selected.length }} 件</p>
      <template v-if="image">
        <img :src="image" alt="合并取件二维码" />
        <strong aria-live="off">{{ seconds }} 秒内有效</strong>
        <small>请确认工作人员核对所有包裹后，再完成取件。</small>
        <button class="link" @click="issue"><RotateCw :size="15" />重新生成</button>
      </template>
      <template v-else>
        <div class="items">
          <label v-for="p in items" :key="p.id">
            <input
              type="checkbox"
              v-model="selected"
              :value="p.id"
              :disabled="busy || (selected.length >= 24 && !selected.includes(p.id))"
            />
            <span
              >{{ p.carrier }}<small>{{ p.tracking }}</small></span
            ><b>{{ p.shelf }}</b>
          </label>
        </div>
        <small>可合并本站 2 至 24 件。生成后，此前这些包裹的本人取件二维码失效。</small>
        <button class="btn primary" :disabled="busy || selected.length < 2" @click="issue">
          <QrCode :size="17" />生成合并码
        </button>
      </template>
      <p class="error" role="alert" v-if="error">{{ error }}</p>
    </div>
  </Modal>
</template>
<style scoped>
.group-pass {
  display: grid;
  gap: 15px;
  text-align: center;
  justify-items: center;
}
.items {
  width: 100%;
  max-height: 40dvh;
  overflow: auto;
}
label {
  display: flex;
  align-items: center;
  gap: 12px;
  text-align: left;
  padding: 15px 0;
  border-bottom: 1px solid var(--line);
  cursor: pointer;
}
label input {
  width: 20px;
  height: 20px;
  accent-color: var(--accent);
  flex: none;
}
label span {
  min-width: 0;
  overflow-wrap: anywhere;
  flex: 1;
}
small {
  display: block;
  line-height: 1.55;
  color: var(--muted);
  font-size: 13px;
}
img {
  width: min(100%, 226px);
  border-radius: 16px;
}
strong {
  font-variant-numeric: tabular-nums;
  font-size: 22px;
}
button {
  display: flex;
  align-items: center;
  gap: 6px;
}
</style>
