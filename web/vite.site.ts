import { copyFileSync, renameSync } from 'node:fs'
import { resolve } from 'node:path'
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// This public build has no workstation entry, login, PWA, or private data directory.
const files = [
  'mark.svg',
  'campus.bin',
  'campus-lite.bin',
  'avenues.json',
  'campus-view.webp',
  'sample-waybill.png',
]
const outDir = 'dist-site'
export default defineConfig({
  base: '/qidi-campus/',
  publicDir: false,
  resolve: {
    alias: [{ find: /^\.\/theme$/, replacement: resolve('src/demo/theme.ts') }],
  },
  plugins: [
    vue(),
    {
      name: 'public-pages',
      apply: 'build',
      writeBundle(options) {
        const output = options.dir || outDir
        renameSync(resolve(output, 'site.html'), resolve(output, 'index.html'))
        for (const name of ['qidi-tour.mp4', 'social.png'])
          copyFileSync(resolve('..', 'docs', name), resolve(output, name))
        for (const name of files) copyFileSync(resolve('public', name), resolve(output, name))
        for (const name of ['LICENSE', 'NOTICE.md'])
          copyFileSync(resolve('..', name), resolve(output, name))
      },
    },
  ],
  build: {
    outDir,
    emptyOutDir: true,
    rollupOptions: {
      input: ['site.html', 'demo.html'],
      output: {
        manualChunks(id) {
          if (id.includes('/three/build/three.core.js')) return 'three-core'
          if (id.includes('/three/build/three.module.js')) return 'three-renderer'
        },
      },
    },
  },
})
