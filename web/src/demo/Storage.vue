<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowRight, Box as ParcelIcon, Focus, RotateCcw, Route } from '@lucide/vue'
import { route } from '../route'
import type { Rack, Box } from '../station'
import type { warehouseScene } from '../warehouseScene'

// 246 parcels on 30 racks. B04-12 is the parcel followed in the guided tour.
const racks: Rack[] = Array.from({ length: 30 }, (_, position) => ({
  position,
  code: 'ABCDE'[Math.floor(position / 6)] + '0' + ((position % 6) + 1),
  used: position === 9 ? 12 : position === 0 ? 10 : 6 + (position % 5),
  capacity: 18,
  size: 'S',
  first: 0,
  turns: 0,
}))
const boxes: Box[] = racks.flatMap((r, i) =>
  Array.from({ length: r.used }, (_, j) => ({
    id: i * r.capacity + j + 1,
    shelf: r.code,
    rack: r.code,
    slot: j + 1,
    tracking: 'DEMO',
    blocked: false,
    reserved: false,
    booked: false,
    recipientId: null,
    carrier: '示例',
    receivedAt: '',
  })),
)
const host = ref<HTMLElement>()
let scene: ReturnType<typeof warehouseScene> | undefined
const failed = ref(false)
const ready = ref(false)
const selected = ref('B04')
const slot = ref(12)
const rack = computed(() => racks.find((r) => r.code === selected.value)!)
const itinerary = computed(() => route(racks, [selected.value]))
const current = computed(() => boxes.find((p) => p.rack === selected.value && p.slot === slot.value)!)
function select(code: string, id?: number) {
  const picked = boxes.find((p) => p.id === id)
  selected.value = code
  slot.value = picked?.slot ?? 1
  locate()
}
function highlight() {
  scene?.update(racks, boxes, selected.value, current.value.id, itinerary.value.points)
}
function locate() {
  highlight()
  scene?.fly(selected.value, current.value.id)
}
function fail() {
  failed.value = true
  scene?.dispose()
  scene = undefined
}
onMounted(async () => {
  try {
    const { warehouseScene } = await import('../warehouseScene')
    if (!host.value) return
    scene = warehouseScene(host.value, select, racks)
    scene.ambience('day', 'clear')
    highlight()
    ready.value = true
  } catch {
    fail()
  }
})
onBeforeUnmount(() => scene?.dispose())
watch(slot, highlight)
function chooseSlot(n: number) {
  slot.value = n
  locate()
}
</script>
<template>
  <div class="split">
    <section class="display room" aria-label="三维仓库">
      <div ref="host" class="viewer" @webglcontextlost.capture.prevent="fail"></div>
      <div v-if="failed" class="flat">
        <p>三维场景暂不可用，切换至平面货架</p>
        <div>
          <button
            v-for="r in racks.slice().sort((a, b) => b.code.charCodeAt(0) - a.code.charCodeAt(0))"
            :key="r.code"
            :aria-pressed="selected === r.code"
            @click="select(r.code)"
          >
            {{ r.code }}
          </button>
        </div>
      </div>
      <div v-else-if="!ready" class="busy">正在搭建仓库…</div>
      <template v-else>
        <button class="glass reset" @click="scene?.reset()"><RotateCcw :size="15" />恢复全景</button>
        <small class="helper">点击货架或包裹查看详情</small>
      </template>
    </section>
    <aside class="panel glass">
      <small><ParcelIcon :size="15" />东区 · 东苑驿站</small>
      <h1>三维仓库</h1>
      <div class="metrics">
        <div>
          <strong>{{ boxes.length }}</strong>件
          <p>在库包裹</p>
        </div>
        <div>
          <strong>{{ racks.length }}</strong>组
          <p>货架</p>
        </div>
        <div>
          <strong>{{ racks.length * 18 - boxes.length }}</strong>个
          <p>空余货位</p>
        </div>
      </div>
      <div class="row">
        <label for="rack-id">选择货架</label>
        <select id="rack-id" :value="selected" @change="select(($event.target as HTMLSelectElement).value)">
          <option v-for="r in racks" :key="r.code">{{ r.code }}</option>
        </select>
      </div>
      <div class="cells" role="group" aria-label="货位">
        <button
          v-for="n in rack.capacity"
          :key="n"
          :disabled="n > rack.used"
          :aria-pressed="n === slot"
          :aria-label="selected + ' 第 ' + n + ' 号位' + (n > rack.used ? '，空闲' : '')"
          @click="chooseSlot(n)"
        >
          {{ n }}
        </button>
      </div>
      <div class="row">
        <b>{{ selected }}-{{ String(slot).padStart(2, '0') }}</b>
        <small><Route :size="15" />距前台约 {{ itinerary.meters.toFixed(1) }} 米</small>
      </div>
      <button v-if="!failed" class="action wide" :disabled="!ready" @click="locate">
        <Focus :size="17" />定位包裹
      </button>
      <a href="#student" class="next">体验学生取件<ArrowRight :size="15" /></a>
    </aside>
  </div>
</template>
<style scoped>
.room {
  background: radial-gradient(ellipse at 65% 12%, #fff, #e0effe 58%, #d3e3f9);
}
.viewer,
.flat {
  position: absolute;
  inset: 0;
}
.viewer :deep(canvas) {
  display: block;
}
.reset,
.helper {
  position: absolute;
  bottom: 18px;
}
button.reset {
  right: 18px;
  padding: 10px 15px;
  font-size: 13px;
  border-radius: 32px;
}
.helper {
  left: 22px;
  bottom: 26px;
  pointer-events: none;
}
.cells,
.flat div {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 7px;
}
.cells button,
.flat button {
  background: #e3f0ff;
  min-height: 37px;
  border-radius: 10px;
  color: #0861bb;
  font-weight: 560;
}
.cells button:disabled {
  color: #607287;
  background: #e9edf5;
  opacity: 0.64;
}
.cells button[aria-pressed='true'],
.flat button[aria-pressed='true'] {
  background: #126ff5;
  color: white;
}
.flat {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 12px;
  text-align: center;
}
.flat div {
  width: min(90%, 540px);
  margin-inline: auto;
}
@media (max-width: 780px) {
  .helper {
    display: none;
  }
  button.reset {
    bottom: 12px;
    right: 12px;
  }
  .cells button {
    min-height: 33px;
  }
  .flat button {
    min-height: 28px;
  }
}
</style>
