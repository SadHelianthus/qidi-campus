<script setup lang="ts">
import { defineAsyncComponent, onBeforeUnmount, ref } from 'vue'
import { Package, Map, Warehouse, Wallet, ChartNoAxesCombined, Play, ArrowLeft } from '@lucide/vue'
import Campus from './Campus.vue'
import Rehearsal from './Rehearsal.vue'
import Student from './Student.vue'
import Storage from './Storage.vue'
const Tour = defineAsyncComponent(() => import('../Showcase.vue'))
const tabs = [
  { hash: 'campus', name: '数字校园', icon: Map, view: Campus },
  { hash: 'warehouse', name: '三维仓库', icon: Warehouse, view: Storage },
  { hash: 'student', name: '学生取件', icon: Wallet, view: Student },
  { hash: 'dispatch', name: '调度推演', icon: ChartNoAxesCombined, view: Rehearsal },
] as const
const page = ref<(typeof tabs)[number]['hash']>('campus')
const showTour = ref(false)
function navigate() {
  const hash = location.hash.slice(1)
  showTour.value = hash === 'tour'
  if (!showTour.value) page.value = tabs.find((t) => t.hash === hash)?.hash ?? 'campus'
  const name = showTour.value ? '沉浸演示' : tabs.find((t) => t.hash === page.value)?.name
  document.title = name + ' · 栖递在线体验'
  window.scrollTo(0, 0)
}
function closeTour() {
  location.replace('#' + page.value)
}
navigate()
window.addEventListener('hashchange', navigate)
onBeforeUnmount(() => window.removeEventListener('hashchange', navigate))
</script>
<template>
  <div class="demo-page">
    <header class="topbar glass">
      <a class="brand" href="./" aria-label="返回栖递首页"
        ><ArrowLeft :size="17" /><i><Package :size="21" /></i>栖递</a
      >
      <span class="sandbox">模拟数据</span>
      <nav aria-label="体验模块">
        <a
          v-for="tab in tabs"
          :key="tab.hash"
          :href="'#' + tab.hash"
          :aria-current="page === tab.hash ? 'page' : undefined"
        >
          <component :is="tab.icon" :size="17" />{{ tab.name }}
        </a>
      </nav>
      <a class="action" href="#tour"><Play :size="13" fill="currentColor" />沉浸演示</a>
    </header>
    <Tour v-if="showTour" @close="closeTour" />
    <main v-else>
      <component :is="tabs.find((t) => t.hash === page)?.view" />
    </main>
  </div>
</template>
