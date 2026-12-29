<script setup lang="ts">
import { computed } from 'vue'
import { ChevronLeft, ChevronRight } from '@lucide/vue'
const props = defineProps<{ total: number; size: number }>()
const page = defineModel<number>({ required: true })
const max = computed(() => Math.max(1, Math.ceil(props.total / props.size)))
const pages = computed(() => {
  const start = Math.max(1, Math.min(page.value - 2, max.value - 4))
  return Array.from({ length: Math.min(5, max.value) }, (_, i) => start + i)
})
</script>
<template>
  <div class="pager">
    <span>共 {{ total.toLocaleString() }} 条</span>
    <button aria-label="上一页" :disabled="page <= 1" @click="page--"><ChevronLeft :size="16" /></button>
    <button v-for="n in pages" :key="n" :class="{ current: page === n }" @click="page = n">{{ n }}</button>
    <button aria-label="下一页" :disabled="page >= max" @click="page++"><ChevronRight :size="16" /></button>
    <select v-if="max > 5" v-model="page" aria-label="跳至页码">
      <option v-for="n in max" :key="n" :value="n">{{ n }} / {{ max }}</option>
    </select>
  </div>
</template>
<style scoped>
.pager {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  color: var(--muted);
  gap: 5px;
  padding: 18px 22px;
  font-size: 13px;
}
span {
  margin-right: auto;
}
button {
  display: grid;
  place-items: center;
  border-radius: 7px;
  min-width: 30px;
  padding: 0 4px;
  height: 30px;
  font-size: 13px;
}
button.current,
button:hover {
  background: var(--soft);
  color: var(--accent);
}
select {
  width: auto;
  height: 30px;
  padding: 0 6px;
  margin-left: 8px;
  font-size: 12px;
}
@media (max-width: 520px) {
  .pager {
    padding: 14px;
    gap: 2px;
  }
  .pager button:not(.current):not(:first-of-type):not(:last-of-type) {
    display: none;
  }
}
</style>
