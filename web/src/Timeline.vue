<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { api, dateTime } from './store'
const props = defineProps<{ id: number }>()
const events = ref<{ title: string; detail: string; at: string }[]>([]),
  error = ref('')
onMounted(async () => {
  try {
    events.value = await api('/trace/' + props.id)
  } catch (e) {
    error.value = (e as Error).message
  }
})
</script>
<template>
  <section class="trace">
    <h3>物流时间线</h3>
    <p v-if="error || !events.length" class="muted">{{ error || '暂无轨迹记录' }}</p>
    <div v-for="(e, i) in events" :key="i">
      <time>{{ dateTime(e.at) }}</time
      ><b>{{ e.title }}</b>
      <p>{{ e.detail }}</p>
    </div>
  </section>
</template>
<style scoped>
.trace {
  margin-top: 16px;
  font-size: 13px;
}
h3 {
  margin-bottom: 14px;
}
.trace div {
  margin-left: 6px;
  padding: 0 0 14px 17px;
  border-left: 1px solid var(--stroke);
  position: relative;
}
.trace div:last-child {
  border-color: transparent;
}
.trace div:before {
  content: '';
  position: absolute;
  width: 9px;
  height: 9px;
  border-radius: 50%;
  left: -5px;
  top: 5px;
  background: var(--stroke);
}
.trace div:first-of-type:before {
  background: var(--brand);
  box-shadow: 0 0 0 4px var(--soft);
}
time {
  float: right;
  font-size: 12px;
}
time,
p {
  color: var(--muted);
}
</style>
