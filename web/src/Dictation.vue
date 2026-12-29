<script setup lang="ts">
import { onUnmounted, ref } from 'vue'
import { Mic, Square, LoaderCircle } from '@lucide/vue'
import { notify } from './store'
const props = defineProps<{ available: boolean }>()
const emit = defineEmits<{ transcript: [string] }>()
const recording = ref(false),
  loading = ref(false)
let recorder: MediaRecorder | undefined,
  stream: MediaStream | undefined,
  timer = 0,
  disposed = false
const abort = new AbortController()
function stop() {
  clearTimeout(timer)
  if (recorder?.state === 'recording') recorder.stop()
  stream?.getTracks().forEach((t) => t.stop())
  recording.value = false
}
// Convert browser-native audio to a short mono 16 kHz signed PCM WAVE in memory.
async function wav(blob: Blob) {
  const decoder = new OfflineAudioContext(1, 1, 16000)
  const data = await decoder.decodeAudioData(await blob.arrayBuffer())
  const samples = data.getChannelData(0)
  const bytes = new ArrayBuffer(44 + samples.length * 2),
    v = new DataView(bytes)
  function label(offset: number, str: string) {
    for (let i = 0; i < str.length; i++) v.setUint8(offset + i, str.charCodeAt(i))
  }
  label(0, 'RIFF')
  v.setUint32(4, bytes.byteLength - 8, true)
  label(8, 'WAVEfmt ')
  v.setUint32(16, 16, true)
  v.setUint16(20, 1, true)
  v.setUint16(22, 1, true)
  v.setUint32(24, 16000, true)
  v.setUint32(28, 32000, true)
  v.setUint16(32, 2, true)
  v.setUint16(34, 16, true)
  label(36, 'data')
  v.setUint32(40, bytes.byteLength - 44, true)
  let loud = 0
  samples.forEach((s, i) => {
    loud = Math.max(loud, Math.abs(s))
    v.setInt16(44 + i * 2, Math.max(-1, Math.min(1, s)) * 32767, true)
  })
  if (loud < 0.005 || samples.length < 6400) throw new Error('没有听清，请再说一次')
  return new Blob([bytes], { type: 'audio/wav' })
}
async function toggle() {
  if (recording.value) {
    stop()
    return
  }
  if (!props.available) {
    notify('请先运行随附的本地模型安装器', 'error')
    return
  }
  loading.value = true
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true })
    if (disposed) {
      stop()
      return
    }
    recorder = new MediaRecorder(stream)
    const chunks: Blob[] = []
    recorder.ondataavailable = (e) => chunks.push(e.data)
    recorder.onstop = async () => {
      if (disposed) return
      loading.value = true
      try {
        const blob = await wav(new Blob(chunks, { type: chunks[0]?.type }))
        const response = await fetch('/api/voice', { method: 'POST', body: blob, signal: abort.signal })
        const result = await response.json()
        if (!response.ok) throw new Error(result.error)
        if (!disposed) emit('transcript', result.text)
      } catch (e) {
        if (!disposed) notify((e as Error).message, 'error')
      } finally {
        loading.value = false
      }
    }
    recorder.start()
    recording.value = true
    timer = window.setTimeout(stop, 30000)
  } catch {
    stop()
    notify('无法打开麦克风，请检查浏览器权限或直接输入文字。', 'error')
  } finally {
    loading.value = false
  }
}
onUnmounted(() => {
  disposed = true
  abort.abort()
  stop()
})
</script>
<template>
  <button
    class="voice"
    type="button"
    :disabled="loading"
    @click="toggle"
    :aria-label="recording ? '停止录音' : '语音输入'"
    :title="recording ? '停止录音' : '语音输入，最长 30 秒'"
  >
    <component :is="loading ? LoaderCircle : recording ? Square : Mic" :size="18" />{{
      recording ? '停止录音' : loading ? '转写中' : ''
    }}
  </button>
</template>
<style scoped>
button.voice {
  color: var(--ink);
  background: var(--canvas);
  margin-left: auto;
  gap: 4px;
}
button.voice[aria-label='停止录音'] {
  background: #e6554c;
  color: white;
}
</style>
