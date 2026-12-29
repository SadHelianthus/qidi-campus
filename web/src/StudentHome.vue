<script setup lang="ts">
import { computed, ref, watch, nextTick } from 'vue'
import {
  CalendarClock,
  ChevronRight,
  ChevronLeft,
  Eye,
  EyeOff,
  Megaphone,
  Package,
  PackageCheck,
  PackagePlus,
  QrCode,
  ScanLine,
  Navigation,
  Waypoints,
  WalletCards,
  ArrowUpRight,
} from '@lucide/vue'
import Carrier from './Carrier.vue'
import { masked } from './studentActivity'
import GroupPass from './GroupPass.vue'
import StudentLife from './StudentLife.vue'
import StudentProgress from './StudentProgress.vue'
import { state, go, dateTime, type Parcel } from './store'
import { showParcel, parcelStatus } from './parcels'
import { reducedMotion } from './theme'

const topics = { general: Megaphone, schedule: CalendarClock, service: Package }
const stored = computed(() =>
  state.parcels.filter((p) => p.recipientId === state.user.id && p.status === 'stored'),
)
const recent = computed(() => state.parcels.filter((p) => p.recipientId === state.user.id).slice(0, 4))
const active = ref<number>()
const bundle = ref(false)
const companions = computed(() =>
  stored.value.filter((p) => p.siteId === current.value?.siteId && canPick(p)),
)
const position = computed(() =>
  Math.max(
    0,
    stored.value.findIndex((p) => p.id === active.value),
  ),
)
const current = computed(() => stored.value[position.value])
const gestures = ref<HTMLElement>()
const dx = ref(0),
  dy = ref(0),
  dragging = ref(false)
