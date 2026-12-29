import { createApp } from 'vue'
import '@fontsource-variable/inter/index.css'
import './styles.css'
import App from './App.vue'

import './polish.css'
import './studio.css'
createApp(App).mount('#app')

if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js').catch(() => console.warn('当前环境不支持离线页'))
}
