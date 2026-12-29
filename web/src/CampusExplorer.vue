<script setup lang="ts">
import { ref, computed, onBeforeUnmount, nextTick } from 'vue'
import {
  X,
  Search,
  MoveUpRight,
  Footprints,
  Orbit,
  Plane,
  Landmark,
  Store,
  Building2,
  MapPin,
  LocateFixed,
  Activity,
} from '@lucide/vue'
import { landmarks, destinations, nearby, sitePoint } from './deliveryRoute'
import type { CampusSite } from './campusPins'
import {
  calibrateKey,
  savedAnchors,
  geoFit,
  dormitories,
  type SceneStats,
  type ViewKind,
  type SearchResult,
  type Target,
  type Calibration,
} from './campusExplore'
const props = defineProps<{
  sites: CampusSite[]
  revision: number
  target: Target
  stats: () => SceneStats | undefined
}>()
const emit = defineEmits<{
  select: [row: SearchResult]
  travel: [mode: ViewKind]
  calibrated: [anchors: Calibration]
}>()
const tabs = { find: '搜索', explore: '漫游', calibrate: '校准', performance: '性能' }
const tab = ref<keyof typeof tabs>('find')
const icons = { 校外: MapPin, 地标: Landmark, 宿舍: Building2, 驿站: Store }
const journeys = [
  { key: 'walk', title: '步行漫游', sub: '从附近道路出发 · 第一人称', icon: Footprints },
  { key: 'fly', title: '自由飞行', sub: '调整高度，穿行于建筑之间', icon: Plane },
  { key: 'orbit', title: '建筑环绕', sub: '以当前地标为中心，可调整距离', icon: Orbit },
] as const
const dialog = ref<HTMLDialogElement>()
const input = ref<HTMLInputElement>()
const query = ref('')
const readings = ref<SceneStats>()
const choices = computed<SearchResult[]>(() => {
  void props.revision
  const sites = props.sites.map((s) => ({
    name: s.name,
    point: sitePoint(s.anchor || s.id),
    height: 5,
    id: s.id,
    group: '驿站' as const,
    area: s.campus,
  }))
  const places = destinations.map((s, i) => ({
    ...s,
    id: -i - 1,
    group:
      i >= landmarks.length && i < landmarks.length + nearby.length ? ('校外' as const) : ('地标' as const),
  }))
  const dorms = dormitories.map((s, i) => ({ ...s, id: i, group: '宿舍' as const }))
  return [...sites, ...places, ...dorms]
})
const normalize = (s: string) =>
  s
    .normalize('NFKC')
    .replace(/\s|号|幢|栋|学生|公寓|宿舍/g, '')
    .toLowerCase()
