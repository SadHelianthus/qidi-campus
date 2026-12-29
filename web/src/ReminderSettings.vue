<script setup lang="ts">
import { ref } from 'vue'
import { BellRing, ChevronRight } from '@lucide/vue'
import Modal from './Modal.vue'
import { api, state, notify } from './store'
const student = state.user.role === 'student'
const options = student
  ? [
      ['visit', '预约将开始', '在预约取件前 30 分钟内提醒'],
      ['delivery', '宿舍配送', '接单、临近预约时段和送达进度'],
      ['locker', '智能柜取件', '入柜满 24 小时仍未取件'],
      ['late', '超期未取', '在库超过 72 小时的包裹及人工催取'],
      ['ticket', '工单进展', '收到回复、异常处理和办结通知'],
    ]
  : [['capacity', '容量预警', '货位使用率达到 85% 时提醒']]
const open = ref(false),
  busy = ref(false),
  muted = ref<string[]>([]),
  reason = ref('')
async function start() {
  if (busy.value) return
  busy.value = true
  try {
    muted.value = await api<string[]>('/preferences')
    open.value = true
    reason.value = ''
  } catch (e) {
    notify((e as Error).message, 'error')
  } finally {
    busy.value = false
  }
}
async function save() {
  if (busy.value) return
  busy.value = true
  try {
    await api('/preferences', 'PATCH', muted.value)
    open.value = false
    notify('提醒偏好已保存')
  } catch (e) {
    reason.value = (e as Error).message
  } finally {
    busy.value = false
  }
}
function toggle(k: string) {
  muted.value = muted.value.includes(k) ? muted.value.filter((x) => x !== k) : [...muted.value, k]
}
</script>
<template>
  <button
    class="pref"
    v-if="student || state.admin || state.user.role === 'manager'"
    :disabled="busy"
    @click="start"
  >
    <BellRing :size="17" />提醒偏好<ChevronRight :size="14" />
  </button>
  <Modal v-if="open" title="提醒偏好" @close="!busy && (open = false)">
    <p class="muted">仅在站内接收。入库、取件、支付等必要回执会继续保留。</p>
    <button
      v-for="[key, title, note] in options"
      :key="key"
      :aria-label="title"
      class="choice"
      role="switch"
      :aria-checked="!muted.includes(key)"
      :disabled="busy"
      @click="toggle(key)"
    >
      <span
        ><b>{{ title }}</b
        ><small>{{ note }}</small></span
      ><i></i>
    </button>
    <p v-if="reason" class="error">{{ reason }}</p>
    <template #footer
      ><button class="btn" :disabled="busy" @click="open = false">取消</button
      ><button class="btn primary" :disabled="busy" @click="save">保存偏好</button></template
    >
  </Modal>
</template>
<style scoped>
.pref {
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--accent);
  font-weight: 520;
  margin-bottom: 16px;
}
.choice {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 17px 0;
  text-align: left;
  border-bottom: 1px solid var(--line);
}
small {
  display: block;
  color: var(--muted);
  font-size: 13px;
  margin-top: 3px;
}
.choice i {
  height: 27px;
  width: 46px;
  flex: none;
  background: var(--stroke);
  border-radius: 30px;
  position: relative;
  transition: background 0.24s;
}
.choice i:after {
  content: '';
  position: absolute;
  left: 2px;
  top: 2px;
  width: 23px;
  height: 23px;
  border-radius: 50%;
  background: white;
  box-shadow: 0 1px 5px #1b283655;
  transition: transform 0.3s var(--ease-out);
}
.choice[aria-checked='true'] i {
  background: #29bb60;
}
.choice[aria-checked='true'] i:after {
  transform: translateX(19px);
}
</style>
