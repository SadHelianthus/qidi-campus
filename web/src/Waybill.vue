<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick } from 'vue'
import {
  Camera,
  Upload,
  ScanText,
  ShieldCheck,
  CheckCircle2,
  RotateCcw,
  PackagePlus,
  ArrowUpRight,
  FileScan,
} from '@lucide/vue'
import { api, state, carriers, notify, refresh, go, type Parcel } from './store'
import { infer, sizes, type Warehouse } from './station'
type Line = { text: string; confidence: number; box: number[]; barcode: boolean }
const file = ref<HTMLInputElement>(),
  preview = ref(''),
  video = ref<HTMLVideoElement>(),
  shoot = ref(false),
  busy = ref(false),
  error = ref(''),
  lines = ref<Line[]>([]),
  drag = ref(false)
const tracking = ref(''),
  carrier = ref(''),
  name = ref(''),
  phone = ref(''),
  address = ref(''),
  student = ref(0),
  size = ref('S'),
  store = ref<Warehouse>(),
  saved = ref<Parcel>(),
  saving = ref(false),
  conflict = ref(''),
  marked = ref(-1)
const students = computed(() => state.users.filter((u) => u.enabled && u.role === 'student'))
const account = computed(() => students.value.find((u) => u.id === student.value))
const mismatch = computed(
  () =>
    !!account.value &&
    ((!!name.value && !name.value.includes('*') && name.value !== account.value.name) ||
      (!!phone.value && !phone.value.includes('*') && phone.value !== account.value.phone)),
)
const acknowledged = ref(false)
let stream: MediaStream | undefined,
  disposed = false
