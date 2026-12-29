<script setup lang="ts">
import {
  Sun,
  Moon,
  Monitor,
  Check,
  GripVertical,
  ArrowUp,
  ArrowDown,
  RotateCcw,
  Palette,
} from '@lucide/vue'
import { ref } from 'vue'
import {
  mode,
  quiet,
  compact,
  sidebar,
  inkSidebar,
  sectionNames,
  layout,
  moveSection,
  resetAppearance,
} from './theme'
import { state } from './store'
import StudioSettings from './StudioSettings.vue'
import Modal from './Modal.vue'
const items = { light: [Sun, '浅色模式'], dark: [Moon, '深色模式'], auto: [Monitor, '跟随系统'] } as const
const open = ref(false)
const dragging = ref(-1)
const over = ref(-1)
function startDrag(event: DragEvent, index: number) {
  dragging.value = index
  event.dataTransfer?.setData('text/plain', layout.value[index])
}
function endDrag() {
  dragging.value = over.value = -1
}
function drop(to: number) {
  moveSection(dragging.value, to)
  endDrag()
}
</script>
<template>
  <div class="switcher">
    <button
      class="icon-btn"
      aria-label="切换外观"
      title="外观与布局"
      aria-haspopup="dialog"
      :aria-expanded="open"
      @click="open = true"
    >
      <Palette :size="20" />
    </button>
    <Modal v-if="open" :title="state.user.id ? '外观与布局' : '外观'" @close="open = false">
      <div class="modes">
        <button
          v-for="([Icon, name], key) in items"
          :key="key"
          :aria-pressed="mode === key"
          @click="mode = key"
        >
          <div :class="['preview', key]" aria-hidden="true">
            <i></i><i></i><i></i><b v-if="mode === key"><Check :size="12" /></b>
          </div>
          <span><component :is="Icon" :size="15" />{{ name }}</span>
        </button>
      </div>
      <div class="choice">
        <h3>动态效果</h3>
        <div class="tabs">
          <button :class="{ active: !quiet }" :aria-pressed="!quiet" @click="quiet = false">
            跟随系统设置
          </button>
          <button :class="{ active: quiet }" :aria-pressed="quiet" @click="quiet = true">减少动效</button>
        </div>
      </div>
      <template v-if="state.user.id">
        <div class="choice">
          <h3>桌面导航</h3>
          <div class="tabs">
            <button :class="{ active: !sidebar }" :aria-pressed="!sidebar" @click="sidebar = false">
              顶部
            </button>
            <button :class="{ active: sidebar }" :aria-pressed="sidebar" @click="sidebar = true">
              侧栏
            </button>
          </div>
        </div>
        <div v-if="sidebar" class="choice">
          <h3>侧栏配色</h3>
          <div class="tabs">
            <button :class="{ active: inkSidebar }" :aria-pressed="inkSidebar" @click="inkSidebar = true">
              <i />墨青
            </button>
            <button
              :class="{ active: !inkSidebar }"
              :aria-pressed="!inkSidebar"
              @click="inkSidebar = false"
            >
              <i />跟随主题
            </button>
          </div>
        </div>
        <div class="choice">
          <h3>信息密度</h3>
          <div class="tabs">
            <button :class="{ active: !compact }" :aria-pressed="!compact" @click="compact = false">
              舒适
            </button>
            <button :class="{ active: compact }" :aria-pressed="compact" @click="compact = true">
              紧凑
            </button>
          </div>
        </div>
        <div class="sections" v-if="state.admin">
          <h3>工作台排序</h3>
          <div
            v-for="(key, i) in layout"
            :key="key"
            class="item"
            draggable="true"
            :class="{ target: over === i && dragging !== i }"
            @dragstart="startDrag($event, i)"
            @dragover.prevent="over = i"
            @drop.prevent="drop(i)"
            @dragend="endDrag"
          >
            <GripVertical :size="15" /><span>{{ sectionNames[key] }}</span>
            <button
              class="icon-btn"
              :aria-label="'上移' + sectionNames[key]"
              :disabled="!i"
              @click="moveSection(i, i - 1)"
            >
              <ArrowUp :size="15" />
            </button>
            <button
              class="icon-btn"
              :aria-label="'下移' + sectionNames[key]"
              :disabled="i === layout.length - 1"
              @click="moveSection(i, i + 1)"
            >
              <ArrowDown :size="15" />
            </button>
          </div>
        </div>
        <StudioSettings />
      </template>
      <template #footer>
        <button v-if="state.user.id" class="more restore" @click="resetAppearance">
          <RotateCcw :size="14" />恢复默认
        </button>
        <button class="btn primary" @click="open = false">完成</button>
      </template>
    </Modal>
  </div>
