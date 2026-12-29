<script setup lang="ts">
import { computed } from 'vue'
import {
  ArrowUpRight,
  ChevronsRight,
  ArrowLeftRight,
  MapPin,
  Truck,
  Package,
  CircleAlert,
  LockKeyhole,
  CircleCheck,
} from '@lucide/vue'
import { studentActivity } from './studentActivity'
import { stage } from './network'
import { state, go, type Parcel } from './store'
const props = defineProps<{ current?: Parcel }>()
// Prefer the pass the student is reading. If that pass is for in-person collection,
// keep an existing dispatch visible and identify its parcel by the last four digits.
const job = computed(() => {
  const open = studentActivity.jobs.filter(
    (j) =>
      !j.finished &&
      state.parcels.some(
        (p) =>
          p.recipientId === state.user.id &&
          p.id === j.parcel &&
          p.status === 'stored' &&
          p.service === j.kind,
      ),
  )
  return (
    open.find((j) => j.parcel === props.current?.id) || open.find((j) => j.kind === 'delivery') || open[0]
  )
})
const parcel = computed(() =>
  job.value ? state.parcels.find((p) => p.id === job.value?.parcel) : props.current,
)
const view = computed(() => {
  const j = job.value
  const p = parcel.value
  if (!j) {
    if (p?.blocked || p?.service)
      return {
        title: p.service ? '站点服务中' : '异常处理中',
        subtitle: p.site,
        action: '查看进度',
        icon: p.service ? Package : CircleAlert,
        steps: [],
        step: 0,
      }
    return {
      title: '需要送到宿舍？',
      subtitle: p ? p.site + ' · 尾号 ' + p.tracking.slice(-4) : '有可配送的包裹时，可在这里申请送达。',
      action: p ? '申请配送' : '站点服务',
      icon: Truck,
      steps: [],
      step: 0,
    }
  }
  if (j.kind === 'locker')
    return {
      title: stage[j.stage] || '自助取件',
      subtitle: p?.site + ' · ' + j.door + ' 号柜',
      action: '查看柜门',
      icon: LockKeyhole,
      steps: ['已存柜', '已开门', '已取件'],
      step: j.stage === 'opened' ? 1 : 0,
    }
  if (j.kind === 'transfer') {
    const dest = studentActivity.sites.find((s) => s.id === j.dest)
    return {
      title: '跨站调拨中',
      subtitle: dest ? '前往 ' + dest.name : '等待接收站入库',
      action: '查看调拨',
      icon: ArrowLeftRight,
      steps: ['已发出', '运输中', '已接收'],
      step: 1,
    }
  }
  const interrupted = ['rebook', 'returning', 'failed'].includes(j.stage)
  return {
    title: stage[j.stage] || '宿舍配送',
    subtitle: interrupted
      ? j.reason || '请查看配送单'
      : (j.building || '宿舍配送') + ' · ' + (j.window || '尽快送达'),
    action: j.stage === 'arrived' ? '前往签收' : '查看配送',
    icon: interrupted ? CircleAlert : Truck,
    steps: interrupted ? [] : ['已申请', '配送中', '待签收', '已完成'],
    step: j.stage === 'arrived' ? 2 : j.stage === 'onway' ? 1 : 0,
  }
})
function open() {
  const p = parcel.value
  if (p?.blocked && !p.service) go('issues', 'case:' + p.id)
  else go('network', p?.id || 'delivery')
}
</script>
<template>
  <button class="activity" :class="{ active: job, paused: view.icon === CircleAlert }" @click="open">
    <span class="halo" aria-hidden="true"></span>
    <span class="context">
      <span class="symbol"><component :is="view.icon" :size="18" /></span>
      <span>{{
        job?.kind === 'locker' ? '自助柜' : job?.kind === 'transfer' ? '站点调拨' : '宿舍配送'
      }}</span>
      <span v-if="job" class="tail">尾号 {{ parcel?.tracking.slice(-4) }}</span>
      <span class="action">{{ view.action }}<ArrowUpRight :size="14" /></span>
    </span>
    <svg
      v-if="!job && !parcel?.service && !parcel?.blocked"
      class="trail"
      viewBox="0 0 238 85"
      aria-hidden="true"
    >
      <path
        d="M11 67H44Q52 67 52 59V43Q52 34 61 34H101Q110 34 110 43V53Q110 61 118 61H158Q166 61 166 53V21Q166 13 174 13H219"
        stroke="#a3daff"
        stroke-dasharray="5 6"
        stroke-linecap="round"
        stroke-width="2"
        fill="none"
      />
      <circle cx="11" cy="67" r="11" fill="white" opacity=".22" />
      <circle cx="11" cy="67" r="5" fill="white" />
      <circle cx="219" cy="13" r="13" fill="#49b7ff" opacity=".29" />
      <circle cx="219" cy="13" r="6" fill="#8ddbff" />
    </svg>
    <span class="main" aria-live="polite" aria-atomic="true">
      <b>{{ view.title }}</b>
      <span class="summary"
        ><MapPin v-if="parcel" :size="13" /><span class="truncate">{{ view.subtitle }}</span></span
      >
    </span>
    <span
      v-if="view.steps.length"
      class="tracker"
      :style="{ '--position': (100 * view.step) / (view.steps.length - 1) + '%' }"
    >
      <span class="guide"><i /></span>
      <span
        v-for="(s, i) of view.steps"
        :key="s"
        class="point"
        :class="{ done: i <= view.step, current: i === view.step }"
      >
        <span
          ><CircleCheck v-if="i < view.step" :size="15" /><ChevronsRight
            v-else-if="i === view.step"
            :size="15"
        /></span>
        <small>{{ s }}</small>
      </span>
    </span>
    <small v-if="studentActivity.error" class="stale">进度未同步，点按核对</small>
  </button>