const controller = new AbortController()
async function load() {
  try {
    store.value = await api<Warehouse>('/warehouse')
  } catch (e) {
    notify((e as Error).message, 'error')
  }
}
onMounted(load)
function match() {
  acknowledged.value = false
  student.value = 0
  const possible = students.value.filter(
    (u) =>
      name.value === u.name ||
      phone.value === u.phone ||
      (phone.value.includes('*') && phone.value.endsWith(u.phone.slice(-4)) && name.value === u.name),
  )
  const exact = possible.filter(
    (u) =>
      (!name.value || name.value === u.name || name.value.includes('*')) &&
      (!phone.value ||
        phone.value === u.phone ||
        (phone.value.includes('*') && phone.value.endsWith(u.phone.slice(-4)))),
  )
  if (exact.length === 1) student.value = exact[0].id
}
function parse() {
  const all = lines.value.map((l) => l.text.trim().replace(/\s+/g, '')).join('\n')
  const start = all.search(/收件人|收方|收货人|收件地址/)
  const receiver = start >= 0 ? all.slice(start) : all
  const scope = receiver.split(/寄件人|寄方|发件人/)[0]
  const barcode = lines.value.find((l) => l.barcode && /^[a-z0-9-]{8,32}$/i.test(l.text))?.text
  const number =
    all.match(/(?:运单号|运单编号|快递单号|物流单号|单号)[:：#]?([A-Za-z0-9-]{6,32})/i)?.[1] ||
    all.match(/[a-z]{2,5}\d{8,22}/i)?.[0] ||
    all.match(/^\d{12,22}$/m)?.[0]
  tracking.value = (barcode || number || '').toUpperCase()
  conflict.value =
    barcode && number && barcode.toUpperCase() !== number.toUpperCase()
      ? '条码和印刷单号不同，请核对后再入库。'
      : ''
  carrier.value = infer(tracking.value) || carriers.find((c) => all.includes(c.slice(0, 2))) || ''
  phone.value = scope.match(/(?:^|[^\dA-Za-z])(1[\d*]{10})(?!\d)/m)?.[1] || ''
  name.value =
    scope
      .match(/(?:收件人姓名|收件人|收方|收货人|姓名|收)[:：]?([\u4e00-\u9fa5*·]{2,12})/)?.[1]
      .split(/电话|手机|地址/)[0] || ''
  address.value =
    scope.match(/(?:收件地址|收货地址|地址|住址)[:：]?([^\n]+)/)?.[1] ||
    scope.split('\n').find((t) => t.length > 6 && /省|市|区|栋|苑|街道|路/.test(t)) ||
    ''
  if (!name.value && phone.value)
    name.value =
      scope
        .split('\n')
        .find((t) => t.includes(phone.value))
        ?.split(phone.value)[0]
        .match(/^([\u4e00-\u9fa5*]{2,5})$/)?.[1] || ''
  match()
}
function uncertain(value: string) {
  return (
    preview.value &&
    (!value || !lines.value.some((l) => l.confidence >= 0.75 && l.text.replace(/\s/g, '').includes(value)))
  )
}
function stop() {
  stream?.getTracks().forEach((t) => t.stop())
  shoot.value = false
}
function reset() {
  stop()
  if (preview.value) URL.revokeObjectURL(preview.value)
  preview.value =
    tracking.value =
    carrier.value =
    name.value =
    phone.value =
    address.value =
    error.value =
    conflict.value =
      ''
  student.value = 0
  lines.value = []
  saved.value = undefined
  acknowledged.value = false
  marked.value = -1
}
async function camera() {
  reset()
  shoot.value = true
  try {
    stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: { ideal: 'environment' }, width: { ideal: 1920 } },
    })
    await nextTick()
    if (disposed || !shoot.value || !video.value) {
      stop()
      return
    }
    video.value.srcObject = stream
    await video.value.play()
  } catch {
    stop()
    error.value = '无法打开相机，请检查设备或改用上传图片。'
  }
}
function snap() {
  const v = video.value
  if (!v?.videoWidth) return
  const canvas = document.createElement('canvas')
  canvas.width = v.videoWidth
  canvas.height = v.videoHeight
  canvas.getContext('2d')?.drawImage(v, 0, 0)
  stop()
  canvas.toBlob(
    (b) => {
      if (b) void read(b)
    },
    'image/jpeg',
    0.95,
  )
}
async function read(blob?: Blob) {
  if (!blob || busy.value || saving.value || disposed) return
  reset()
  drag.value = false
  if (blob.size > 12 * 1024 * 1024 || !blob.type.startsWith('image/')) {
    error.value = '请上传 12 MB 以内的图片'
    return
  }
  busy.value = true
  preview.value = URL.createObjectURL(blob)
  try {
    const r = await fetch('/api/ocr', {
      method: 'POST',
      body: blob,
      signal: AbortSignal.any([controller.signal, AbortSignal.timeout(49000)]),
    })
    const payload = await r.json()
    if (!r.ok) throw new Error(payload.error)
    lines.value = payload
    parse()
    if (!lines.value.length) error.value = '未读到文字或条码，请重新拍照或手动填写。'
  } catch (e) {
    error.value = (e as Error).message || '识别失败，请重新拍摄。'
  } finally {
    busy.value = false
  }
}
function upload() {
  const f = file.value?.files?.[0]
  if (file.value) file.value.value = ''
  void read(f)
}
async function sample() {
  await read(await (await fetch('/sample-waybill.png')).blob())
}
async function save() {
  if (
    !student.value ||
    !tracking.value ||
    !carrier.value ||
    busy.value ||
    saving.value ||
    saved.value ||
    ((mismatch.value || conflict.value) && !acknowledged.value)
  )
    return
  saving.value = true
  error.value = ''
  try {
    saved.value = await api<Parcel>('/parcels', 'POST', {
      tracking: tracking.value,
      carrier: carrier.value,
      recipientId: student.value,
      shelf: 'auto:' + size.value,
    })
    notify('已入库，取件通知已发送')
    await Promise.all([load(), refresh()])
  } catch (e) {
    error.value = (e as Error).message
  } finally {
    saving.value = false
  }
}
onUnmounted(() => {
  disposed = true
  controller.abort()
  reset()
})
</script>
<template>
  <div class="page-heading">
    <h1>面单识别</h1>
    <button class="btn" @click="go('intake')">批量扫码<ArrowUpRight :size="15" /></button>
  </div>
  <div class="workbench">
    <section class="card capture">
      <header>
        <b><ScanText :size="19" />面单原图</b><small><ShieldCheck :size="15" />本机识别 · 不保存照片</small>
      </header>
      <div
        class="viewport"
        :class="{ drag, busy }"
        @dragover.prevent="drag = true"
        @dragleave="drag = false"
        @drop.prevent="read($event.dataTransfer?.files[0])"
      >
        <div class="photo" v-if="preview">
          <img :src="preview" alt="待核对面单" /><button
            v-for="(l, i) in lines"
            :key="i"
            class="box"
            :class="{ weak: l.confidence < 0.75, marked: i === marked }"
            :style="{
              left: l.box[0] * 100 + '%',
              top: l.box[1] * 100 + '%',
              width: l.box[2] * 100 + '%',
              height: l.box[3] * 100 + '%',
            }"
            :title="l.text"
            @click="marked = i"
          ></button>
        </div>
        <video v-else-if="shoot" ref="video" playsinline muted></video>
        <div v-else class="drop">
          <div class="label-art">
            <div><b>QIDI</b><i></i><i></i><em></em><span>SF · EXPRESS</span></div>
            <ScanText :size="53" />
          </div>
          <h2>将面单图片拖到这里</h2>
          <p>完整拍摄条码、收件人和电话，图片不超过 12 MB</p>
          <button v-if="state.demo" class="link" @click="sample">
            <FileScan :size="15" />试用示例面单
          </button>
        </div>
        <div v-if="busy" role="status" class="recognition">正在本机识别…</div>
      </div>
      <div class="actions">
        <input type="file" hidden accept="image/*" ref="file" @change="upload" aria-label="选择面单图片" />
        <button class="btn primary" v-if="shoot" @click="snap"><Camera :size="17" />拍照识别</button>
        <button class="btn primary" v-else :disabled="busy || saving" @click="file?.click()">
          <Upload :size="16" />上传图片
        </button>
        <button class="btn" :disabled="busy || saving" @click="shoot ? stop() : camera()">
          <Camera :size="16" />{{ shoot ? '关闭相机' : '拍摄面单' }}
        </button>
        <button
          v-if="preview"
          :disabled="busy || saving"
          class="icon-btn"
          aria-label="清空面单"
          @click="reset"
        >
          <RotateCcw :size="17" />
        </button>
      </div>
      <p v-if="lines[marked]" class="caption">
        {{ lines[marked].text }}　·　置信度 {{ Math.round(lines[marked].confidence * 100) }}%
      </p>
    </section>
    <section class="card info">
      <header><b>核对入库信息</b><small>橙色字段请复核</small></header>
      <div v-if="saved" class="done">
        <CheckCircle2 :size="45" />
        <h2>入库成功</h2>
        <p>{{ saved.tracking }} · {{ saved.recipient }}</p>
        <strong>{{ saved.shelf }}</strong><button
          class="btn primary"
          @click="go('warehouse', String(saved.id))"
        >
          查看货架</button
        ><button class="link" @click="reset">继续识别</button>
      </div>
      <form v-else @submit.prevent="save">
        <label class="field" :class="{ weak: uncertain(tracking) }"
          >运单号<input
            v-model.trim="tracking"
            @input="acknowledged = false"
            required
            placeholder="识别或手动填写"
            maxlength="32"
        /></label>
        <label class="field"
          >快递公司<select v-model="carrier" required>
            <option value="">请选择</option>
            <option v-for="c in carriers" :key="c">{{ c }}</option>
          </select></label
        >
        <div class="pair">
          <label class="field" :class="{ weak: uncertain(name) }"
            >收件人<input v-model.trim="name" placeholder="姓名" @input="match" /></label
          ><label class="field" :class="{ weak: uncertain(phone) }"
            >联系电话<input v-model.trim="phone" placeholder="手机号" @input="match"
          /></label>
        </div>
        <label class="field" :class="{ weak: uncertain(address) }"
          >收件地址<input v-model.trim="address" placeholder="仅用于核对，不修改学生资料"
        /></label>
        <label class="field"
          >绑定学生<select v-model="student" required @change="acknowledged = false">
            <option :value="0">请核对并选择收件账号</option>
            <option v-for="u in students" :value="u.id" :key="u.id">
              {{ u.name }} · {{ u.phone.slice(-4) }} · {{ u.dorm }}
            </option>
          </select></label
        >
        <label v-if="mismatch || conflict" class="confirm"
          ><input type="checkbox" v-model="acknowledged" />{{
            conflict || '图中信息与账号不一致。'
          }}已人工核实</label
        >
        <label class="field"
          >包裹大小与推荐位置<select v-model="size">
            <option v-for="s in ['S', 'M', 'L']" :key="s" :value="s">
              {{ sizes[s] }}　·　{{ store?.recommended[s] || '暂无空位' }}
            </option>
          </select></label
        >
        <button
          class="btn primary"
          :disabled="
            saving ||
            busy ||
            !tracking ||
            !student ||
            !carrier ||
            ((!!conflict || mismatch) && !acknowledged)
          "
        >
          <PackagePlus :size="17" />确认入库
        </button>
        <small>按绑定账号发送取件通知。最终库位以入库回执为准。</small>
      </form>
      <p class="error" role="alert" v-if="error">{{ error }}</p>
    </section>
  </div>
