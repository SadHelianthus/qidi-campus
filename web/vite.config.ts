import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
export default defineConfig({
  plugins: [vue()],
  server: { proxy: { '/api': { target: 'http://127.0.0.1:8787', changeOrigin: false } } },
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes('/three/build/three.core.js')) return 'three-core'
          if (id.includes('/three/build/three.module.js')) return 'three-renderer'
          if (id.includes('/zrender/')) return 'renderer'
          if (id.includes('/echarts/')) return 'charts'
        },
      },
    },
  },
})
