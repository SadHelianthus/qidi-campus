<script setup lang="ts">
// This presentation never submits, impersonates a student, or reads parcels.
// Rebuild each chapter from its index so reversing and replaying are deterministic.
import { computed, onMounted, onBeforeUnmount, ref, watch } from 'vue'
import {
  ArrowLeft,
  ArrowRight,
  X,
  Play,
  Pause,
  RotateCcw,
  CheckCircle2,
  ScanLine,
  Package,
  Ticket,
  ChartNoAxesCombined,
  Monitor,
  Maximize2,
  Minimize2,
} from '@lucide/vue'
import { reducedMotion } from './theme'
import { sitePoint, dormPoint, roadBetween, activePlan } from './deliveryRoute'
import { walkingRoute, walkingMinutes } from './pickupRoute'
import { route } from './route'
import type { Box, Rack } from './station'
import WalkMap from './WalkMap.vue'
import type { warehouseScene } from './warehouseScene'
import type { createCampus } from './campusScene'
const emit = defineEmits<{ close: [] }>()
const assetBase = import.meta.env.BASE_URL
const documentFullscreen = document.fullscreenEnabled
const scene = ref<HTMLCanvasElement>(),
  room = ref<HTMLDivElement>(),
  screen = ref<HTMLDialogElement>()
const start = dormPoint('同大公寓3栋')
const path = walkingRoute(start, [{ id: 1, point: sitePoint(1) }], false, false, roadBetween)
const chapters = [
  ['全景', '一件快递的校园之旅', '从湖北工程学院出发，跟随一件包裹走过入库、通知、取件和运营分析。'],
  ['到站', '抵达东苑驿站', '镜头从春晖湖转向东区。站点接收包裹，等待工作人员核对面单。'],
  ['仓库', '找到合适的货架', '根据小件库位和剩余容量选出 B04。橙色标记指向这件包裹的货位。'],
  ['入库', '识别面单，核对入库', '示例面单匹配了陈同学。核对后，包裹进入 B04 货架的第 12 个位置。'],
  ['通知', '取件卡已送达', '学生在取件卡上看到驿站与货位。取件码只出现在自己的卡片上。'],
  [
    '步行',
    '沿着校园路网出发',
    path.blocked
      ? '当前路段不通，请调整校园路网后重试。'
      : '从同大公寓 3 栋出发，步行约 ' +
        Math.round(path.meters) +
        ' 米，预计 ' +
        walkingMinutes(path.meters) +
        ' 分钟到达东苑。',
  ],
  ['核验', '轮到你了，A016', '预约叫号后出示取件凭证。工作人员核对运单和领取人，确认交接。'],
  ['联动', '货位和库存同步更新', '这件包裹完成签收。库存回落一件，B04 货架重新释放一个小件位置。'],
  ['分析', '从一次取件到一份日报', '智能运营结合历史客流与剩余容量给出建议，调拨和排班由值班人员确认。'],
]
const index = ref(0),
  playing = ref(!reducedMotion.value),
  elapsed = ref(0),
  full = ref(false)
const current = computed(() => chapters[index.value])
const end = computed(() => index.value === chapters.length - 1)
const counts = computed(() => ({
  stock: 242 + Number(index.value >= 3) - Number(index.value >= 7),
  in: 86 + Number(index.value >= 3),
  out: 72 + Number(index.value >= 7),
}))
const history = [55, 76, 52, 89, 97, 108]
const forecast = computed(() =>
  Math.round([...history.slice(-2), counts.value.in].reduce((a, b) => a + b) / 3),
)
const qr = ref('')
const failed = ref(false)
let frame = 0,
  previous = 0
