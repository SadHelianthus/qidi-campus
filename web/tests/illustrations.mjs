// Regenerate the static preview assets from this repository's own Three.js scenes.
// Only uses a temporary loopback Vite server; never loads an account or database.
import { chromium } from 'playwright'
import { createServer } from 'vite'
import { writeFile } from 'node:fs/promises'
const server = await createServer({
  configFile: false,
  server: { host: '127.0.0.1', port: 0 },
  plugins: [
    {
      name: 'preview',
      configureServer(s) {
        s.middlewares.use((req, res, next) => {
          if (req.url !== '/preview') {
            next()
            return
          }
          res.setHeader('Content-Type', 'text/html')
          res.end(
            '<!doctype html><meta charset=utf-8><style>body{margin:0;background:radial-gradient(ellipse,#ffffff,#deeaf6)}canvas{display:block}</style>',
          )
        })
      },
    },
  ],
})
await server.listen()
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
try {
  const p = await browser.newPage({ viewport: { width: 1620, height: 864 } })
  await p.goto(server.resolvedUrls.local[0] + 'preview')
  p.on('pageerror', (e) => console.log('Rendering error', e.message))
  const save = async (path, url) => writeFile(path, Buffer.from(url.split(',')[1], 'base64'))
  for (const dark of [false, true]) {
    const data = await p.evaluate(async (dark) => {
      const { parcelStudio } = await import('/src/parcelStudio.ts')
      const c = document.createElement('canvas')
      const scene = parcelStudio(c)
      scene.resize(900, 300)
      scene.draw(0, 0, 0, dark)
      const image = c.toDataURL()
      scene.dispose()
      return image
    }, dark)
    await save('src/art/collection' + (dark ? '-night' : '') + '.png', data)
  }
  for (const size of [192, 512]) {
    await save(
      'public/app-' + size + '.png',
      await p.evaluate(async (size) => {
        const c = document.createElement('canvas')
        c.width = c.height = size
        const ctx = c.getContext('2d')
        const g = ctx.createLinearGradient(0, 0, size, size)
        g.addColorStop(0, '#229dff')
        g.addColorStop(1, '#0647c9')
        ctx.fillStyle = g
        ctx.fillRect(0, 0, size, size)
        const svg = (await (await fetch('/mark.svg')).text()).replace('#161617', '#ffffff')
        const img = new Image()
        img.src = 'data:image/svg+xml,' + encodeURIComponent(svg)
        await img.decode()
        ctx.drawImage(img, 0.17 * size, 0.17 * size, 0.66 * size, 0.66 * size)
        return c.toDataURL()
      }, size),
    )
  }
  await p.evaluate(async () => {
    const { createCampus } = await import('/src/campusScene.ts')
    const c = document.createElement('canvas')
    c.style.cssText = 'width:100vw;height:100vh'
    document.body.append(c)
    const scene = await createCampus(
      c,
      new AbortController().signal,
      () => (document.body.dataset.ready = 'yes'),
      () => {},
    )
    scene.update({
      focus: 0,
      phase: 'day',
      timeOfDay: 650,
      quiet: true,
      night: false,
      animate: false,
      moving: false,
      road: [],
      transfer: false,
    })
  })
  await p.waitForSelector('body[data-ready=yes]')
  await p.waitForTimeout(850)
  const pic = await p.screenshot()
  const image = await p.evaluate(async (data) => {
    const img = new Image()
    img.src = 'data:image/png;base64,' + data
    await img.decode()
    const c = document.createElement('canvas')
    c.width = img.width
    c.height = img.height
    c.getContext('2d').drawImage(img, 0, 0)
    return c.toDataURL('image/webp', 0.93)
  }, pic.toString('base64'))
  await save('public/campus-view.webp', image)
} finally {
  await browser.close()
  await server.close()
}
