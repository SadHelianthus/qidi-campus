<script setup lang="ts">
import { ref, onMounted } from 'vue'
import Modal from './Modal.vue'
import Scanner from './Scanner.vue'
import { api, notify, type Parcel } from './store'
type Item = Pick<Parcel, 'id' | 'site' | 'recipient' | 'tracking' | 'carrier' | 'shelf'>
const props = defineProps<{ site?: number; token?: string; expected?: number }>()
const emit = defineEmits<{ close: []; success: [] }>()
const token = ref(''),
  items = ref<Item[]>([]),
  error = ref(''),
  busy = ref(false)
async function scan(value: string) {
  if (busy.value) return
  error.value = ''
  if (!value.startsWith('QD2-')) {
    error.value = '请扫描合并取件码'
    return
  }
  busy.value = true
  try {
    const data = await api<{ items: Item[] }>('/verify/group', 'POST', { token: value, site: props.site })
    if (props.expected && !data.items.some((p) => p.id === props.expected))
      throw Error('清单不含当前包裹，请重新扫码')
    token.value = value
    items.value = data.items
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
async function confirm() {
  if (busy.value || !token.value) return
  busy.value = true
  try {
    const result = await api<{ count: number }>('/verify/group', 'POST', {
      token: token.value,
      site: props.site,
      confirm: items.value.map((p) => p.id),
    })
    notify('已一次核验 ' + result.count + ' 件包裹')
    emit('success')
  } catch (e) {
    error.value = (e as Error).message
    items.value = []
    token.value = ''
  } finally {
    busy.value = false
  }
}
onMounted(() => {
  if (props.token) void scan(props.token)
})
</script>
<template>
  <Modal title="核对合并取件" @close="!busy && emit('close')">
    <div class="bundle">
      <template v-if="items.length">
        <small>{{ items[0].site }} · {{ items[0].recipient }}</small>
        <p>请核对以下 {{ items.length }} 件包裹并一并交付</p>
        <ol>
          <li v-for="p in items" :key="p.id">
            <strong>{{ p.shelf }}</strong
            ><span>{{ p.carrier }} · {{ p.tracking }}</span>
          </li>
        </ol>
        <button class="btn primary" :disabled="busy" @click="confirm">确认合并取件</button>
      </template>
      <template v-else-if="!busy"
        ><p>扫描学生出示的合并取件码</p>
        <Scanner @result="scan"
      /></template>
      <p v-else>正在核对…</p>
      <p class="error" v-if="error" role="alert">{{ error }}</p>
    </div>
  </Modal>
</template>
<style scoped>
.bundle {
  display: grid;
  gap: 16px;
}
small {
  color: var(--muted);
}
ol {
  margin: 0;
  padding: 0;
  max-height: 46dvh;
  overflow: auto;
}
li {
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 12px 0;
  border-top: 1px solid var(--line);
}
li span {
  min-width: 0;
  overflow-wrap: anywhere;
  font-size: 13px;
}
li strong {
  flex: none;
}
</style>