const filtered = computed(() => {
  const q = normalize(query.value)
  return choices.value.filter((x) => {
    const address = x.group === '驿站' ? props.sites.find((s) => s.id === x.id)?.campus || '' : ''
    if (!q) return query.value.trim() ? (x.name + x.group).includes(query.value.trim()) : true
    return (
      normalize(address + x.name + x.group).includes(q) ||
      (['教学楼', '教学', '学院'].includes(q) && /学院|楼/.test(x.name))
    )
  })
})
const anchors = ref<{ id: number; lng: number | string; lat: number | string }[]>([])
const message = ref('')
const controls = computed(() =>
  anchors.value.map(({ id, lng, lat }) => ({
    id,
    lng: lng === '' ? NaN : Number(lng),
    lat: lat === '' ? NaN : Number(lat),
  })),
)
const fit = computed(() => geoFit(controls.value))
let timer = 0
function open(t: keyof typeof tabs) {
  tab.value = t
  query.value = ''
  message.value = ''
  const value = savedAnchors()
  anchors.value = value.length
    ? value
    : [
        { id: 0, lng: '', lat: '' },
        { id: 4, lng: '', lat: '' },
      ]
  dialog.value?.showModal()
  if (t === 'find') nextTick(() => input.value?.focus())
  readings.value = props.stats()
  clearInterval(timer)
  timer = window.setInterval(() => {
    if (tab.value === 'performance') readings.value = props.stats()
  }, 750)
}
function change(t: keyof typeof tabs) {
  tab.value = t
  if (t === 'find') nextTick(() => input.value?.focus())
}
function close() {
  clearInterval(timer)
  dialog.value?.close()
}
function save(erase = false) {
  if (!erase && !fit.value) return
  try {
    if (erase) localStorage.removeItem(calibrateKey)
    else localStorage.setItem(calibrateKey, JSON.stringify(controls.value))
    emit('calibrated', erase ? [] : controls.value)
    close()
  } catch {
    message.value = '浏览器禁止本地存储，未更改校准。'
  }
}
function choose(row?: SearchResult) {
  if (!row) return
  close()
  emit('select', row)
}
function start(mode: ViewKind) {
  close()
  emit('travel', mode)
}
defineExpose({ open })
onBeforeUnmount(close)
</script>
<template>
  <dialog ref="dialog" aria-label="探索校园" @cancel.prevent="close" @click.self="close">
    <div class="inner">
      <header>
        <h2>探索校园</h2>
        <button aria-label="关闭探索" @click="close"><X :size="17" /></button>
      </header>
      <nav>
        <button v-for="(label, key) in tabs" :key="key" :aria-pressed="tab === key" @click="change(key)">
          {{ label }}
        </button>
      </nav>
      <template v-if="tab === 'find'">
        <form @submit.prevent="choose(filtered[0])">
          <Search :size="18" /><input
            type="search"
            ref="input"
            v-model="query"
            placeholder="搜索宿舍、教学楼和驿站"
            aria-label="搜索宿舍、教学楼和驿站"
          />
        </form>
        <section class="results">
          <button v-for="item in filtered" :key="item.group + item.id" @click="choose(item)">
            <i><component :is="icons[item.group]" :size="17" /></i>
            <b>{{ item.name }}</b><small>{{ item.group }}</small
            ><MoveUpRight :size="15" />
          </button>
          <p v-if="!filtered.length">没有找到匹配的地点。可试试「同大3」「图书馆」或「菜鸟」。</p>
        </section>
      </template>
      <template v-else-if="tab === 'explore'">
        <p class="point"><LocateFixed :size="15" />起点 · {{ target.name }}</p>
        <section class="results">
          <button
            v-for="choice in journeys"
            :key="choice.key"
            :aria-label="choice.title"
            @click="start(choice.key)"
          >
            <i><component :is="choice.icon" :size="19" /></i>
            <b
              >{{ choice.title }}<small>{{ choice.sub }}</small></b
            ><MoveUpRight :size="17" />
          </button>
        </section>
        <p>在搜索中选好地点，再点地图右下方的漫游按钮。场景为模型示意。</p>
      </template>
      <template v-else-if="tab === 'calibrate'">
        <p>
          选择两个相距较远的地标，输入同一坐标系下的地标中心经纬度。拟合结果保存在本机浏览器，仅用于位置对照。
        </p>
        <fieldset v-for="(anchor, i) in anchors" :key="i">
          <legend>控制点 {{ i + 1 }}</legend>
          <select :aria-label="'地标 ' + (i + 1)" v-model="anchor.id">
            <option v-for="(l, k) in landmarks" :key="k" :value="k">{{ l.name }}</option>
          </select>
          <input
            v-model="anchor.lng"
            type="number"
            step="any"
            :aria-label="'经度 ' + (i + 1)"
            placeholder="经度"
          />
          <input
            v-model="anchor.lat"
            type="number"
            step="any"
            :aria-label="'纬度 ' + (i + 1)"
            placeholder="纬度"
          />
        </fieldset>
        <p role="status">
          {{
            message ||
            (fit
              ? '每模型米约对应 ' + fit.scale.toFixed(3) + ' 米，校准后可在搜索结果的详情中查看估算坐标。'
              : '请检查坐标与间距。地标至少相距 50 米。')
          }}
        </p>
        <div class="actions">
          <button @click="save(true)">清除校准</button
          ><button class="primary" :disabled="!fit" @click="save()">保存校准</button>
        </div>
      </template>
      <template v-else-if="readings">
        <p class="point"><Activity :size="16" />实时渲染 · {{ readings.lite ? '轻量' : '精细' }}模型</p>
        <div class="stats">
          <div
            v-for="(v, label) in {
              连续渲染: readings.fps ? readings.fps + ' FPS' : '按需绘制',
              分辨率: Math.round(readings.scale * 100) + '%',
              三角面: readings.triangles.toLocaleString(),
              绘制批次: readings.calls,
              几何体: readings.geometries,
              纹理: readings.textures,
              基础网格: (readings.meshBytes / 1048576).toFixed(1) + ' MB',
              '页面 JS 堆': readings.heap ? (readings.heap / 1048576).toFixed(1) + ' MB' : '浏览器未提供',
            }"
            :key="label"
          >
            <small>{{ label }}</small
            ><strong>{{ v }}</strong>
          </div>
        </div>
        <p>
          连续运镜时按帧率调整分辨率，静止时降低刷新频率。页面不可见时暂停渲染。基础网格统计原始数据和顶点、颜色、法线缓冲区。JS
          堆为浏览器估算。
        </p>
      </template>
    </div>
  </dialog>
