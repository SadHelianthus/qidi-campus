<script setup lang="ts">
import { computed } from 'vue'
const props = defineProps<{ name: string }>()
const carriers: Record<string, [string, string]> = {
  顺丰速运: ['SF', '#252629'],
  中通快递: ['ZTO', '#2588e8'],
  圆通速递: ['YT', '#8250bd'],
  韵达快递: ['YD', '#ffc21d'],
  京东物流: ['JD', '#ef4140'],
  '邮政 EMS': ['EMS', '#11816d'],
  申通快递: ['STO', '#fc7221'],
  极兔速递: ['JT', '#dc3734'],
}
const badge = computed(() => carriers[props.name] || [props.name.charAt(0), '#7f889b'])
</script>
<template>
  <span class="carrier-name"
    ><i :style="{ background: badge[1], color: name === '韵达快递' ? '#29232a' : '#fff' }">{{ badge[0] }}</i
    >{{ name }}</span
  >
</template>
<style scoped>
.carrier-name {
  display: inline-flex;
  align-items: center;
  gap: 9px;
  white-space: nowrap;
}
i {
  display: inline-grid;
  place-items: center;
  min-width: 25px;
  height: 25px;
  padding: 0 2px;
  border-radius: 50%;
  font-style: italic;
  font-weight: 800;
  font-size: 10px;
  letter-spacing: -0.5px;
}
</style>
