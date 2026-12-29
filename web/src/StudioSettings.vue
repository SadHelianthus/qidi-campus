<script setup lang="ts">
import { Check, ImagePlus, Trash2 } from '@lucide/vue'
import { ref } from 'vue'
import { state } from './store'
import {
  palettes,
  accent,
  layouts,
  styleMode,
  papers,
  paper,
  photo,
  clearPhoto,
  choosePhoto,
} from './studio'
const upload = ref<HTMLInputElement>()
</script>
<template>
  <section class="studio">
    <div class="row">
      <h3>强调色</h3>
      <div class="tones">
        <button
          v-for="([title, color], key) in palettes"
          :key="key"
          :title="title"
          :aria-label="title"
          :aria-pressed="accent === key"
          :style="{ '--t': color }"
          @click="accent = key"
        >
          <Check v-if="accent === key" :size="15" />
        </button>
      </div>
    </div>
    <div class="tabs">
      <button
        v-for="(title, key) in layouts"
        :key="key"
        :class="{ active: styleMode === key }"
        :aria-pressed="styleMode === key"
        @click="styleMode = key"
      >
        {{ title }}
      </button>
    </div>
    <small v-if="styleMode !== 'standard'">{{
      styleMode === 'focus' ? '收起常用导航，从右上角菜单切换页面。' : '减少装饰和动效，保留业务信息。'
    }}</small>
    <template v-if="state.admin">
      <div class="row">
        <h3>工作台壁纸</h3>
        <input
          hidden
          ref="upload"
          type="file"
          accept="image/png,image/jpeg,image/webp"
          @change="choosePhoto"
        />
        <div class="tones">
          <button class="link" @click="upload?.click()"><ImagePlus :size="15" />选择照片</button>
          <button v-if="photo" aria-label="删除本机壁纸" class="link" @click="clearPhoto">
            <Trash2 :size="15" />
          </button>
        </div>
      </div>
      <div class="papers">
        <template v-for="(name, k) in papers" :key="k">
          <button v-if="k !== 'local' || photo" :aria-pressed="paper === k" @click="paper = k">
            <i :class="k" :style="k === 'local' ? { backgroundImage: 'url(' + photo + ')' } : undefined"></i
            >{{ name }}
          </button>
        </template>
      </div>
      <small v-if="photo">照片仅保存在此浏览器，点击垃圾桶可删除。</small>
    </template>
  </section>
</template>
<style scoped>
.studio {
  display: grid;
  gap: 11px;
  margin-top: 18px;
}
.row,
.tones,
.tones button {
  display: flex;
  align-items: center;
  gap: 9px;
}
.row {
  justify-content: space-between;
  min-height: 32px;
}
.tones button[aria-pressed] {
  border-radius: 50%;
  width: 26px;
  height: 26px;
  background: var(--t);
  color: white;
  justify-content: center;
}
.tones button[aria-pressed='true'] {
  outline: 2px solid var(--t);
  outline-offset: 2px;
}
.row h3 {
  font-size: 14px;
  font-weight: 560;
}
.link {
  font-size: 13px;
}
small {
  color: var(--muted);
}
.tabs,
.papers {
  display: flex;
  gap: 8px;
}
.tabs {
  border-radius: 13px;
  padding: 4px;
  background: var(--tint);
  border: 1px solid var(--line);
}
.tabs button,
.papers button {
  flex: 1;
  font-size: 13px;
}
.tabs button {
  border-radius: 9px;
  padding: 6px;
}
.tabs .active {
  background: var(--paper);
  box-shadow: 0 2px 7px #0e284021;
  color: var(--accent);
  font-weight: 600;
}
.papers button {
  font-size: 12px;
}
.papers i {
  display: block;
  background-size: cover;
  background-position: center;
  height: 46px;
  border-radius: 11px;
  margin: 2px 2px 8px;
}
.papers button[aria-pressed='true'] i {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.campus {
  background-image: url('/campus-view.webp');
}
.silk {
  background:
    radial-gradient(ellipse at 72% 15%, #7fe6e4, transparent 55%), linear-gradient(130deg, #d9ebff, #6592ee);
}
.glow {
  background:
    radial-gradient(ellipse at 75% 80%, #ffde98, transparent 55%), linear-gradient(130deg, #483dd2, #e39cf4);
}
</style>
