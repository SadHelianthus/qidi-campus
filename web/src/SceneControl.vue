<script setup lang="ts">
import { ref } from 'vue'
import { Sun, Moon, Sunset, CloudRain, CloudSnow, RefreshCw, Clock3 } from '@lucide/vue'
import { skies, times, timeMode, skyMode, type Phase, type Weather } from './ambience'
import Modal from './Modal.vue'
import CampusSky from './CampusSky.vue'
defineProps<{ phase: Phase; weather: Weather }>()
const show = ref(false)
const icons = {
  day: Sun,
  night: Moon,
  dusk: Sunset,
  auto: Clock3,
  clear: Sun,
  rain: CloudRain,
  snow: CloudSnow,
  cycle: RefreshCw,
}
function resetScene() {
  timeMode.value = 'auto'
  skyMode.value = 'clear'
}
</script>
<template>
  <button
    class="scene-control"
    aria-label="场景环境"
    title="切换昼夜和模拟天气"
    aria-haspopup="dialog"
    @click="show = true"
  >
    <component :is="icons[weather === 'clear' ? phase : weather]" :size="17" />
    <span>{{ times[phase] }} · {{ skies[weather] }}</span>
  </button>
  <Modal v-if="show" title="场景环境" @close="show = false">
    <div class="window"><CampusSky :phase="phase" :weather="weather" /></div>
    <h3>光线</h3>
    <div class="options">
      <button
        v-for="(label, key) in times"
        :key="key"
        :aria-pressed="timeMode === key"
        @click="timeMode = key"
      >
        <component :is="icons[key]" :size="18" />{{ label }}
      </button>
    </div>
    <h3>模拟天气</h3>
    <div class="options">
      <button
        v-for="(label, key) in skies"
        :key="key"
        :aria-pressed="skyMode === key"
        @click="skyMode = key"
      >
        <component :is="icons[key]" :size="18" />{{ label }}
      </button>
    </div>
    <p>
      仓库和叫号页共用此设置。自动光线跟随北京时间，天气轮换每分钟切换一次。{{
        skyMode === 'cycle' ? '减少动效时轮换暂停，显示晴天。' : ''
      }}
    </p>
    <template #footer>
      <button class="link" @click="resetScene">恢复默认</button>
      <button class="btn primary" @click="show = false">完成</button>
    </template>
  </Modal>
</template>
<style scoped>
.scene-control {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 0 14px;
  height: 37px;
  min-width: 37px;
  color: var(--ink);
  font-size: 13px;
  background: var(--glass);
  backdrop-filter: var(--frost);
  box-shadow: var(--glass-shadow);
  border-radius: 24px;
}
.scene-control:hover {
  color: var(--accent);
}
.window {
  position: relative;
  height: 120px;
  border-radius: 15px;
  overflow: hidden;
}
h3 {
  margin: 18px 0 9px;
  font-size: 14px;
}
.options {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}
.options button {
  border-radius: 14px;
  display: grid;
  justify-items: center;
  gap: 5px;
  padding: 11px 0;
  font-size: 13px;
  color: var(--subtle);
  background: var(--tint);
}
.options button[aria-pressed='true'] {
  background: var(--soft);
  color: var(--accent);
  box-shadow: inset 0 0 0 1.5px var(--brand);
}
p {
  font-size: 12px;
  color: var(--muted);
  line-height: 1.6;
  margin-top: 16px;
}
.link {
  margin-right: auto;
  font-size: 13px;
}
@media (max-width: 810px) {
  .scene-control {
    padding: 0;
  }
  .scene-control span {
    display: none;
  }
}
</style>