const duration = 7000
function jump(n: number, auto = false) {
  if (n < 0 || n >= chapters.length) return
  index.value = n
  elapsed.value = 0
  if (!auto) playing.value = false
  previous = performance.now()
}
function toggle() {
  if (end.value && elapsed.value >= duration) jump(0)
  playing.value = !playing.value
}
function advance(now: number) {
  if (playing.value && !document.hidden) {
    elapsed.value += Math.min(200, now - previous)
    if (elapsed.value >= duration) {
      if (end.value) {
        playing.value = false
        elapsed.value = duration
      } else jump(index.value + 1, true)
    }
  }
  previous = now
  if (playing.value) frame = requestAnimationFrame(advance)
}
watch(playing, (active) => {
  cancelAnimationFrame(frame)
  if (active) {
    previous = performance.now()
    frame = requestAnimationFrame(advance)
  }
})
function shortcut(e: KeyboardEvent) {
  if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
    e.preventDefault()
    jump(index.value + (e.key === 'ArrowLeft' ? -1 : 1))
  }
  if (e.code === 'Space' && !(e.target instanceof HTMLButtonElement)) {
    e.preventDefault()
    toggle()
  }
}
let ownsFullscreen = false
function display() {
  full.value = !!document.fullscreenElement
  if (!full.value) ownsFullscreen = false
}
async function expand() {
  if (document.fullscreenElement) await document.exitFullscreen().catch(() => {})
  else {
    try {
      await document.documentElement.requestFullscreen()
      ownsFullscreen = document.fullscreenElement === document.documentElement
      if (!screen.value && ownsFullscreen) await document.exitFullscreen()
    } catch {
      // The browser may deny fullscreen in an embedded view.
    }
  }
}
const zone = computed(() => (index.value <= 1 ? 'campus' : index.value === 2 ? 'room' : 'cards'))
let map: Awaited<ReturnType<typeof createCampus>> | undefined
let warehouse: ReturnType<typeof warehouseScene> | undefined
function paint() {
  const animate = playing.value && !reducedMotion.value
  map?.update({
    focus: index.value === 1 ? 1 : 0,
    night: false,
    phase: 'day',
    timeOfDay: 610,
    quiet: reducedMotion.value,
    animate,
    tour: animate && index.value === 0,
    moving: false,
    transfer: false,
    road: [],
  })
}
watch([playing, index, reducedMotion], paint)
const boot = ref(false)
watch(
  [zone, boot],
  async ([stage, on], _, clean) => {
    if (!on) return
    const controller = new AbortController()
    failed.value = false
    clean(() => {
      controller.abort()
      map = undefined
      warehouse?.dispose()
      warehouse = undefined
    })
    try {
      if (stage === 'campus' && scene.value) {
        const { createCampus } = await import('./campusScene')
        if (controller.signal.aborted || !scene.value) return
        const loaded = await createCampus(
          scene.value,
          controller.signal,
          () => {},
          () => {},
        )
        if (controller.signal.aborted) return
        map = loaded
        paint()
      } else if (stage === 'room' && room.value) {
        const { warehouseScene } = await import('./warehouseScene')
        if (controller.signal.aborted || !room.value) return
        const racks: Rack[] = Array.from({ length: 30 }, (_, position) => ({
          position,
          code: 'ABCDE'[Math.floor(position / 6)] + '0' + ((position % 6) + 1),
          used: position === 9 ? 12 : ((position * 7) % 13) + 3,
          capacity: 18,
          size: 'S',
          first: 0,
          turns: 0,
        }))
        const items: Box[] = racks.flatMap((r, i) =>
          Array.from({ length: r.used }, (_, n) => ({
            id: i * 18 + n + 1,
            tracking: 'DEMO',
            shelf: r.code,
            rack: r.code,
            slot: n + 1,
            blocked: false,
            reserved: false,
            booked: false,
            recipientId: null,
            carrier: '示例',
            receivedAt: new Date().toISOString(),
          })),
        )
        warehouse = warehouseScene(room.value, () => {}, racks)
        warehouse.update(racks, items, 'B04', 174, route(racks, ['B04']).points)
        warehouse.ambience('day', 'clear')
        warehouse.fly('B04', 174)
      }
    } catch {
      if (!controller.signal.aborted) failed.value = true
    }
  },
  { flush: 'post' },
)
onMounted(() => {
  screen.value?.showModal()
  boot.value = true
  previous = performance.now()
  if (playing.value) frame = requestAnimationFrame(advance)
  display()
  document.addEventListener('fullscreenchange', display)
  import('qrcode')
    .then((q) => q.toDataURL('QIDI-DEMO-ONLY-A016', { margin: 1, width: 240 }))
    .then((src) => (qr.value = src))
    .catch(() => {})
})
onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
  document.removeEventListener('fullscreenchange', display)
  if (ownsFullscreen && document.fullscreenElement === document.documentElement)
    void document.exitFullscreen().catch(() => {})
  screen.value?.close()
})
</script>
<template>
  <Teleport to="body"
    ><dialog
      ref="screen"
      class="tour-film"
      aria-label="沉浸演示"
      @cancel.prevent="emit('close')"
      @keydown="shortcut"
    >
      <div class="film">
        <header>
          <div><Package :size="23" /> 栖递 <span>校园物流</span></div>
          <small><Monitor :size="14" />独立演示 · 模拟数据</small>
          <div>
            <button v-if="documentFullscreen" aria-label="切换演示全屏" @click="expand">
              <component :is="full ? Minimize2 : Maximize2" :size="18" /></button
            ><button aria-label="退出演示" @click="emit('close')"><X :size="20" /></button>
          </div>
        </header>
        <main>
          <section :key="current[0]" class="script">
            <b>第 {{ index + 1 }} 幕　/　{{ current[0] }}</b>
            <h1>{{ current[1] }}</h1>
            <p>{{ current[2] }}</p>
            <div class="counts">
              <span
                >在库<strong>{{ counts.stock }}</strong></span
              ><span
                >今日入库<strong>{{ counts.in }}</strong></span
              ><span
                >今日取件<strong>{{ counts.out }}</strong></span
              >
            </div>
          </section>
          <section class="screen" :class="zone">
            <canvas v-if="zone === 'campus'" ref="scene" @webglcontextlost.prevent="failed = true"></canvas>
            <div v-else-if="zone === 'room'" ref="room" class="room-host"></div>
            <div
              v-if="failed"
              class="poster"
              :style="{ backgroundImage: 'url(' + assetBase + 'campus-view.webp)' }"
            >
              <b>{{ zone === 'room' ? 'B04 · 12 号位' : '湖北工程学院' }}</b>
            </div>
            <div v-if="zone === 'cards'" :key="index" class="slide">
              <div v-if="index === 3" class="label">
                <img :src="assetBase + 'sample-waybill.png'" alt="虚构教学面单" /><i></i>
                <b><ScanLine :size="20" /> 模拟识别成功　B04-12</b>
              </div>
              <div v-else-if="index === 4" class="pass">
                <b><Package :size="21" />东区 · 东苑驿站</b><small>教学取件码</small><strong>308 126</strong
                ><span>顺丰速运　　 B04-12</span><img src="./art/student-pass.svg" alt="" />
              </div>
              <WalkMap
                v-else-if="index === 5 && !path.blocked"
                :rev="activePlan.rev"
                :start="start"
                origin-title="同大公寓3栋"
                :legs="path.legs"
                :titles="['东苑驿站']"
                :active="0"
              />
              <div v-else-if="index === 6" class="ticket-demo">
                <b><Ticket :size="20" />东苑驿站</b><strong>A016</strong
                ><img v-if="qr" :src="qr" alt="演示凭证" /><small>演示码 · 无法核销真实包裹</small>
              </div>
              <div v-else-if="index === 7" class="signed">
                <CheckCircle2 :size="74" />
                <h2>已签收</h2>
                <p>B04-12　·　已释放</p>
              </div>
              <div v-else-if="index === 8" class="report">
                <b><ChartNoAxesCombined :size="19" /> 智能运营 · 演示简报</b>
                <div class="bars">
                  <i
                    v-for="(value, i) in [...history, counts.in]"
                    :key="i"
                    :style="{ height: value / 1.4 + '%' }"
                    >{{ value }}</i
                  >
                </div>
                <h2>预计明日入库 {{ forecast }} 件</h2>
                <p>
                  近三日均值预测。目前有
                  {{ 540 - counts.stock }} 个空位，预计能容纳明日到件。建议优先安排午间取件窗口。
                </p>
              </div>
              <p v-else>当前道路已关闭</p>
            </div>
          </section>
        </main>
        <footer>
          <div class="chapters">
            <button
              v-for="([label], i) in chapters"
              :key="label"
              :aria-current="i === index ? 'step' : undefined"
              :aria-label="'跳到' + label"
              @click="jump(i)"
            >
              <i
                ><u
                  :style="{ scale: (i < index ? 1 : i === index ? elapsed / duration : 0) + ' 1' }"
                ></u></i
              ><span>{{ label }}</span>
            </button>
          </div>
          <div class="controls">
            <button aria-label="重新演示" @click="jump(0, playing)"><RotateCcw :size="18" /></button>
            <button aria-label="上一幕" :disabled="index === 0" @click="jump(index - 1)">
              <ArrowLeft :size="20" />
            </button>
            <button class="play" :aria-label="playing ? '暂停演示' : '播放演示'" @click="toggle">
              <component :is="playing ? Pause : Play" fill="currentColor" :size="19" />
            </button>
            <button aria-label="下一幕" :disabled="end" @click="jump(index + 1)">
              <ArrowRight :size="20" />
            </button>
            <span>{{ index + 1 }} / {{ chapters.length }}</span>
          </div>
        </footer>
      </div>
    </dialog></Teleport
  >
