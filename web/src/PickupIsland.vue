<script setup lang="ts">
import { computed, ref, onMounted, onUnmounted } from 'vue'
import {
  ArrowUpRight,
  PackageOpen,
  Navigation,
  Ticket,
  Truck,
  RefreshCw,
  WifiOff,
  ChevronDown,
} from '@lucide/vue'
import { studentActivity as activity } from './studentActivity'
import { state, go, offline } from './store'
import { clock } from './station'
import { stage } from './network'
const open = ref(false)
const root = ref<HTMLElement>()
const trigger = ref<HTMLButtonElement>()
const visit = computed(() => activity.visits[0])
const active = computed(() => activity.jobs.find((j) => !j.finished && j.kind === 'delivery'))
const stored = computed(() =>
  state.parcels.filter((p) => p.status === 'stored' && !p.blocked && !p.service),
)
const status = computed(() => {
  const t = visit.value,
    job = active.value
  if (offline.value || activity.error)
    return {
      icon: WifiOff,
      name: offline.value ? '离线' : '待同步',
      detail: '连接恢复后自动更新取件状态',
      color: '#ffc46b',
    }
  if (!activity.ready)
    return { icon: RefreshCw, name: '同步中', detail: '正在查询各站取件和配送进度', color: '#8fcdff' }
  if (t) {
    const name = t.stage === 'called' ? '请取件' : t.stage === 'booked' ? '已预约' : '排队中'
    const hint =
      t.stage === 'called'
        ? '已叫号，请前往服务台'
        : t.stage === 'waiting'
          ? '前方 ' + t.ahead + ' 人 · 约 ' + t.ahead * t.minutes + ' 分钟'
          : t.day.slice(5) + ' ' + (t.slot !== null ? clock(t.slot) : '')
    return { icon: Ticket, name, detail: t.name + ' · ' + hint, color: '#6bf5ae' }
  }
  if (job)
    return {
      icon: Truck,
      name: stage[job.stage] || '配送',
      detail: (activity.sites.find((s) => s.id === job.site)?.name || '宿舍配送') + ' · ' + job.window,
      color: '#69c4ff',
    }
  const n = stored.value.length
  return {
    icon: PackageOpen,
    name: n ? n + ' 件待取' : '已同步',
    detail: n
      ? '可前往 ' + Array.from(new Set(stored.value.map((p) => p.site))).join('、') + ' 取件'
      : '暂无可直接自取的包裹',
    color: n ? '#8fcdff' : '#86eab6',
  }
})
function out(e: Event) {
  if (!root.value?.contains(e.target as Node)) open.value = false
}
function key(e: KeyboardEvent) {
  if (open.value && e.key === 'Escape') {
    open.value = false
    trigger.value?.focus()
  }
}
onMounted(() => {
  document.addEventListener('pointerdown', out)
  document.addEventListener('focusin', out)
  document.addEventListener('keydown', key)
})
onUnmounted(() => {
  document.removeEventListener('pointerdown', out)
  document.removeEventListener('focusin', out)
  document.removeEventListener('keydown', key)
})
</script>
<template>
  <section class="island" ref="root" :style="{ '--shine': status.color }">
    <button
      ref="trigger"
      type="button"
      :aria-expanded="open"
      :aria-label="'取件动态，' + status.name"
      @click="open = !open"
    >
      <component :is="status.icon" :size="16" /><span aria-live="polite"
        ><b :key="status.name">{{ status.name }}</b></span
      ><ChevronDown class="caret" :size="12" />
    </button>
    <Transition>
      <div v-if="open" class="bubble">
        <div>
          <component :is="status.icon" :size="20" /> <strong>{{ status.name }}</strong><small>{{
            offline || activity.error ? '上次同步' : '取件动态'
          }}</small>
        </div>
        <p>{{ status.detail }}</p>
        <div class="actions">
          <button v-if="visit" @click="go('queue', 'site:' + visit.site)">
            查看凭证<ArrowUpRight :size="14" />
          </button>
          <button v-else-if="active" @click="go('network', 'delivery')">
            查看配送<ArrowUpRight :size="14" />
          </button>
          <button v-else @click="go('parcels')">查看包裹<ArrowUpRight :size="14" /></button>
          <button v-if="stored.length || visit" @click="go('walk')">
            <Navigation :size="14" />规划路线
          </button>
        </div>
      </div>
    </Transition>
  </section>
</template>
<style scoped>
.island {
  color: #fff;
  position: relative;
  flex: none;
  isolation: isolate;
}
.island button,
.bubble > div {
  display: flex;
  align-items: center;
  gap: 7px;
}
.island > button {
  background: linear-gradient(140deg, #202229, #040406 75%);
  height: 34px;
  padding: 0 12px;
  box-shadow:
    0 4px 12px #0a23451c,
    inset 0 1px 1px #fff3;
  border-radius: 32px;
  font-size: 12px;
  white-space: nowrap;
  letter-spacing: 0.01em;
}
.island > button svg:first-child,
.bubble strong,
.bubble > div > svg {
  color: var(--shine);
  filter: drop-shadow(0 0 5px color-mix(in srgb, var(--shine) 36%, transparent));
}
.island > button b {
  display: inline-block;
  font-weight: 560;
  animation: reveal 0.5s var(--ease-out);
}
.island button[aria-expanded='true'] .caret {
  transform: rotate(180deg);
}
.caret {
  transition: transform 0.3s;
  color: #b6bbc6;
}
.bubble {
  position: absolute;
  top: calc(100% + 10px);
  left: 0;
  background: linear-gradient(150deg, #22262c, #070709 74%);
  box-shadow: 0 12px 40px #0003;
  width: min(318px, calc(100vw - 54px));
  padding: 20px;
  border-radius: 26px;
  transform-origin: 43px top;
  z-index: 3;
}
.bubble small {
  margin-left: auto;
  color: #b0b5bf;
}
.bubble p {
  font-size: 13px;
  color: #e7eaf0;
  line-height: 1.6;
  margin: 12px 0 16px;
  overflow-wrap: anywhere;
}
.actions button {
  flex: 1;
  justify-content: center;
  background: #ffffff20;
  border-radius: 30px;
  height: 36px;
  font-size: 12px;
  font-weight: 600;
  color: white;
}
.actions button:first-child {
  color: #142029;
  background: var(--shine);
}
.v-enter-active,
.v-leave-active {
  transition:
    opacity 0.2s,
    transform 0.4s cubic-bezier(0.2, 0.86, 0.22, 1);
}
.v-enter-from,
.v-leave-to {
  opacity: 0;
  transform: translateY(-13px) scale(0.55, 0.23);
}
@keyframes reveal {
  from {
    opacity: 0;
    transform: translateY(5px);
  }
}
@media (max-width: 430px) {
  .island > button {
    padding: 0 10px;
    gap: 5px;
  }
}
@media (max-width: 365px) {
  .caret {
    display: none;
  }
}
</style>
