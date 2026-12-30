<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import {
  ArrowUpRight,
  ArrowRight,
  ArrowDown,
  Sun,
  Sunset,
  MoonStar,
  Play,
  MapPin,
  Download,
  Code2,
  ChevronRight,
  X,
  Box,
  Layers,
  Database,
  Rotate3D,
} from '@lucide/vue'
import type { createCampus } from '../campusScene'
import home from '../../../docs/home.png'
import warehouse from '../../../docs/warehouse.webp'
import wallet from '../../../docs/student.png'
import walk from '../../../docs/multi.png'
import report from '../../../docs/peak.png'
import filmPoster from '../../../docs/qidi-poster.webp'
const repo = 'https://github.com/SadHelianthus/qidi-campus'
const guide = repo + '/blob/main/docs/'
const times = [
  { id: 'day', name: '白昼', time: 630, icon: Sun },
  { id: 'dusk', name: '黄昏', time: 1050, icon: Sunset },
  { id: 'night', name: '夜晚', time: 1210, icon: MoonStar },
] as const
const sections = [
  {
    id: 'campus',
    name: '数字校园',
    title: '沿着春晖湖，找到取件的路。',
    desc: '六个示例驿站散落在湖畔、教学楼和宿舍之间。转动视角，在地图上认一认图书馆和运动场。',
    img: home,
    action: '漫游校园',
  },
  {
    id: 'warehouse',
    name: '智能仓库',
    title: '每一件快递，都有自己的位置。',
    desc: '从一排排货架走近一个货位。切换三维视角，看看不同大小的包裹如何摆放，哪里还有空位。',
    img: warehouse,
    action: '查看货架',
  },
  {
    id: 'student',
    name: '学生端',
    title: '顺路去取件。',
    desc: '从取件卡出发，看看手里的包裹分布在哪些站点。把几趟取件合为一条路线，估算课间够不够用。',
    img: wallet,
    action: '试用取件卡',
  },
  {
    id: 'dispatch',
    name: '调度实验室',
    title: '高峰来了，六站如何分担？',
    desc: '给六个站点同一批到件，比较原站处理与跨站分流。调整参数，观察入库数、积压和调拨成本如何变化。',
    img: report,
    action: '模拟一次分流',
  },
]
const stack = [
  {
    icon: Box,
    title: 'Rust 与 Axum',
    body: '包裹入库、取件核验与权限校验都由本地服务处理。',
    doc: 'API.md',
  },
  {
    icon: Database,
    title: 'SQLite',
    body: '一个本地数据库就能跑通六个站点的教学演示。',
    doc: 'DATABASE.md',
  },
  {
    icon: Rotate3D,
    title: 'Three.js',
    body: '三维建筑、校园路网与步行路线共用一套坐标。',
    doc: 'CAMPUS.md',
  },
  {
    icon: Layers,
    title: 'Vue 与 TypeScript',
    body: '工作台、学生取件卡和调度推演在浏览器里交互。',
    doc: 'ALGORITHMS.md',
  },
]
const hour = ref(matchMedia('(prefers-color-scheme: dark)').matches ? 2 : 0)
const time = computed(() => times[hour.value])
const active = ref(0)
const current = computed(() => sections[active.value])
const canvas = ref<HTMLCanvasElement>()
const sceneReady = ref(false)
const hasGL = ref(true)
const film = ref<HTMLDialogElement>()
const video = ref<HTMLVideoElement>()
const abort = new AbortController()
const motion = matchMedia('(prefers-reduced-motion: reduce)')
let scene: Awaited<ReturnType<typeof createCampus>> | undefined
const landmark = { point: [478, -192] as [number, number], name: '春晖湖', height: 4 }
function refresh() {
  const night = time.value.id === 'night'
  scene?.update({
    viewTarget: landmark,
    focus: 0,
    phase: time.value.id,
    timeOfDay: time.value.time,
    night,
    quiet: motion.matches,
    animate: !motion.matches,
    moving: false,
    transfer: false,
    road: [],
  })
}
watch(hour, refresh)
let frame = 0,
  ratio = 1