let drag: { id: number; parcel: number; x: number; y: number; index: number; axis?: 'x' | 'y' } | undefined
let suppressClick = false
const trackStyle = computed(() => ({
  transform: 'translate3d(calc(' + -position.value * 100 + '% + ' + dx.value + 'px),' + dy.value + 'px,0)',
}))
const canPick = (p: Parcel) => !p.blocked && !p.service && !!p.pickupCode
function select(index: number) {
  const item = stored.value[Math.max(0, Math.min(stored.value.length - 1, index))]
  if (!item || active.value === item.id) return
  const hadFocus = gestures.value?.contains(document.activeElement)
  active.value = item.id
  if (hadFocus)
    void nextTick(() =>
      gestures.value?.querySelector<HTMLElement>('.ticket[tabindex="0"]')?.focus({ preventScroll: true }),
    )
}
function reset() {
  drag = undefined
  dx.value = dy.value = 0
  dragging.value = false
}
// Use parcel IDs instead of list positions so that an inbound message cannot
// change which code the user is about to present.
watch(
  () => stored.value.map((p) => p.id),
  (ids) => {
    if (!ids.includes(active.value ?? -1)) active.value = ids[0]
    if (drag && ids[drag.index] !== drag.parcel) {
      suppressClick = true
      reset()
    }
  },
  { immediate: true },
)
function begin(e: PointerEvent, p: Parcel) {
  if (!e.isPrimary || e.button !== 0) return
  suppressClick = false
  drag = { id: e.pointerId, parcel: p.id, x: e.clientX, y: e.clientY, index: position.value }
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function move(e: PointerEvent) {
  if (!drag || drag.id !== e.pointerId) return
  const x = e.clientX - drag.x,
    y = e.clientY - drag.y
  if (!drag.axis && Math.hypot(x, y) < 7) return
  drag.axis ||= Math.abs(x) > Math.abs(y) ? 'x' : 'y'
  dragging.value = suppressClick = true
  if (reducedMotion.value) return
  if (drag.axis === 'x') {
    const edge = (x > 0 && !drag.index) || (x < 0 && drag.index === stored.value.length - 1)
    dx.value = x * (edge ? 0.17 : 1)
  } else dy.value = Math.max(-38, Math.min(8, y * 0.42))
}
function finish(e: PointerEvent) {
  if (!drag || drag.id !== e.pointerId) return
  const { x, y, index, axis, parcel } = drag
  const distance = e.clientX - x
  const up = e.clientY - y < -36 && axis === 'y'
  reset()
  if (current.value?.id !== parcel) return
  if (axis === 'x' && Math.abs(distance) > Math.min(55, (gestures.value?.clientWidth || 400) * 0.14))
    select(index + (distance < 0 ? 1 : -1))
  if (up) showParcel('detail', current.value)
}
function open(e: MouseEvent, p: Parcel) {
  if (e.detail && suppressClick) {
    suppressClick = false
    return
  }
  if (p.id === current.value?.id) showParcel('detail', p)
}
</script>
<template>
  <div class="student-home">
    <header class="intro">
      <div>
        <small>湖北工程学院</small>
        <h1>我的快递</h1>
      </div>
      <button class="all" @click="go('parcels')">全部包裹<ChevronRight :size="15" /></button>
    </header>
    <div class="today">
      <section class="wallet" aria-label="取件卡包">
        <div class="heading">
          <h2>
            <WalletCards :size="19" />取件卡 <span>{{ stored.length }}</span>
          </h2>
          <button v-if="companions.length >= 2" class="group-btn" @click="bundle = true">
            <QrCode :size="14" />合并取件
          </button>
          <button
            v-if="stored.some(canPick)"
            :aria-label="masked ? '显示取件码' : '隐藏取件码'"
            @click="masked = !masked"
          >
            <component :is="masked ? EyeOff : Eye" :size="18" />
          </button>
        </div>
        <div
          v-if="current"
          class="tickets"
          role="group"
          aria-roledescription="轮播"
          aria-label="左右切换包裹，上滑查看详情"
          ref="gestures"
          @keydown.left.prevent="select(position - 1)"
          @keydown.right.prevent="select(position + 1)"
        >
          <div class="rail" :class="{ dragging }" :style="trackStyle">
            <div v-for="(p, i) in stored" :key="p.id" class="slide" :inert="i !== position">
              <button
                class="ticket"
                :tabindex="i === position ? 0 : -1"
                :class="{ blocked: !canPick(p) }"
                :data-palette="i % 4"
                @pointerdown="begin($event, p)"
                @pointermove="move"
                @pointerup="finish"
                @pointercancel="reset"
                @lostpointercapture="reset"
                @click="open($event, p)"
              >
                <span class="texture" aria-hidden="true"></span>
                <img alt="" draggable="false" src="./art/student-pass.svg" />
                <span class="bill-head"
                  ><Carrier :name="p.carrier" /><span class="truncate">{{ p.site }}</span></span
                >
                <span class="code">
                  <small>{{ canPick(p) ? '取件码' : p.service ? '站点服务' : '包裹状态' }}</small>
                  <strong v-if="canPick(p)">{{ masked ? '••••••' : p.pickupCode }}</strong>
                  <strong v-else class="service">{{
                    p.service === 'delivery'
                      ? '宿舍配送'
                      : p.service === 'locker'
                        ? '快递柜取件'
                        : p.service === 'transfer'
                          ? '跨站调拨'
                          : p.blocked
                            ? '异常处理中'
                            : '暂不可取件'
                  }}</strong>
                  <span v-if="canPick(p) && p.shelf" class="shelf">货架 {{ p.shelf }}</span>
                </span>
                <span class="foot"
                  ><span class="truncate">{{ p.tracking }}</span
                  ><span class="display"
                    ><component :is="canPick(p) ? QrCode : ScanLine" :size="16" />{{
                      canPick(p) ? '出示取件码' : '查看详情'
                    }}</span
                  ></span
                >
              </button>
            </div>
          </div>
        </div>
        <div v-else class="empty-pass">
          <PackageCheck :size="38" stroke-width="1.6" /><b>目前没有待取包裹</b>
          <button @click="go('parcels')">查看包裹记录<ChevronRight :size="14" /></button>
        </div>
        <div v-if="current" class="switcher" :class="{ solo: stored.length === 1 }">
          <button
            v-if="stored.length > 1"
            aria-label="上一个包裹"
            :disabled="position === 0"
            @click="select(position - 1)"
          >
            <ChevronLeft :size="18" />
          </button>
          <div class="pager" aria-live="polite">
            <span v-if="stored.length > 1 && stored.length <= 7" class="dots" aria-hidden="true">
              <i v-for="(_, i) in stored" :key="i" :class="{ selected: i === position }" />
            </span>
            <small v-if="stored.length > 1">{{ position + 1 }} / {{ stored.length }}</small>
            <small class="swipe">上滑查看详情</small>
          </div>
          <button
            v-if="stored.length > 1"
            aria-label="下一个包裹"
            :disabled="position === stored.length - 1"
            @click="select(position + 1)"
          >
            <ChevronRight :size="18" />
          </button>
        </div>
      </section>
      <div class="services">
        <StudentProgress :current="current" />
        <section class="quick">
          <button @click="go('queue', current && canPick(current) ? 'site:' + current.siteId : 0)">
            <i><CalendarClock /></i>预约取件
          </button>
          <button @click="go('walk')">
            <i><Navigation /></i>取件导航
          </button>
          <button @click="go('orders', 'new')">
            <i><PackagePlus /></i>我要寄件
          </button>
          <button @click="go('network')">
            <i><Waypoints /></i>站点服务
          </button>
        </section>
      </div>
    </div>
    <GroupPass v-if="bundle" :items="companions" @close="bundle = false" />
    <StudentLife :current="current" />
    <div class="lists">
      <section class="record-list">
        <div class="heading">
          <h2>最近入库</h2>
          <button @click="go('parcels')">查看全部<ChevronRight :size="14" /></button>
        </div>
        <button v-for="p in recent" :key="p.id" class="row" @click="showParcel('detail', p)">
          <Carrier :name="p.carrier" />
          <span class="truncate"
            >{{ p.tracking }}<small>{{ dateTime(p.receivedAt) }}</small></span
          >
          <span class="status" :class="{ available: canPick(p) }">{{
            p.service ? '服务中' : p.blocked ? '异常处理中' : parcelStatus[p.status].label
          }}</span>
          <ChevronRight :size="15" />
        </button>
        <p v-if="!recent.length">暂无入库记录</p>
      </section>
      <section class="record-list">
        <div class="heading">
          <h2>驿站公告</h2>
          <button @click="go('notices')">查看全部<ChevronRight :size="14" /></button>
        </div>
        <button
          class="row"
          v-for="item in state.notices.slice(0, 4)"
          :key="item.id"
          @click="go('notices', item.id)"
        >
          <i><component :is="topics[item.category]" :size="18" /></i>
          <span class="truncate"
            >{{ item.title }}<small>{{ dateTime(item.createdAt) }}</small></span
          >
          <ArrowUpRight :size="15" />
        </button>
        <p v-if="!state.notices.length">暂无公告</p>
      </section>
    </div>
  </div>
</template>
<style scoped>
.student-home {
  --gap: clamp(15px, 1.65vw, 24px);
  --pad: clamp(18px, 2.3vw, 29px);
  --surface: light-dark(#ffffffeb, #1b1c20f5);
  container: student/inline-size;
  width: min(1100px, calc(100% - 2 * var(--gutter)));
  margin: 0 auto;
  padding-top: clamp(4px, 1.55vw, 18px);
  isolation: isolate;
}
.intro,
.heading,
.all,
.heading h2,
.heading button,
.empty-pass button,
.switcher,
.pager,
.dots,
.bill-head,
.foot,
.display,
.row,
.row i {
  display: flex;
  align-items: center;
  gap: 8px;
}
.intro,
.heading,
.bill-head,
.foot {
  justify-content: space-between;
}
.intro {
  margin-bottom: clamp(18px, 2vw, 28px);
}
.intro small {
  font-size: 12px;
  letter-spacing: 0.12em;
  color: var(--accent);
  font-weight: 580;
}
h1 {
  font-size: clamp(32px, 4.1cqw, 48px);
  letter-spacing: -0.055em;
  line-height: 1.18;
  margin-top: 5px;
}
.all {
  align-self: end;
  background: var(--surface);
  padding: 10px 15px 10px 18px;
  border-radius: 99px;
  gap: 3px;
  font-size: 13px;
  font-weight: 550;
  box-shadow: 0 2px 6px #17253706;
}
.all:hover,
.heading button:hover {
  color: var(--accent);
}
.today,
.lists {
  display: grid;
  grid-template-columns: 1.19fr 1fr;
  gap: var(--gap);
}
.lists {
  margin-top: var(--gap);
  align-items: start;
}
.today > *,
.lists > * {
  min-width: 0;
}
.wallet,
.quick,
.record-list {
  background: var(--surface);
  border-radius: 29px;
  box-shadow:
    0 5px 22px -12px #040e2e13,
    0 0 0 1px #6d7f9808;
}
.wallet {
  padding: 0 var(--pad);
  display: flex;
  flex-direction: column;
  container-type: inline-size;
}
.heading {
  min-height: 67px;
}
.heading h2 {
  font-size: 19px;
  letter-spacing: -0.03em;
}
.heading h2 span {
  border-radius: 17px;
  background: var(--tint);
  padding: 1px 8px;
  color: var(--muted);
  font-size: 13px;
}
.heading button {
  color: var(--accent);
  font-size: 13px;
  gap: 1px;
  height: 42px;
}
.wallet .heading button {
  width: 42px;
  justify-content: center;
  color: var(--muted);
}
.wallet .heading .group-btn {
  width: auto;
  margin-left: auto;
  gap: 4px;
  color: var(--accent);
  font-size: 13px;
  padding: 7px 9px;
  border-radius: 18px;
  background: color-mix(in srgb, var(--accent) 9%, transparent);
}
@container (max-width:254px) {
  .wallet .heading .group-btn {
    font-size: 12px;
    padding: 6px;
  }
  .wallet .heading .group-btn svg {
    display: none;
  }
  .wallet .heading button {
    width: 32px;
  }
}
.tickets {
  position: relative;
  margin-inline: calc(-1 * var(--pad));
  overflow: clip;
  padding-block: 1px 17px;
  flex: 1;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  user-select: none;
}
.tickets::before,
.tickets::after {
  position: absolute;
  content: '';
  inset: 30% calc(var(--pad) + 12px) 10px;
  border-radius: 21px;
  background: light-dark(#b4cff4, #33537c);
  box-shadow: 0 8px 16px -13px #193b7db0;
}
.tickets::after {
  inset: 36% calc(var(--pad) + 24px) 4px;
  background: light-dark(#dbe4f5, #293449);
}
.rail {
  position: relative;
  display: flex;
  min-width: 0;
  z-index: 1;
  transition: transform 0.46s cubic-bezier(0.2, 0.84, 0.24, 1);
}
.tickets::before {
  z-index: 1;
}
.rail.dragging {
  transition: none;
}
.slide {
  flex: 0 0 100%;
  min-width: 0;
  padding-inline: var(--pad);
  display: grid;
  grid-template-columns: minmax(0, 1fr);
}
.ticket {
  --base: #0649bf;
  --dark: #062771;
  --flare: #53c1ed;
  position: relative;
  isolation: isolate;
  overflow: hidden;
  border-radius: 23px;
  background:
    radial-gradient(ellipse 72% 144% at 91% 14%, var(--flare), transparent 80%),
    linear-gradient(143deg, var(--base) 12%, var(--dark));
  color: white;
  display: flex;
  align-items: stretch;
  justify-content: space-between;
  flex-direction: column;
  gap: 17px;
  padding: clamp(19px, 5.7cqw, 32px);
  text-align: left;
  touch-action: pinch-zoom;
  -webkit-touch-callout: none;
  box-shadow:
    inset 0 0 0 1px #ffffff40,
    0 9px 18px -10px #0c367d80;
}
.ticket[data-palette='1'] {
  --base: #5b3abe;
  --dark: #311672;
  --flare: #ec90ea;
}
.ticket[data-palette='2'] {
  --base: #04776a;
  --dark: #013e51;
  --flare: #63e9c6;
}
.ticket[data-palette='3'] {
  --base: #34536d;
  --dark: #112036;
  --flare: #bdd6ed;
}
.ticket.blocked {
  --base: #48566a;
  --dark: #1d2938;
  --flare: #9faabb;
}
.texture {
  position: absolute;
  inset: 0;
  overflow: hidden;
  z-index: -2;
  pointer-events: none;
}
.texture:before,
.texture:after {
  content: '';
  position: absolute;
  z-index: -1;
  right: -41%;
  top: 1%;
  width: 118%;
  aspect-ratio: 1;
  border: 1px solid #ffffff23;
  transform: rotate(-44deg) scaleX(0.62);
  border-radius: 50%;
  box-shadow:
    0 0 0 19px #ffffff0c,
    0 0 0 38px #ffffff0d,
    0 0 0 57px #ffffff0a,
    0 0 0 76px #ffffff08;
}
.texture:after {
  right: -32%;
  top: -81%;
  transform: rotate(33deg) scaleX(0.61);
  opacity: 0.55;
}
.ticket img {
  position: absolute;
  z-index: -1;
  pointer-events: none;
  width: min(49%, 260px);
  right: 0;
  top: 49%;
  transform: translateY(-50%);
  opacity: 0.92;
  transition: transform 0.4s cubic-bezier(0.15, 0.8, 0.2, 1);
}
.ticket[data-palette='1'] img {
  filter: hue-rotate(38deg);
}
.ticket[data-palette='2'] img {
  filter: hue-rotate(-53deg);
}
.bill-head {
  white-space: nowrap;
  font-size: 13px;
  font-weight: 550;
  line-height: 1.3;
}
.bill-head .truncate {
  font-size: 12px;
  font-weight: 480;
  text-shadow: 0 1px 4px #002567a6;
}
.bill-head :deep(.carrier-name i) {
  background: #ffffffed !important;
  color: var(--dark) !important;
  border-radius: 8px;
  min-width: 28px;
  height: 28px;
}
.code {
  display: grid;
  justify-items: start;
  margin-block: clamp(4px, 2cqw, 15px);
  gap: 3px;
}
.code small,
.shelf {
  color: #eef6ff;
  font-size: 13px;
}
.code strong {
  font-size: clamp(28px, 11.8cqw, 60px);
  letter-spacing: 0.025em;
  line-height: 1.17;
  font-weight: 620;
}
.code .service {
  font-size: clamp(20px, 7.5cqw, 34px);
  letter-spacing: -0.04em;
}
.shelf {
  font-weight: 510;
}
.foot {
  font-size: 13px;
  letter-spacing: 0.01em;
  gap: 6px;
}
.display {
  flex: none;
  gap: 6px;
  font-size: 12px;
  letter-spacing: 0;
  border-radius: 23px;
  padding: 8px 12px;
  background: #ffffff24;
  box-shadow: inset 0 0 0 1px #ffffff36;
}
.switcher.solo {
  min-height: 6px;
}
.switcher {
  gap: 11px;
  justify-content: center;
  margin-block: 0 7px;
  min-height: 40px;
}
.switcher button {
  width: 39px;
  height: 39px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  color: var(--subtle);
}
.pager {
  justify-content: center;
  color: var(--muted);
}
.dots {
  gap: 5px;
}
.dots i {
  height: 6px;
  width: 6px;
  background: var(--stroke);
  border-radius: 20px;
  transition: width 0.27s;
}
.dots i.selected {
  width: 17px;
  background: var(--brand);
}
.pager small {
  font-size: 12px;
  white-space: nowrap;
}
.swipe {
  display: none;
}
.empty-pass {
  margin-bottom: var(--pad);
  min-height: 220px;
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 12px;
  align-items: center;
  justify-content: center;
  border-radius: 24px;
  color: var(--accent);
  background: var(--soft);
}
.empty-pass b {
  font-size: 17px;
  color: var(--ink);
}
.services {
  display: grid;
  grid-template-rows: minmax(min-content, 1fr) auto;
  gap: var(--gap);
}
.quick {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  padding: clamp(18px, 2vw, 26px) 10px;
}
.quick button {
  display: flex;
  align-items: center;
  flex-direction: column;
  gap: 9px;
  font-size: 13px;
  font-weight: 520;
  white-space: nowrap;
}
.quick i,
.row i {
  display: grid;
  place-items: center;
  width: 51px;
  height: 51px;
  border-radius: 16px;
  color: white;
  box-shadow:
    inset 0 1px 2px #ffffff5c,
    0 4px 10px -6px #19254b55;
  background: linear-gradient(155deg, #64b8ff, #0876ea);
}
.quick button:nth-child(2) i {
  background: linear-gradient(150deg, #50d7bc, #049c80);
}
.quick button:nth-child(3) i {
  background: linear-gradient(150deg, #ffbc62, #f57321);
}
.quick button:nth-child(4) i {
  background: linear-gradient(150deg, #aa99ff, #6752ec);
}
.quick i {
  transition: transform 0.22s var(--ease-out);
}
.record-list {
  padding: 0 var(--pad) 12px;
  align-self: stretch;
}
.row,
.record-list p {
  width: 100%;
  min-height: 62px;
  text-align: left;
  font-size: 13px;
}
.record-list p {
  color: var(--muted);
}
.row {
  gap: 13px;
}
.row + .row {
  border-top: 1px solid var(--line);
}
.row .carrier-name {
  min-width: 115px;
}
.row > .truncate {
  flex: 1;
  min-width: 0;
  font-weight: 510;
}
.row small {
  display: block;
  font-size: 11px;
  color: var(--muted);
  font-weight: 410;
  margin-top: 3px;
}
.row svg {
  color: var(--muted);
  flex: none;
}
.row i {
  color: var(--accent);
  background: var(--soft);
  width: 34px;
  height: 34px;
  border-radius: 12px;
  box-shadow: none;
  flex: none;
}
.row i svg {
  color: inherit;
}
.status {
  font-size: 12px;
  color: var(--muted);
  white-space: nowrap;
}
.status.available {
  color: var(--accent);
}
@media (hover: hover) {
  .ticket:hover img {
    transform: translateY(-52%) rotate(-4deg);
  }
  .quick button:hover i {
    transform: translateY(-3px);
  }
  .row:hover,
  .switcher button:enabled:hover,
  .quick button:hover {
    color: var(--accent);
  }
}
@media (pointer: coarse) {
  .swipe {
    display: inline;
  }
  .dots {
    display: none;
  }
}
@container student (max-width:780px) {
  .today,
  .lists {
    grid-template-columns: minmax(0, 1fr);
  }
  .services {
    grid-template-rows: auto;
  }
  .activity:not(.active) + .quick {
    grid-row: 1;
  }
  .quick button {
    font-size: 12px;
    gap: 6px;
  }
  .quick i {
    width: 44px;
    height: 44px;
    border-radius: 14px;
  }
  .quick i svg {
    width: 22px;
  }
  .wallet,
  .quick,
  .record-list {
    border-radius: 23px;
  }
  .intro h1 {
    font-size: 31px;
  }
  .heading {
    min-height: 53px;
  }
  .heading h2 {
    font-size: 17px;
  }
  .all {
    padding: 8px 11px 8px 14px;
  }
  .swipe {
    display: block;
  }
  .dots {
    display: none;
  }
}
@container (max-width:430px) {
  .ticket {
    padding: 18px;
    gap: 12px;
  }
  .code small,
  .shelf,
  .bill-head .truncate,
  .foot {
    font-size: 11px;
  }
  .display {
    font-size: 11px;
    padding: 7px 10px;
  }
  .bill-head {
    font-size: 12px;
  }
  .row {
    gap: 8px;
    font-size: 12px;
  }
  .row .carrier-name {
    min-width: 85px;
  }
  .row .status {
    font-size: 11px;
  }
  .switcher {
    margin-bottom: 2px;
  }
  .switcher button {
    width: 36px;
    height: 36px;
  }
  .quick {
    padding-inline: 6px;
  }
}
@container (max-width:315px) {
  .ticket {
    padding: 15px;
    border-radius: 19px;
  }
  .display {
    padding: 6px 8px;
    gap: 4px;
  }
  .bill-head :deep(.carrier-name i) {
    min-width: 24px;
    height: 24px;
  }
  .row {
    gap: 6px;
  }
  .row > .lucide {
    display: none;
  }
  .quick button {
    font-size: 11px;
  }
}
</style>