</template>
<style scoped>
.workbench {
  display: grid;
  grid-template-columns: 1.4fr 1fr;
  gap: 20px;
  align-items: start;
}
.card {
  padding: 23px;
}
header,
header b,
small,
.actions,
.confirm {
  display: flex;
  gap: 8px;
  align-items: center;
}
header {
  justify-content: space-between;
  margin-bottom: 20px;
  flex-wrap: wrap;
}
header b {
  font-size: 16px;
}
header svg {
  color: var(--accent);
}
small,
.caption,
.drop p {
  color: var(--muted);
  font-size: 12px;
}
.viewport {
  display: grid;
  justify-items: center;
  align-items: center;
  position: relative;
  min-height: 460px;
  border-radius: 14px;
  overflow: hidden;
  border: 1px dashed var(--stroke);
  background:
    radial-gradient(ellipse at 50% 30%, #efac7924, transparent 62%),
    radial-gradient(var(--stroke) 1px, transparent 1px) 0 0/18px 18px,
    var(--canvas);
}
.drag {
  border-color: var(--accent);
}
.photo {
  position: relative;
  max-width: 100%;
}
.photo img,
video {
  max-height: 65vh;
  max-width: 100%;
  display: block;
}
.box {
  position: absolute;
  outline: 1.5px solid #15b18b;
  background: #19bb8e16;
  border-radius: 4px;
}
.box.weak {
  outline-color: #fb7d25;
  background: #f87f201a;
}
.box:hover,
.box.marked {
  outline: 3px solid #558aff;
}
.actions {
  justify-content: center;
  margin-top: 18px;
  flex-wrap: wrap;
}
.caption {
  text-align: center;
  margin-top: 12px;
  overflow-wrap: anywhere;
}
.drop {
  text-align: center;
  padding: 24px;
}
.drop p {
  margin: 10px 0 22px;
}
.label-art {
  position: relative;
  display: grid;
  place-items: center;
  width: 145px;
  margin: 0 auto 38px;
}
.label-art > div {
  width: 98px;
  padding: 15px 12px;
  text-align: left;
  color: #263947;
  background: #fff;
  border: 1px solid #e6e1d9;
  border-radius: 10px;
  transform: rotate(-12deg);
  box-shadow:
    0 16px 28px #59321020,
    8px 8px 0 #fec095;
}
.label-art svg {
  position: absolute;
  color: #f7702b;
  bottom: -14px;
  right: 0;
  background: #fff6eb;
  padding: 10px;
  border-radius: 16px;
  box-shadow: 0 8px 18px #51301222;
}
.label-art i,
.label-art em {
  display: block;
  height: 4px;
  width: 88%;
  background: #ccd3dc;
  margin: 7px 0;
}
.label-art i + i {
  width: 60%;
}
.label-art em {
  height: 23px;
  width: 100%;
  background: repeating-linear-gradient(
    90deg,
    #24394a 0 2px,
    white 2px 3px,
    #24394a 3px 4px,
    white 4px 7px
  );
}
.label-art span {
  font-size: 8px;
  font-weight: 700;
}
form {
  display: grid;
  gap: 14px;
}
.pair {
  display: grid;
  grid-template-columns: 1fr 1.3fr;
  gap: 10px;
}
.field {
  min-width: 0;
  margin: 0;
}
.weak input {
  border-color: #f09842;
}
.confirm {
  color: #de7c1f;
  font-size: 13px;
}
.confirm input {
  width: 16px;
  height: 16px;
  accent-color: var(--accent);
}
.done {
  display: grid;
  gap: 18px;
  justify-items: center;
  padding-block: 64px;
}
.done strong {
  font-size: 40px;
}
.done svg {
  color: var(--green);
}
.recognition {
  position: absolute;
  bottom: 16px;
  background: #1a283bda;
  color: white;
  padding: 8px 18px;
  border-radius: 40px;
}
.busy:after {
  content: '';
  position: absolute;
  inset: 0 0 auto;
  height: 2px;
  background: var(--accent);
  animation: read 1.6s ease-in-out infinite alternate;
  box-shadow: 0 0 14px #fa7323;
}
@keyframes read {
  to {
    top: 99%;
  }
}
@media (max-width: 920px) {
  .workbench {
    display: block;
  }
  .card {
    padding: 16px;
    margin-bottom: 15px;
  }
  .viewport {
    min-height: 300px;
  }
  .actions .btn {
    padding: 0 10px;
  }
}
</style>
