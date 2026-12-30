<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronLeft, ChevronRight, Eye, EyeOff, Footprints, Package, Wallet } from '@lucide/vue'
import WalkMap from '../WalkMap.vue'
import { dormPoint, roadBetween, sitePoint } from '../deliveryRoute'
import { walkingRoute, walkingMinutes } from '../pickupRoute'
import { sites } from './fixtures'

const cards = [
  { id: 1, shelf: 'B04-12', code: '308 126', carrier: '顺丰速运' },
  { id: 2, shelf: 'A02-07', code: '217 098', carrier: '邮政 EMS' },
  { id: 3, shelf: 'A01-11', code: '472 605', carrier: '中通快递' },
]
const index = ref(0)
const card = computed(() => cards[index.value])
const revealed = ref(false)
const trip = ref(false)
const active = ref(-1)
const origin = '同大公寓3栋'
const start = dormPoint(origin)
const stops = cards.map((c) => ({ id: c.id, point: sitePoint(c.id) }))
const path = computed(() => walkingRoute(start, stops, trip.value, true, roadBetween))
const titles = computed(() => path.value.legs.map((leg) => (leg.id ? sites[leg.id - 1].name : origin)))
function focus(i: number) {
  active.value = i
  revealed.value = false
  const to = path.value.legs[i]?.id
  if (to) index.value = cards.findIndex((c) => c.id === to)
}
function page(step: number) {
  const next = (index.value + step + cards.length) % cards.length
  focus(path.value.legs.findIndex((leg) => leg.id === cards[next].id))
}
let sx = 0,
  sy = 0
function swipe(e: TouchEvent) {
  const dx = e.changedTouches[0].clientX - sx,
    dy = e.changedTouches[0].clientY - sy
  if (Math.abs(dx) > 38 && Math.abs(dx) > Math.abs(dy) * 1.3) page(dx < 0 ? 1 : -1)
}
function touchStart(e: TouchEvent) {
  sx = e.touches[0].clientX
  sy = e.touches[0].clientY
}
function changeTrip(loop: boolean) {
  trip.value = loop
  focus(-1)
}
</script>
<template>
  <div class="split">
    <section class="display itinerary" aria-label="取件路线">
      <WalkMap
        :rev="0"
        :start="start"
        :origin-title="origin"
        :legs="path.legs"
        :titles="titles"
        :active="active"
        @focus="focus"
      />
    </section>
    <aside class="panel glass">
      <small><Wallet :size="15" />学生端 · 示例取件码不可核销</small>
      <h1>我的快递</h1>
      <section
        class="ticket"
        :class="'tone' + index"
        @touchstart.passive="touchStart"
        @touchend.passive="swipe"
      >
        <img alt="" src="../art/student-pass.svg" />
        <b><Package :size="17" />{{ card.carrier }}</b>
        <button :aria-label="revealed ? '隐藏取件码' : '显示取件码'" @click="revealed = !revealed">
          <component :is="revealed ? EyeOff : Eye" :size="17" />
        </button>
        <span>演示取件码</span>
        <strong>{{ revealed ? card.code : '••• •••' }}</strong>
        <p>{{ sites[card.id - 1].name }} · {{ card.shelf }}</p>
      </section>
      <div class="pager">
        <button aria-label="上一件" @click="page(-1)"><ChevronLeft :size="18" /></button
        ><span aria-live="polite">{{ index + 1 }} / {{ cards.length }}</span
        ><button aria-label="下一件" @click="page(1)"><ChevronRight :size="18" /></button>
      </div>
      <div class="row">
        <b><Footprints :size="16" />合并取件</b>
        <div class="inset">
          <button :aria-pressed="!trip" @click="changeTrip(false)">单程</button>
          <button :aria-pressed="trip" @click="changeTrip(true)">往返</button>
        </div>
      </div>
      <div class="row">
        <small>{{ origin }}出发 · {{ Math.round(path.meters).toLocaleString() }} 米</small
        ><b>{{ walkingMinutes(path.meters) }} 分钟</b>
      </div>
      <div class="stops">
        <button
          v-for="(leg, i) in path.legs"
          :key="i"
          :aria-pressed="i === active"
          @click="focus(i === active ? -1 : i)"
        >
          <i>{{ i + 1 }}</i>{{ titles[i] }}<span>{{ Math.round(leg.meters) }} 米</span>
        </button>
      </div>
      <small>按演示路网估算，不用于实地导航。</small>
    </aside>
  </div>
</template>
<style scoped>
.itinerary {
  --map-top: 0;
  --map-right: 0;
  --map-bottom: 0;
  --map-left: 0;
}
.ticket {
  position: relative;
  overflow: hidden;
  border-radius: 22px;
  background:
    radial-gradient(ellipse at top right, #56d9ff, transparent 61%),
    linear-gradient(132deg, #116bfd, #063783);
  color: white;
  padding: 20px 21px;
  box-shadow: 0 8px 20px #06499e20;
  user-select: none;
  touch-action: pan-y;
}
.ticket.tone1 {
  background:
    radial-gradient(ellipse at top right, #57e4c2, transparent 61%),
    linear-gradient(132deg, #048a80, #034553);
}
.ticket.tone2 {
  background:
    radial-gradient(ellipse at top right, #9c9dff, transparent 61%),
    linear-gradient(132deg, #6854d9, #302577);
}
.ticket img {
  position: absolute;
  width: 40%;
  right: 3%;
  top: 24%;
  pointer-events: none;
}
.ticket button {
  position: absolute;
  right: 10px;
  top: 8px;
  width: 40px;
  height: 40px;
  background: #fff2;
  border-radius: 50%;
}
.ticket b,
.row b {
  display: flex;
  align-items: center;
  gap: 7px;
}
.ticket span,
.ticket p {
  display: block;
  font-size: 12px;
  opacity: 0.88;
  position: relative;
}
.ticket span {
  margin-top: 19px;
}
.ticket strong {
  font-size: 28px;
  letter-spacing: 0.04em;
  line-height: 1.55;
}
.pager {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 12px;
  margin: -10px 0;
  color: #57687d;
  font-size: 12px;
}
.pager button {
  height: 33px;
  width: 40px;
}
.stops {
  display: grid;
  gap: 4px;
}
.stops button {
  padding: 8px;
  border-radius: 12px;
  gap: 10px;
  font-size: 13px;
}
.stops button[aria-pressed='true'] {
  background: #e7f2ff;
  color: #0058c4;
}
.stops i {
  background: #0877f6;
  border-radius: 50%;
  width: 23px;
  height: 23px;
  display: grid;
  place-items: center;
  color: white;
  font-style: normal;
}
.stops span {
  margin-left: auto;
}
</style>