function scroll() {
  if (frame || !scene || motion.matches) return
  frame = requestAnimationFrame(() => {
    frame = 0
    const y = Math.min(1, Math.max(0, scrollY / innerHeight))
    const zoom = 1 + y * 0.23
    if (ratio !== zoom) scene?.zoom(zoom / ratio)
    ratio = zoom
  })
}
onMounted(async () => {
  const { signal } = abort
  try {
    const { createCampus } = await import('../campusScene')
    scene = await createCampus(
      canvas.value!,
      signal,
      () => {
        sceneReady.value = true
      },
      () => {},
    )
    refresh()
    scene.zoom(window.innerWidth < 680 ? 0.89 : 1.09)
    addEventListener('scroll', scroll, { passive: true, signal })
    motion.addEventListener('change', refresh, { signal })
    canvas.value!.addEventListener(
      'webglcontextlost',
      () => {
        sceneReady.value = false
        hasGL.value = false
        abort.abort()
      },
      { signal },
    )
  } catch {
    hasGL.value = false
  }
})
onBeforeUnmount(() => {
  abort.abort()
  cancelAnimationFrame(frame)
})
function showFilm() {
  film.value?.showModal()
  void video.value?.play().catch(() => {})
}
</script>
<template>
  <div class="page" :data-time="time.id">
    <header>
      <nav class="wrap" aria-label="网站导航">
        <a href="#top" class="brand"><img :src="'./mark.svg'" alt="" />栖递 <span>Qidi</span></a>
        <div class="links">
          <a href="#explore">产品体验</a><a href="#inside">技术架构</a><a href="#download">下载</a>
        </div>
        <a :href="repo" class="source">GitHub <ArrowUpRight :size="15" /></a>
        <a href="./demo.html#campus" class="button small">在线体验</a>
      </nav>
    </header>
    <main>
      <section id="top" class="hero">
        <div class="landscape" aria-hidden="true">
          <div class="poster" :class="{ hidden: sceneReady }"></div>
          <canvas ref="canvas" :class="{ shown: sceneReady }"></canvas>
        </div>
        <div class="wrap intro">
          <p class="kicker">
            <MapPin :size="16" :stroke-width="2.4" />湖北工程学院<span></span>校园快递管理系统
          </p>
          <h1>一件快递的<br /><em>校园之旅。</em></h1>
          <p class="lead">从驿站货架到学生手中。<br />走进栖递，看看六个驿站如何协作。</p>
          <div class="actions">
            <a href="./demo.html#campus" class="button">探索校园 <ArrowRight :size="18" /></a>
            <button class="watch" @click="showFilm">
              <i><Play :size="13" fill="currentColor" /></i>观看短片
            </button>
          </div>
        </div>
        <div class="hero-foot wrap">
          <a href="#explore" class="scroll"><ArrowDown :size="16" />向下探索</a>
          <div v-if="hasGL" class="weather" role="group" aria-label="校园光照">
            <button v-for="(t, i) in times" :key="t.id" :aria-pressed="hour === i" @click="hour = i">
              <component :is="t.icon" :size="16" />{{ t.name }}
            </button>
          </div>
        </div>
      </section>
      <section id="explore" class="wrap chapter">
        <p class="eyebrow">产品体验</p>
        <div class="section-title">
          <h2>换个视角，跟着包裹走。</h2>
          <a class="more" href="./demo.html#tour"><Play :size="15" fill="currentColor" /> 63 秒沉浸演示</a>
        </div>
        <div class="tabs" role="group" aria-label="演示场景">
          <button
            v-for="(panel, i) in sections"
            :key="panel.id"
            :aria-pressed="active === i"
            @click="active = i"
          >
            {{ panel.name }}
          </button>
        </div>
        <div class="spot" :class="current.id" aria-live="polite">
          <div class="copy" :key="current.name">
            <h3>{{ current.title }}</h3>
            <p>{{ current.desc }}</p>
            <a :href="'./demo.html#' + current.id" class="more"
              >{{ current.action }} <ChevronRight :size="17"
            /></a>
          </div>
          <div class="media" :key="current.id">
            <img v-if="current.id === 'student'" :src="walk" alt="学生合并取件路线" />
            <img :src="current.img" :alt="current.name + '演示界面'" loading="lazy" />
          </div>
        </div>
      </section>
      <section id="inside" class="inside">
        <div class="wrap">
          <p class="eyebrow">技术架构</p>
          <div class="section-title">
            <h2>一台电脑，跑起一座校园。</h2>
            <a class="more" :href="guide + 'ARCHITECTURE.md'">阅读架构文档 <ArrowUpRight :size="17" /></a>
          </div>
          <div class="tech">
            <a v-for="item in stack" :href="guide + item.doc" :key="item.title">
              <component :is="item.icon" :size="31" :stroke-width="1.7" />
              <h3>{{ item.title }}</h3>
              <p>{{ item.body }}</p>
            </a>
          </div>
        </div>
      </section>
      <section class="wrap ending" id="download">
        <img :src="'./mark.svg'" alt="" />
        <h2>把栖递带回本地。</h2>
        <p>在本机体验完整的管理员工作台与学生端，用虚构数据自由尝试。</p>
        <div class="actions">
          <a :href="repo + '/releases/latest'" class="button"><Download :size="18" />下载最新版</a>
          <a class="more" :href="guide + 'DEPLOYMENT.md'"><Code2 :size="17" />部署指南</a>
        </div>
      </section>
    </main>
    <footer>
      <div class="wrap">
        <div>
          <b>栖递 Qidi</b><a :href="repo + '/blob/main/LICENSE'">仅限非商业使用</a
          ><a :href="repo + '/blob/main/NOTICE.md'">素材与来源</a><a :href="repo + '/discussions'">交流</a
          ><a :href="repo + '/issues/new/choose'">反馈</a>
        </div>
        <p>
          独立毕业设计，与学校及快递企业无官方隶属关系。模型以湖北工程学院为原型，站点、道路和数据仅作教学演示，请勿用于实地导航或真实寄递。
        </p>
      </div>
    </footer>
    <dialog ref="film" aria-label="栖递项目短片" @close="video?.pause()" @click.self="film?.close()">
      <button aria-label="关闭短片" autofocus @click="film?.close()"><X :size="20" /></button>
      <video
        ref="video"
        controls
        playsinline
        preload="none"
        :poster="filmPoster"
        :src="'./qidi-tour.mp4'"
      ></video>
    </dialog>
  </div>
</template>