</template>
<style scoped>
.tour-film {
  margin: 0;
  border: 0;
  padding: 0;
  width: 100%;
  height: 100%;
  max-width: none;
  max-height: none;
  overscroll-behavior: contain;
  overflow: auto;
  background: radial-gradient(ellipse 65% 90% at 80% 20%, #284d72, #0f213a 69%, #091424);
  color: #f6f9ff;
}
:global(html:has(dialog.tour-film[open])) {
  overflow: hidden;
}
.film {
  display: grid;
  grid-template-rows: auto 1fr auto;
  margin: auto;
  padding: max(env(safe-area-inset-top), 24px) clamp(20px, 5vw, 80px) max(env(safe-area-inset-bottom), 28px);
  min-height: 100dvh;
  max-width: 1800px;
  gap: clamp(20px, 4vh, 44px);
}
header,
header div,
header small,
header button,
.controls,
.controls button,
.counts,
.chapters,
.label b,
.slide b,
.signed,
.ticket-demo {
  display: flex;
  align-items: center;
  gap: 12px;
}
header {
  justify-content: space-between;
  font-size: 21px;
  font-weight: 660;
}
header span,
header small {
  font-size: 14px;
  font-weight: 450;
  color: #c7dcf4;
}
header button,
.controls button {
  justify-content: center;
  border-radius: 50%;
  width: 42px;
  height: 42px;
  background: #ffffff12;
  color: white;
}
header button:hover,
.controls button:hover {
  background: #ffffff36;
}
main {
  display: grid;
  align-items: center;
  grid-template-columns: minmax(0, 0.82fr) minmax(0, 1.4fr);
  gap: 5vw;
}
.script,
.slide {
  animation: enter-film 0.6s cubic-bezier(0.18, 0.8, 0.32, 1);
}
@keyframes enter-film {
  from {
    opacity: 0;
    transform: translateY(10px);
  }
}
.script b {
  color: #91c8ff;
  font-size: 15px;
  font-weight: 540;
}
h1 {
  font-size: clamp(36px, 4.6vw, 78px);
  letter-spacing: -0.045em;
  line-height: 1.15;
  text-wrap: balance;
  margin-block: 22px;
}
p {
  color: #c2d5ed;
  font-size: clamp(16px, 1.28vw, 21px);
  line-height: 1.85;
}
.counts {
  margin-top: 36px;
  gap: clamp(28px, 4vw, 76px);
  font-size: 13px;
  color: #bfccdf;
}
.counts strong {
  display: block;
  font-weight: 560;
  color: white;
  font-size: clamp(24px, 2.2vw, 38px);
  margin-top: 5px;
  font-variant-numeric: tabular-nums;
}
.screen {
  position: relative;
  height: clamp(375px, 63dvh, 760px);
  overflow: hidden;
  isolation: isolate;
  border-radius: 38px;
  background: radial-gradient(ellipse, #ffffff20, #ffffff07);
  box-shadow:
    inset 0 1px 1px #ffffff40,
    inset 0 -1px #ffffff11,
    0 40px 60px #0002;
}
.screen.campus,
.screen.room {
  background: radial-gradient(ellipse, #fff, #c7dff4);
}
.screen > canvas,
.room-host,
.slide,
.poster {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  display: grid;
  place-items: center;
}
.poster {
  background-position: center;
  background-size: cover;
}
.poster b {
  background: #0a1729c9;
  padding: 14px 24px;
  border-radius: 30px;
}
.slide {
  --map-top: 10%;
  --map-right: 10%;
  --map-bottom: 10%;
  --map-left: 10%;
  --glass: var(--paper);
  --shadow: 0 5px 20px #0001;
  --blur: blur(18px);
  --rim: #ffffff26;
}
.pass,
.report,
.ticket-demo,
.label {
  border-radius: 28px;
  width: min(82%, 470px);
  padding: clamp(21px, 3vw, 48px);
  background: #f7fbff;
  color: #1b2845;
  box-shadow: 0 26px 74px #06193157;
}
.pass {
  background:
    radial-gradient(ellipse at 102% 0%, #76eaff, transparent 70%), linear-gradient(120deg, #266bef, #113081);
  color: white;
  position: relative;
  isolation: isolate;
  overflow: hidden;
}
.pass img {
  position: absolute;
  width: 45%;
  right: -4%;
  bottom: 8%;
  z-index: -1;
}
.pass strong,
.ticket-demo strong {
  font-size: clamp(32px, 4vw, 60px);
  letter-spacing: -0.04em;
  display: block;
  margin-bottom: 16px;
}
.pass small {
  display: block;
  margin-top: 40px;
}
.ticket-demo {
  flex-direction: column;
  max-width: 300px;
}
.ticket-demo strong {
  margin: 0;
}
.ticket-demo img {
  width: min(160px, 30vh);
}
.signed {
  flex-direction: column;
  text-align: center;
  gap: 17px;
}
.signed svg {
  color: #71e8c3;
}
.signed h2 {
  font-size: 44px;
}
.label {
  position: relative;
  padding: 15px;
}
.label img {
  width: 100%;
  border-radius: 16px;
}
.label b {
  justify-content: center;
  padding: 18px 0;
  color: #025f61;
}
.label i {
  position: absolute;
  inset: 20% 7% auto;
  height: 2px;
  box-shadow: 0 0 12px #008cff;
  background: #078aff;
}
:global(html[data-motion='full'] .tour-film .label i) {
  animation: scan-film 2s ease-in-out infinite alternate;
}
@keyframes scan-film {
  to {
    top: 71%;
  }
}
.bars {
  display: flex;
  gap: 5%;
  align-items: end;
  height: clamp(110px, 16vh, 186px);
  margin: 12px 0 24px;
}
.bars i {
  background: #d4e5ff;
  flex: 1;
  border-radius: 6px;
  text-align: center;
  font-style: normal;
  font-size: 12px;
  padding-top: 5px;
}
.bars i:last-child {
  color: white;
  background: #1576ef;
}
.report p {
  font-size: 15px;
  line-height: 1.6;
  color: #4e6176;
  margin-top: 8px;
}
.chapters {
  gap: 6px;
}
.chapters button {
  flex: 1;
  min-width: 0;
  color: #abc1d6;
  font-size: 13px;
  line-height: 2.2;
}
.chapters button[aria-current],
.chapters button:hover {
  color: white;
}
.chapters i,
.chapters u {
  display: block;
  height: 4px;
  border-radius: 10px;
  background: #ffffff30;
}
.chapters u {
  transform-origin: 0 0;
  background: #79bcff;
}
.controls {
  justify-content: center;
  margin-top: 10px;
  font-variant-numeric: tabular-nums;
  font-size: 14px;
}
.controls span {
  width: 42px;
  text-align: center;
  color: #d1e3fa;
}
.controls .play {
  width: 54px;
  height: 54px;
  background: white;
  color: #102649;
}
@media (max-width: 790px) {
  .film {
    gap: 16px;
    padding: max(15px, env(safe-area-inset-top)) 16px max(16px, env(safe-area-inset-bottom));
  }
  header span,
  .counts,
  .chapters span {
    display: none;
  }
  header {
    font-size: 17px;
  }
  header div,
  header small {
    gap: 5px;
  }
  header small {
    font-size: 11px;
  }
  main {
    grid-template-columns: 1fr;
    grid-template-rows: auto 1fr;
    gap: 16px;
  }
  .screen {
    border-radius: 25px;
    height: 100%;
    min-height: 330px;
  }
  .script b {
    font-size: 12px;
  }
  h1 {
    font-size: 27px;
    margin-block: 8px;
  }
  p {
    font-size: 14px;
    line-height: 1.6;
  }
  .chapters button {
    padding: 9px 0;
  }
  .chapters {
    gap: 4px;
  }
  .report,
  .ticket-demo {
    width: 90%;
    padding: 18px;
  }
  .controls {
    margin-top: 5px;
  }
}
</style>
