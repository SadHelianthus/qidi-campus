<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Job } from './network'
import { stage } from './network'
const props = defineProps<{ jobs: Job[]; site: number; opened?: number }>()
const emit = defineEmits<{ select: [job: Job] }>()
const active = computed(() =>
  props.jobs.filter((j) => j.kind === 'locker' && j.site === props.site && !j.finished),
)
const door = (n: number) => active.value.find((j) => j.door === n)
const released = (n: number) => props.opened === n || door(n)?.stage === 'opened'
const face = ref(false)
function select(n: number) {
  const job = door(n)
  if (job?.token) emit('select', job)
}
</script>
<template>
  <div class="cabinet">
    <div class="header">
      <b>智能柜</b><span>{{ opened ? opened + ' 号柜已打开' : '已使用 ' + active.length + ' / 12' }}</span>
      <button :aria-pressed="face" @click="face = !face">{{ face ? '立体视角' : '正面视角' }}</button>
    </div>
    <div class="scene" :class="{ face }">
      <div class="doors">
        <div class="brand"><strong>Q I D I</strong><i></i></div>
        <button
          v-for="n in 12"
          :key="n"
          :disabled="!door(n)?.token"
          :aria-label="n + ' 号柜 ' + (released(n) ? '已开门' : door(n) ? '已锁柜' : '空闲')"
          :class="{ used: !!door(n) || released(n), released: released(n) }"
          @click="select(n)"
        >
          <i v-if="door(n) || released(n)" class="parcel"></i>
          <span
            ><b>{{ String(n).padStart(2, '0') }}</b
            ><small>{{ released(n) ? '已开门' : door(n) ? stage[door(n)!.stage] : '空闲' }}</small></span
          >
        </button>
      </div>
    </div>
    <p v-if="opened">请取出包裹，关门后确认签收。</p>
    <p v-else>选择蓝色柜门查看模拟柜门码</p>
  </div>
</template>
<style scoped>
.cabinet {
  padding: 16px 20px 13px;
  border-radius: 24px;
  background: radial-gradient(ellipse at 55% 33%, light-dark(#fff, #475774), light-dark(#e1eaf6, #172434));
  overflow: hidden;
  margin-bottom: 16px;
  container-type: inline-size;
}
.header {
  display: flex;
  align-items: center;
  gap: 9px;
  font-size: 12px;
  color: var(--subtle);
  flex-wrap: wrap;
}
.header > b {
  font-size: 16px;
  color: var(--ink);
}
.header button {
  margin-left: auto;
  color: var(--accent);
  border-radius: 22px;
  padding: 6px 11px;
  background: var(--paper);
}
.scene {
  perspective: 1050px;
  padding: 31px 0 28px;
  display: flex;
  justify-content: center;
}
.doors {
  position: relative;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  width: min(84%, 424px);
  isolation: auto;
  transform-style: preserve-3d;
  transform: rotateX(-7deg) rotateY(-17deg);
  transition: transform 0.7s var(--ease-out);
  background: linear-gradient(158deg, #e6edf6, #a4b3c7);
  border: 1px solid #fff;
  border-radius: 7px;
  gap: 4px;
  padding: 7px 8px 12px;
  box-shadow:
    0 26px 25px -16px #18294480,
    inset 0 -5px 1px #526782;
}
.face .doors {
  transform: rotateX(0) rotateY(0);
}
.doors:before,
.doors:after {
  content: '';
  position: absolute;
  inset: 0 auto 0 100%;
  width: min(12cqw, 65px);
  background: linear-gradient(90deg, #8294ab, #c3cede);
  transform-origin: left;
  transform: rotateY(90deg);
  border-radius: 0 4px 8px 0;
  box-shadow: inset 0 -5px #4f5e72;
}
.doors:after {
  inset: auto 0 100%;
  width: 100%;
  height: min(12cqw, 65px);
  transform-origin: bottom;
  transform: rotateX(90deg);
  background: #f5f9ff;
  box-shadow: none;
}
.brand {
  grid-column: 1/-1;
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 11px;
  font-weight: 700;
  color: #374965;
  padding: 1px 7px 5px;
  letter-spacing: 0.08em;
}
.brand i {
  display: block;
  width: 26%;
  height: 4px;
  border-radius: 5px;
  background: #d5ffff;
  box-shadow: 0 0 7px 2px #8df3ff;
}
.doors button {
  position: relative;
  height: clamp(50px, 13cqw, 68px);
  transform-style: preserve-3d;
  opacity: 1;
  border-radius: 4px;
  background: #1e2a3b;
  box-shadow: 0 1px 0 #607086;
  cursor: default;
}
.doors button span {
  position: absolute;
  inset: 0;
  display: grid;
  place-content: center;
  gap: 1px;
  transform-origin: left center;
  transform: translateZ(1px);
  transition: transform 0.8s var(--ease-out);
  color: #4b5f74;
  background: linear-gradient(145deg, #fff, #d6e2ef);
  border-radius: 4px;
  box-shadow:
    inset 1px 1px #fff8,
    inset -1px -2px #3a638c29;
}
.doors button span:after {
  content: '';
  position: absolute;
  height: 28%;
  top: 36%;
  right: 8%;
  width: 3px;
  border-radius: 8px;
  background: #91a4be;
}
.doors button.used span {
  background: linear-gradient(150deg, #459bff, #0955cc);
  color: white;
}
.doors .used:enabled {
  cursor: pointer;
}
.doors .used:enabled:hover span {
  filter: brightness(1.12);
}
.doors button.used span:after {
  background: #abfcff;
  box-shadow: 0 0 5px #a9faff;
}
.doors button.released span {
  transform: rotateY(-104deg);
  animation: unlock 0.85s var(--ease-out);
}
.doors b {
  font-size: clamp(14px, 4cqw, 20px);
  font-weight: 600;
  line-height: 1.2;
}
.doors small {
  font-size: 10px;
}
.parcel {
  position: absolute;
  inset: 27% 12% 5%;
  border-radius: 2px;
  background: linear-gradient(90deg, #c8925a 40%, #ebc388 40% 60%, #c8925a 60%);
  box-shadow:
    inset 0 6px #ecc99c,
    inset 6px 0 #5c3f2a25;
}
.parcel:after {
  content: '';
  position: absolute;
  right: 10%;
  top: 34%;
  width: 27%;
  height: 34%;
  background: white;
}
.cabinet p {
  text-align: center;
  color: var(--subtle);
  font-size: 12px;
}
@keyframes unlock {
  from {
    transform: rotateY(0);
  }
  to {
    transform: rotateY(-104deg);
  }
}
@container (max-width:400px) {
  .doors {
    width: 94%;
  }
  .scene {
    padding-block: 23px;
  }
  .doors button span:after {
    width: 2px;
    right: 5%;
  }
}
</style>