</template>
<style scoped>
dialog {
  padding: 0;
  margin: auto;
  width: min(456px, calc(100vw - 28px));
  border: 1px solid var(--rim);
  background: light-dark(#fffffff0, #192333f2);
  color: var(--ink);
  backdrop-filter: blur(36px) saturate(135%);
  box-shadow: 0 24px 96px #071b3a33;
  border-radius: 28px;
  max-height: calc(100dvh - 36px);
  overscroll-behavior: contain;
}
dialog::backdrop {
  background: #0a1b3640;
  backdrop-filter: blur(5px);
}
.inner {
  padding: 20px;
  display: grid;
  gap: 15px;
  grid-template-columns: minmax(0, 1fr);
}
header,
nav,
form,
.results button,
.point,
.actions {
  display: flex;
  align-items: center;
  gap: 9px;
}
header,
.actions {
  justify-content: space-between;
}
header h2 {
  font-size: 22px;
  letter-spacing: -0.8px;
}
header button,
i {
  display: grid;
  place-items: center;
  flex: none;
  border-radius: 50%;
  width: 31px;
  height: 31px;
  background: color-mix(in srgb, var(--muted) 13%, transparent);
}
nav,
.stats > div,
form {
  background: color-mix(in srgb, var(--muted) 10%, transparent);
  border-radius: 16px;
}
nav {
  padding: 4px;
  gap: 3px;
}
nav button {
  font-size: 13px;
  flex: 1;
  padding: 8px 0;
  border-radius: 13px;
}
nav button[aria-pressed='true'] {
  background: var(--paper);
  box-shadow: 0 1px 4px #0817311a;
  font-weight: 600;
}
form {
  padding: 0 14px;
}
input,
select {
  min-width: 0;
  width: 100%;
  font-size: 14px;
  padding-inline: 8px;
}
form input {
  padding: 0;
  box-shadow: none;
  border: none;
  background: none;
  height: 43px;
  font-size: 16px;
}
form:focus-within {
  outline: 2px solid var(--accent);
}
.results {
  overflow-y: auto;
  max-height: min(384px, 45dvh);
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
.results button {
  padding: 12px 8px;
  width: 100%;
  text-align: left;
  border-radius: 17px;
}
.results button:hover,
.results button:focus-visible {
  background: color-mix(in srgb, var(--accent) 10%, transparent);
}
.results b {
  flex: 1;
  font-size: 14px;
  font-weight: 560;
  overflow-wrap: anywhere;
}
.results small,
.results button > svg,
p,
small {
  color: var(--muted);
  font-size: 12px;
  line-height: 1.6;
  font-weight: 430;
}
.results b small {
  display: block;
  margin-top: 3px;
}
i,
.point {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent);
}
.point {
  padding: 9px 12px;
  border-radius: 13px;
  font-size: 13px;
  font-weight: 540;
}
fieldset {
  min-width: 0;
  padding: 0;
  border: 0;
  display: grid;
  grid-template-columns: 1.1fr 1fr 1fr;
  gap: 6px;
}
legend {
  font-size: 12px;
  margin-bottom: 6px;
  color: var(--muted);
}
.actions button {
  font-size: 14px;
  padding: 10px 13px;
  border-radius: 24px;
}
.actions .primary {
  background: var(--accent);
  color: #fff;
}
.stats {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}
.stats > div {
  padding: 15px;
  display: grid;
  gap: 4px;
}
.stats strong {
  font-size: 19px;
}
@media (max-width: 380px) {
  .inner {
    padding: 14px;
  }
  fieldset {
    grid-template-columns: 1fr 1fr;
  }
  select {
    grid-column: span 2;
  }
}
</style>
