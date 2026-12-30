<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChartNoAxesCombined, CloudRain, Sun, RotateCcw } from '@lucide/vue'
import { interval, routeKey, simulate, slots, type Distances } from '../dispatchLab'
import { sitePoint, roadBetween } from '../deliveryRoute'
import Campus from './Campus.vue'
import { sites } from './fixtures'

// Travel constraints are measured along the same campus roads as the student map.
const distances: Distances = new Map()
for (const a of sites)
  for (const b of sites) {
    if (a.id >= b.id) continue
    const points = roadBetween(sitePoint(a.id), sitePoint(b.id))
    if (points.length < 2) continue
    const meters = Math.ceil(
      points.reduce(
        (sum, [x, z], i) => sum + (i ? Math.hypot(x - points[i - 1][0], z - points[i - 1][1]) : 0),
        0,
      ),
    )
    distances.set(routeKey(a.id, b.id), meters)
    distances.set(routeKey(b.id, a.id), meters)
  }
const rain = ref(false)
const volume = ref(400)
const absence = ref(0)
const slot = ref(slots)
const optimized = ref(true)
const run = computed(() =>
  simulate(
    sites,
    {
      volume: volume.value,
      growth: 0,
      absence: absence.value,
      rain: rain.value,
      closed: 0,
      carrier: '申通快递',
    },
    distances,
    { maxMeters: 2400, sameArea: false, accepts: {} },
  ),
)
const before = computed(() => run.value.before[slot.value])
const after = computed(() => run.value.after[slot.value])
const frame = computed(() => (optimized.value ? after.value : before.value))
function reset() {
  rain.value = false
  volume.value = 400
  absence.value = 0
  slot.value = slots
  optimized.value = true
}
</script>
<template>
  <div class="split">
    <section class="display">
      <Campus :frame="frame" :rain="rain" />
      <div class="glass time">
        <span>{{ slot * interval }} 分钟</span>
        <input aria-label="推演进度" type="range" min="1" :max="slots" v-model.number="slot" />
        <span>到站 {{ frame.arrived }} 件</span>
      </div>
    </section>
    <aside class="panel glass">
      <small><ChartNoAxesCombined :size="16" />全校六站 · 两小时模拟</small>
      <div class="row">
        <h1>调度推演</h1>
        <button aria-label="还原推演参数" @click="reset"><RotateCcw :size="16" /></button>
      </div>
      <div class="inset">
        <button :aria-pressed="!optimized" @click="optimized = false">原站处理</button>
        <button :aria-pressed="optimized" @click="optimized = true">跨站分流</button>
      </div>
      <div class="metrics" aria-live="polite">
        <div>
          <strong>{{ frame.processed }}</strong>
          <p>已入库</p>
        </div>
        <div>
          <strong>{{ frame.pending }}</strong>
          <p>待入库</p>
        </div>
        <div>
          <strong>{{ frame.redistributed }}</strong>
          <p>分流件数</p>
        </div>
      </div>
      <div class="compare">
        <div class="row">
          <b>分流后多入库</b><strong>{{ after.processed - before.processed }} 件</strong>
        </div>
        <div v-for="(sample, i) in [before, after]" :key="i" class="bar">
          <span>{{ i ? '分流' : '原站' }}</span><i
            ><u :style="{ width: (sample.processed / sample.arrived) * 100 + '%' }"></u></i
          >{{ sample.processed }}
        </div>
        <small>额外处置费 ¥{{ frame.cost.toFixed(2) }} · 含分流运费 ¥{{ frame.freight.toFixed(2) }}</small>
      </div>
      <label
        >到件总量 <b>{{ volume }} 件</b
        ><input type="range" aria-label="到件总量" min="100" max="700" step="25" v-model.number="volume"
      /></label>
      <label
        >缺员比例 <b>{{ absence }}%</b
        ><input type="range" aria-label="缺员比例" min="0" max="75" step="25" v-model.number="absence"
      /></label>
      <div class="row">
        <b>天气</b>
        <div class="inset">
          <button :aria-pressed="!rain" @click="rain = false"><Sun :size="16" />晴天</button
          ><button :aria-pressed="rain" @click="rain = true"><CloudRain :size="16" />暴雨</button>
        </div>
      </div>
      <small>按路网距离和处理能力分配包裹。模拟结果仅在本页展示，不写入库存。</small>
    </aside>
  </div>
</template>
<style scoped>
.time {
  position: absolute;
  top: 16px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 12px 18px;
  border-radius: 40px;
  white-space: nowrap;
  font-size: 13px;
  width: min(calc(100% - 24px), 440px);
}
input {
  width: 100%;
  min-width: 0;
  accent-color: #1175f4;
  cursor: pointer;
  margin: 0;
}
.row > button {
  width: 38px;
  height: 38px;
  color: #345477;
  background: #f1f5fa;
  border-radius: 50%;
}
.compare {
  background: #eff6ff;
  border-radius: 19px;
  padding: 16px;
  display: grid;
  gap: 9px;
}
.compare strong {
  font-size: 20px;
  color: #0665d9;
}
.bar {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 12px;
  color: #53677d;
}
.bar i,
.bar u {
  display: block;
  border-radius: 8px;
  background: #d8e7fe;
  height: 7px;
}
.bar i {
  flex: 1;
}
.bar u {
  background: #8badd7;
  transition: width 0.24s;
}
.bar:last-child u {
  background: #1178ff;
}
label {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 7px;
  font-size: 13px;
}
label input {
  grid-column: 1/-1;
}
</style>
