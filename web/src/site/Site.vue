<script setup lang="ts">
import { ref } from 'vue'
import {
  ArrowUpRight,
  ArrowRight,
  Play,
  Download,
  ChevronRight,
  X,
  Menu,
  ScanLine,
  Wallet,
  Footprints,
  BadgeCheck,
  Monitor,
  Globe,
  Maximize2,
  ZoomIn,
  ZoomOut,
} from '@lucide/vue'
import home from '../../../docs/home.png'
import warehouse from '../../../docs/warehouse.webp'
import wallet from '../../../docs/student.png'
import walk from '../../../docs/multi.png'
import filmPoster from '../../../docs/qidi-poster.webp'
import CampusRoute from './CampusRoute.vue'
import DispatchExample from './DispatchExample.vue'

const repo = 'https://github.com/SadHelianthus/qidi-campus'
const guide = repo + '/blob/main/docs/'
const navigation = [
  ['top', '项目概览'],
  ['flow', '取件流程'],
  ['explore', '角色与功能'],
  ['campus', '数字校园'],
  ['inside', '技术文档'],
]
const steps = [
  {
    icon: ScanLine,
    title: '站员登记入库',
    detail: '陈同学的包裹到了东苑驿站。站员核对面单，将它放到 B04 货架的第 12 号位。',
  },
  {
    icon: Wallet,
    title: '学生收到取件卡',
    detail: '陈同学打开「我的快递」，在取件卡上看到东苑驿站、货位 B04-12 和取件码。',
  },
  {
    icon: Footprints,
    title: '规划取件路线',
    detail: '从同大公寓出发，先看步行要多久。如果还有别的包裹，可以把几站串成一趟。',
  },
  {
    icon: BadgeCheck,
    title: '到站核验签收',
    detail: '陈同学出示取件凭证。站员核对后交件，库存随即减一，原货位重新可用。',
  },
]
const manuals = [
  ['系统架构', 'ARCHITECTURE'],
  ['接口与权限', 'API'],
  ['数据库设计', 'DATABASE'],
  ['校园建模', 'CAMPUS'],
  ['路线与调度算法', 'ALGORITHMS'],
  ['部署指南', 'DEPLOYMENT'],
]
const screen = { src: home, title: '管理端 · 驿站工作台' }
const phone = { src: wallet, title: '学生端 · 我的快递' }
const features = [
  {
    id: 'warehouse',
    role: '驿站工作人员',
    title: '包裹上架后，怎么快速找到？',
    detail: '入库时按包裹大小和货架余量选位置。取件时按单号查货位，在三维仓库里直接定位到那一格。',
    action: '在仓库定位 B04-12',
    image: { src: warehouse, title: '管理端 · 三维货架与空闲货位' },
  },
  {
    id: 'student',
    role: '学生',
    title: '几个站的包裹，怎么一趟取完？',
    detail: '切换取件卡，查看每件包裹在哪个站。选择单程或往返，系统会按校园路网排好顺序，算出路程和用时。',
    action: '试试合并取件',
    image: { src: walk, title: '学生端 · 多站取件路线' },
  },
]
const expanded = ref(false)
const menuButton = ref<HTMLButtonElement>()
const viewer = ref<HTMLDialogElement>()
const preview = ref<typeof screen>()
const zoomed = ref(false)
const video = ref<HTMLVideoElement>()
function showImage(image: typeof screen) {
  zoomed.value = false
  preview.value = image
  viewer.value?.showModal()
}
function showFilm() {
  preview.value = undefined
  viewer.value?.showModal()
  void video.value?.play().catch(() => {})
}
function leaveHeader(event: FocusEvent) {
  if (
    event.relatedTarget instanceof Node &&
    !(event.currentTarget as HTMLElement).contains(event.relatedTarget)
  )
    expanded.value = false
}
function closeMenu() {
  if (!expanded.value) return
  expanded.value = false
  menuButton.value?.focus()
}
</script>
<template>
  <header @keydown.esc="closeMenu" @focusout="leaveHeader">
    <nav class="wrap" aria-label="网站导航">
      <a href="#top" class="brand" @click="expanded = false"><img :src="'./mark.svg'" alt="" />栖递 Qidi</a>
      <button
        ref="menuButton"
        class="menu"
        aria-controls="navigation"
        :aria-expanded="expanded"
        :aria-label="expanded ? '收起导航' : '展开导航'"
        @click="expanded = !expanded"
      >
        <component :is="expanded ? X : Menu" :size="21" />
      </button>
      <div id="navigation" class="links" :class="{ expanded }" @click="expanded = false">
        <a v-for="[id, name] in navigation" :key="id" :href="'#' + id">{{ name }}</a>
      </div>
      <a :href="repo" class="source">GitHub <ArrowUpRight :size="15" /></a>
      <a href="#download" class="button small" @click="expanded = false"
        >下载栖递 <Download :size="15"
      /></a>
    </nav>
  </header>
  <main @click="expanded = false">
    <section id="top" class="hero">
      <div class="wrap">
        <h1><span>栖递</span>校园快递管理系统</h1>
        <p class="lead">
          <span>站员登记入库、核验取件，</span><span>学生查码、规划取件路线，</span
          ><span>站长在高峰期安排跨站分流。</span>
        </p>
        <div class="actions">
          <a href="./demo.html#tour" class="button">在线体验 <ArrowRight :size="18" /></a>
          <button class="watch" aria-label="观看短片" @click="showFilm">
            <Play :size="14" fill="currentColor" />观看短片 <span>0:52</span>
          </button>
        </div>
        <div class="devices">
          <button class="desktop" :aria-label="'放大' + screen.title" @click="showImage(screen)">
            <img
              :src="home"
              alt="栖递工作台显示今日入库、取件和待取数量"
              width="1440"
              height="900"
              fetchpriority="high"
            />
          </button>
          <button class="phone" :aria-label="'放大' + phone.title" @click="showImage(phone)">
            <img
              :src="wallet"
              alt="学生手机上的取件卡、预约和取件导航"
              width="390"
              height="844"
              fetchpriority="high"
            />
          </button>
        </div>
        <p class="caption">本机版实机截图 <span>·</span> 点击查看大图</p>
      </div>
    </section>
    <section class="wrap chapter" id="flow">
      <div class="heading">
        <div>
          <p class="eyebrow">取件流程</p>
          <h2>从包裹入库到学生签收</h2>
        </div>
        <a class="more" href="./demo.html#tour"><Play :size="15" fill="currentColor" />九幕互动演示</a>
      </div>
      <ol class="steps">
        <li v-for="step in steps" :key="step.title">
          <i><component :is="step.icon" :size="23" /></i>
          <h3>{{ step.title }}</h3>
          <p>{{ step.detail }}</p>
        </li>
      </ol>
    </section>
    <section id="explore" class="tint">
      <div class="wrap chapter">
        <p class="eyebrow">角色与功能</p>
        <h2>选一个角色，亲手试一试。</h2>
        <p class="sub">
          在线演示使用模拟数据，无需登录。想自己登记包裹、核验取件，可以下载<a href="#download"
            >完整本机版</a
          >。
        </p>
        <div class="roles">
          <article v-for="feature in features" :key="feature.id" :class="feature.id">
            <div class="copy">
              <p class="eyebrow">{{ feature.role }}</p>
              <h3>{{ feature.title }}</h3>
              <p>{{ feature.detail }}</p>
              <a :href="'./demo.html#' + feature.id" class="more"
                >{{ feature.action }}<ChevronRight :size="17"
              /></a>
            </div>
            <button
              class="media"
              :aria-label="'放大' + feature.image.title"
              @click="showImage(feature.image)"
            >
              <img :src="feature.image.src" :alt="feature.image.title" loading="lazy" />
              <i><Maximize2 :size="16" /></i>
            </button>
          </article>
          <article class="dispatch">
            <div class="copy">
              <p class="eyebrow">站长</p>
              <h3>一个站忙不过来，其他站能帮多少？</h3>
              <p>
                调节两小时内的到件量，比较六个驿站各自处理和跨站分流能入库多少件。推演只用于比较方案，不会改动库存。
              </p>
              <a class="more" href="./demo.html#dispatch">模拟暴雨和人手不足<ChevronRight :size="17" /></a>
            </div>
            <DispatchExample />
          </article>
        </div>
      </div>
    </section>
    <section id="campus" class="wrap chapter">
      <div class="heading">
        <div>
          <p class="eyebrow">数字校园</p>
          <h2>从宿舍到驿站，走哪条路？</h2>
        </div>
        <a class="more" href="./demo.html#campus">探索校园 <ArrowRight :size="17" /></a>
      </div>
      <p class="sub">
        这座三维校园以湖北工程学院为原型。切换驿站，看看学生端如何沿校园道路规划路线、估算步行时间。
      </p>
      <CampusRoute />
    </section>
    <div class="tint">
      <section id="download" class="wrap chapter">
        <p class="eyebrow">开始使用</p>
        <h2>在线试用，或在本机运行完整系统。</h2>
        <div class="editions">
          <article>
            <Globe />
            <h3>在线演示</h3>
            <p>
              打开浏览器即可漫游校园、定位货位、规划取件和模拟调度。使用预设样例，无需账号，不会写入业务数据库。
            </p>
            <a class="button" href="./demo.html#tour">开始在线演示 <ArrowRight :size="17" /></a>
          </article>
          <article>
            <Monitor />
            <h3>完整本机版</h3>
            <p>
              在 macOS、Windows 或 Linux
              上运行，数据保存在本机。切换管理端和学生端，体验入库、预约叫号、核验签收、宿舍配送和寄件。
            </p>
            <div class="actions">
              <a :href="repo + '/releases/latest'" class="button">下载最新版 <Download :size="17" /></a>
              <a class="more" :href="guide + 'DEPLOYMENT.md'">安装说明 <ArrowUpRight :size="16" /></a>
            </div>
          </article>
        </div>
      </section>
      <section id="inside" class="wrap">
        <h2>技术文档</h2>
        <p>
          后端使用 Rust、Axum 和 SQLite。前端使用 Vue、TypeScript 与
          Three.js，在线演示和本机版共用校园模型及路线算法。
        </p>
        <div class="manuals">
          <a v-for="[title, file] in manuals" :key="file" :href="guide + file + '.md'"
            >{{ title }} <ArrowUpRight :size="16"
          /></a>
        </div>
      </section>
    </div>
  </main>
  <footer>
    <div class="wrap">
      <div>
        <b>栖递 Qidi</b><a :href="repo + '/blob/main/LICENSE'">仅限非商业使用</a>
        <a :href="repo + '/blob/main/NOTICE.md'">素材与来源</a>
        <a :href="repo + '/discussions'">交流</a><a :href="repo + '/issues/new/choose'">反馈</a>
      </div>
      <p>
        独立毕业设计，与学校及快递企业无官方隶属关系。站点、路网和业务数据仅供教学演示，请勿用于实地导航或真实寄递。
      </p>
    </div>
  </footer>
  <dialog
    ref="viewer"
    :class="{ photo: preview }"
    :aria-label="preview?.title ?? '栖递项目短片'"
    @close="video?.pause()"
    @click.self="viewer?.close()"
  >
    <button aria-label="关闭预览" autofocus @click="viewer?.close()"><X :size="20" /></button>
    <template v-if="preview">
      <button class="zoom" :aria-label="zoomed ? '适应屏幕' : '查看细节'" @click="zoomed = !zoomed">
        <component :is="zoomed ? ZoomOut : ZoomIn" :size="20" />
      </button>
      <div class="image-view" :class="{ zoomed }" @click.self="viewer?.close()">
        <img
          :src="preview.src"
          :alt="preview.title"
          :class="{ portrait: preview.src === wallet || preview.src === walk }"
        />
      </div>
      <p>{{ preview.title }}</p>
    </template>
    <video
      v-show="!preview"
      ref="video"
      controls
      playsinline
      preload="none"
      :poster="filmPoster"
      :src="'./qidi-tour.mp4'"
    ></video>
  </dialog>
</template>
