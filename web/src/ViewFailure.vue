<script setup lang="ts">
import { RefreshCw, CloudOff } from '@lucide/vue'
function reload() {
  location.reload()
}
</script>
<template>
  <div class="reconnect-box" role="alert">
    <CloudOff :size="40" />
    <h2>页面未能载入</h2>
    <p>连接中断或服务已更新，重新加载可获取当前版本。</p>
    <button class="btn primary" @click="reload"><RefreshCw :size="16" />重新加载</button>
  </div>
</template>
