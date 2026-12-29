<script setup lang="ts">
import { ref, onBeforeUnmount, nextTick } from 'vue'
import { Camera, ImagePlus, X } from '@lucide/vue'
import type { IScannerControls } from '@zxing/browser'
const props = defineProps<{ continuous?: boolean }>()
const emit = defineEmits<{ result: [string]; reading: [boolean] }>()
const active = ref(false),
  video = ref<HTMLVideoElement>(),
  message = ref(''),
  upload = ref<HTMLInputElement>()
let control: IScannerControls | undefined,
  last = '',
  lastTime = 0,
  disposed = false
async function decoder() {
  const { BrowserMultiFormatReader } = await import('@zxing/browser')
  return new BrowserMultiFormatReader()
}
// A downloaded pass is already straight and tightly cropped, so it can also
// be read as a QR grid without locating finder patterns in a photograph.
async function readPassFile(url: string) {
  const [{ BrowserQRCodeReader }, { DecodeHintType }] = await Promise.all([
    import('@zxing/browser'),
    import('@zxing/library'),
  ])
  const reader = new BrowserQRCodeReader(new Map([[DecodeHintType.PURE_BARCODE, true]]))
  return reader.decodeFromImageUrl(url)
}
function stop() {
  active.value = false
  control?.stop()
  control = undefined
}
async function camera() {
  message.value = ''
  active.value = true
  await nextTick()
  try {
    const reader = await decoder()
    if (!video.value || disposed || !active.value) return
    const ctl = await reader.decodeFromVideoDevice(undefined, video.value, (res, _, controls) => {
      if (disposed || !active.value) {
        controls.stop()
        return
      }
      if (!res) return
      const value = res.getText().trim()
      if (last === value && Date.now() - lastTime < 2500) return
      last = value
      lastTime = Date.now()
      if (!props.continuous) {
        controls.stop()
        active.value = false
      }
      emit('result', value)
    })
    if (disposed || !active.value) ctl.stop()
    else control = ctl
  } catch {
    stop()
    message.value = '无法打开摄像头，请检查设备权限，或选择本地图片。'
  }
}
async function read() {
  const files = Array.from(upload.value?.files || [])
  if (!files.length) return
  upload.value!.value = ''
  stop()
  message.value = ''
  if (files.length > 50) {
    message.value = '每次最多识别 50 张图片，请分批选择。'
    return
  }
  emit('reading', true)
  try {
    let failures = 0
    const reader = await decoder()
    for (const file of files) {
      if (disposed) break
      const url = URL.createObjectURL(file)
      try {
        const result = await reader.decodeFromImageUrl(url).catch((error) => {
          if (props.continuous || disposed) throw error
          return readPassFile(url)
        })
        if (!disposed) emit('result', result.getText().trim())
      } catch {
        failures++
      } finally {
        URL.revokeObjectURL(url)
      }
    }
    if (failures) message.value = failures + ' 张图片未识别，请换一张清晰的条码或二维码。'
  } catch {
    message.value = '无法加载识别组件，请刷新后再试。'
  } finally {
    emit('reading', false)
  }
}
defineExpose({ stop })
onBeforeUnmount(() => {
  disposed = true
  stop()
})
</script>
<template>
  <div class="scanner">
    <div class="scanctrl">
      <button type="button" class="btn small" @click="active ? stop() : camera()">
        <Camera :size="15" />{{ active ? '停止扫描' : '相机扫码' }}</button
      ><button type="button" class="btn small" @click="upload?.click()">
        <ImagePlus :size="15" />识别图片
      </button>
      <input
        ref="upload"
        aria-label="选择条码图片"
        type="file"
        accept="image/*"
        :multiple="continuous"
        hidden
        @change="read"
      />
    </div>
    <div v-if="active" class="preview">
      <video ref="video" playsinline muted></video><i></i
      ><button type="button" aria-label="停止扫描" @click="stop"><X :size="18" /></button>
    </div>
    <p v-if="message" class="error">{{ message }}</p>
  </div>
</template>
<style scoped>
.scanctrl {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  justify-content: center;
}
.preview {
  margin: 12px auto 0;
  max-width: 440px;
  height: 216px;
  border-radius: 14px;
  overflow: hidden;
  position: relative;
  background: #1a2233;
}
video {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.preview button {
  position: absolute;
  right: 10px;
  top: 10px;
  color: white;
  background: #0006;
  padding: 7px;
  border-radius: 50%;
}
.preview i {
  position: absolute;
  top: 50%;
  left: 10%;
  right: 10%;
  height: 2px;
  background: #2997ff;
  box-shadow: 0 1px 12px #ff712d;
}
</style>