</template>
<style scoped>
.activity {
  --signal: #9fdfff;
  width: 100%;
  display: flex;
  flex-direction: column;
  align-items: stretch;
  justify-content: space-between;
  color: #fff;
  text-align: left;
  position: relative;
  isolation: isolate;
  overflow: hidden;
  padding: clamp(18px, 2.4vw, 26px);
  border-radius: 26px;
  background:
    radial-gradient(115% 165% at 104% -12%, #32678d 0%, transparent 74%),
    linear-gradient(125deg, #101b30, #1c2f49);
  box-shadow:
    0 8px 24px -14px #18355f80,
    inset 0 0 0 1px #ffffff16;
}
.halo {
  position: absolute;
  inset: 0;
  z-index: -1;
  overflow: hidden;
}
.halo::after {
  content: '';
  position: absolute;
  z-index: -1;
  width: 56%;
  aspect-ratio: 1;
  right: -10%;
  top: 31%;
  transform: rotate(-26deg);
  opacity: 0.2;
  border-radius: 36% 64% 51% 49%;
  box-shadow:
    0 0 0 1px #d2ebff7d,
    0 0 0 17px #a3c1ef30,
    0 0 0 18px #d2ebff59,
    0 0 0 42px #b3cdff29,
    0 0 0 43px #d2ebff45,
    0 0 0 79px #c8d9ff22,
    0 0 0 80px #d2ebff45;
}
.activity.active {
  --signal: #63ebcb;
  background:
    radial-gradient(115% 165% at 104% -12%, #155f62 0%, transparent 74%),
    linear-gradient(125deg, #101619, #102629);
}
.activity.paused {
  --signal: #ffd696;
  background: #271f1a;
}
.activity:active {
  transform: scale(0.986);
}
.trail {
  position: absolute;
  opacity: 0.76;
  right: 6%;
  width: 47%;
  bottom: 27%;
  z-index: -1;
}
@container student (max-width:780px) {
  .trail {
    display: none;
  }
}
.main {
  display: grid;
  min-width: 0;
  gap: 3px;
  margin-top: 18px;
}
.main b {
  font-size: clamp(22px, 1.95vw, 29px);
  letter-spacing: -0.045em;
  line-height: 1.3;
}
.context,
.action,
.symbol,
.summary,
.point span {
  display: flex;
  align-items: center;
  gap: 7px;
}
.context {
  font-size: 13px;
  font-weight: 580;
  white-space: nowrap;
}
.symbol {
  color: var(--signal);
  justify-content: center;
}
.action {
  margin-left: auto;
  background: #ffffff21;
  gap: 2px;
  border-radius: 24px;
  padding: 6px 12px;
  font-size: 12px;
}
.summary,
.tail {
  color: #d5e1f1;
  font-size: 12px;
  font-weight: 400;
}
.summary {
  gap: 4px;
  min-width: 0;
}
.summary svg {
  flex: none;
}
.tail {
  margin-left: 5px;
  font-variant-numeric: tabular-nums;
}
.tracker {
  position: relative;
  display: flex;
  justify-content: space-between;
  align-items: start;
  margin-top: 18px;
  isolation: isolate;
}
.guide {
  position: absolute;
  left: 16px;
  right: 16px;
  top: 10px;
  height: 3px;
  background: #ffffff30;
  z-index: -1;
  border-radius: 2px;
}
.guide i {
  position: absolute;
  background: var(--signal);
  height: 100%;
  width: var(--position);
  transition: width 0.5s ease;
}
.point {
  display: grid;
  justify-items: center;
  gap: 6px;
  color: #bbc6c8;
}
.point small {
  font-size: 11px;
}
.point span {
  width: 9px;
  height: 9px;
  background: #748388;
  border-radius: 50%;
  margin-block: 7px;
}
.done {
  color: var(--signal);
}
.done span {
  margin-block: 4px;
  height: 15px;
  width: 15px;
  background: #173639;
}
.current span {
  width: 23px;
  height: 23px;
  background: var(--signal);
  color: #102724;
  justify-content: center;
  margin: 0;
  animation: pulse 2.4s ease-out infinite;
}
.stale {
  margin-top: 8px;
  color: #ffc582;
}
@keyframes pulse {
  0%,
  55% {
    box-shadow: 0 0 0 0 #63ebcb59;
  }
  95%,
  100% {
    box-shadow: 0 0 0 8px #63ebcb00;
  }
}
@media (max-width: 370px) {
  .tail {
    margin: 0;
    font-size: 10px;
  }
  .context {
    gap: 4px;
    font-size: 12px;
  }
  .action {
    padding: 5px 7px;
    font-size: 11px;
  }
}
</style>