</template>
<style scoped>
.switcher {
  display: flex;
}
.modes {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 12px;
}
.modes button {
  font-size: 13px;
  font-weight: 550;
  color: var(--subtle);
}
.modes button[aria-pressed='true'] {
  color: var(--accent);
}
.modes span,
.choice,
.item,
.tabs button {
  display: flex;
  align-items: center;
  gap: 7px;
}
.modes span {
  justify-content: center;
  margin-top: 10px;
}
.preview {
  --sheet: #f5f5f7;
  --tile: white;
  position: relative;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 5px;
  background: linear-gradient(180deg, #b1b6c233 22%, transparent 22%), var(--sheet);
  border: 1px solid #829b9c30;
  aspect-ratio: 1.72;
  padding: 18% 7% 7%;
  border-radius: 12px;
  overflow: hidden;
}
.preview.dark {
  --sheet: #141416;
  --tile: #353537;
}
.preview.auto {
  --sheet: linear-gradient(120deg, #f5f5f7 51%, #141416 52%);
}
.preview.auto i:last-of-type {
  background: #353537;
}
.preview i {
  background: var(--tile);
  border-radius: 4px;
}
.preview i:first-child {
  grid-column: 1/-1;
  background: linear-gradient(120deg, #e8f0ff, #7ea0fb);
}
.preview b {
  position: absolute;
  bottom: 5px;
  right: 5px;
  display: grid;
  place-items: center;
  background: var(--brand);
  color: white;
  border-radius: 100%;
  width: 17px;
  height: 17px;
}
[aria-pressed='true'] .preview {
  outline: 2px solid var(--brand);
  outline-offset: 2px;
}
.choice {
  justify-content: space-between;
  padding: 16px 0;
  border-bottom: 1px solid var(--line);
}
.modes + .choice {
  margin-top: 12px;
}
h3 {
  font-size: 14px;
  font-weight: 610;
}
.tabs button {
  min-width: 72px;
  justify-content: center;
  padding: 0 9px;
}
.tabs i {
  width: 11px;
  height: 11px;
  border-radius: 50%;
  background: #173638;
  box-shadow: 0 0 0 1px #96a4a748;
}
.tabs button + button i {
  background: var(--paper);
}
.sections h3 {
  margin-block: 18px 12px;
}
.item {
  border-radius: 11px;
  border: 1px solid var(--line);
  padding: 4px 7px 4px 13px;
  margin-top: 7px;
  cursor: grab;
  color: var(--muted);
}
.item span {
  flex: 1;
  color: var(--ink);
  font-size: 13px;
}
.item.target {
  border-color: var(--brand);
  background: var(--soft);
}
.item button:disabled {
  opacity: 0.26;
}
.restore {
  margin-right: auto;
  gap: 6px;
  color: var(--muted);
}
@media (max-width: 410px) {
  .modes {
    gap: 9px;
  }
  .modes span,
  .tabs button {
    font-size: 12px;
    gap: 4px;
  }
  .tabs button {
    min-width: 61px;
    padding: 0 6px;
  }
}
</style>
