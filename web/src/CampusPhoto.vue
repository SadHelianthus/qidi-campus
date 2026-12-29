<script setup lang="ts">
import { ref, watch } from 'vue'
import { Camera, Trash2 } from '@lucide/vue'
import { state } from './store'
const props = defineProps<{ name: string; preview: string }>()
const file = ref<HTMLInputElement>()
const photo = ref('')
const help = ref('')
const key = () => 'qidi.campus.photo.' + state.user.id + '.' + props.name
watch(
  () => props.name,
  () => {
    help.value = ''
    photo.value = ''
    try {
      const value = localStorage.getItem(key()) || ''
      photo.value = /^data:image\/jpeg;base64,[a-zA-Z0-9+/=]+$/.test(value) ? value : ''
    } catch {
      /* restricted storage */
    }
  },
  { immediate: true },
)
async function choose(e: Event) {
  const input = e.currentTarget as HTMLInputElement
  const f = input.files?.[0]
  if (!f) return
  input.value = ''
  const id = key()
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(f.type) || f.size > 8 * 1024 * 1024) {
    help.value = '请选择 8 MB 以内的 JPG、PNG 或 WebP 照片'
    return
  }
  try {
    const image = await createImageBitmap(f)
    const canvas = document.createElement('canvas')
    const scale = Math.min(1, 850 / Math.max(image.width, image.height))
    canvas.width = Math.max(1, Math.round(scale * image.width))
    canvas.height = Math.max(1, Math.round(scale * image.height))
    canvas.getContext('2d')!.drawImage(image, 0, 0, canvas.width, canvas.height)
    image.close()
    if (id !== key()) return
    const url = canvas.toDataURL('image/jpeg', 0.8)
    localStorage.setItem(id, url)
    photo.value = url
    help.value = ''
  } catch {
    help.value = '无法保存，请检查图片和浏览器存储空间。'
  }
}
function remove() {
  try {
    localStorage.removeItem(key())
    photo.value = ''
    help.value = ''
  } catch {
    help.value = '浏览器未允许删除本地照片。'
  }
}
</script>
<template>
  <div class="picture">
    <img v-if="photo || preview" :src="photo || preview" :alt="name + (photo ? '本机照片' : '模型预览')" />
    <span>{{ photo ? '本机照片' : '模型预览' }}</span>
    <input ref="file" type="file" accept="image/jpeg,image/png,image/webp" hidden @change="choose" />
    <button title="仅在此浏览器保存有权使用的照片" aria-label="添加本机照片" @click="file?.click()">
      <Camera :size="16" />
    </button>
    <button v-if="photo" class="remove" aria-label="移除本机照片" @click="remove">
      <Trash2 :size="15" />
    </button>
  </div>
  <small role="status" v-if="help">{{ help }}</small>
</template>
<style scoped>
.picture {
  position: relative;
  border-radius: 17px;
  overflow: hidden;
  margin-top: 10px;
  aspect-ratio: 1.95;
  background: linear-gradient(130deg, #ccdff6, #d7eeec);
}
img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
input[hidden] {
  display: none;
}
button,
span {
  position: absolute;
  bottom: 8px;
  border-radius: 22px;
  background: #131e31a6;
  backdrop-filter: blur(10px);
  color: white;
}
span {
  left: 8px;
  font-size: 10px;
  padding: 5px 9px;
}
button {
  right: 8px;
  height: 30px;
  width: 30px;
  display: grid;
  place-items: center;
}
button.remove {
  right: 44px;
}
@media (max-width: 560px) {
  .picture {
    height: 78px;
    width: 100%;
    aspect-ratio: auto;
    margin-top: 8px;
  }
}
</style>
