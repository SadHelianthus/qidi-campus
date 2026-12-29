import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const station = new URL(process.env.QIDI_URL)
assert.equal(station.hostname, '127.0.0.1')
assert.notEqual(station.port, '8787', '请使用独立测试库')
const url = station.origin
const b = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const page = await b.newPage({ reducedMotion: 'reduce' })
let errors = [],
  count = 0
page.on('pageerror', (e) => errors.push(e.message))
page.on('response', (r) => {
  if (r.status() >= 400) errors.push([r.status(), r.url()])
})
const btn = (name) => page.getByRole('button', { name, exact: true })
page.setDefaultTimeout(8000)
try {
  await page.goto(url)
  await page.locator('.hero').waitFor()
  for (const theme of ['light', 'dark']) {
    await page.emulateMedia({ colorScheme: theme })
    if (theme === 'dark') {
      await btn('切换外观').click()
      await btn('紧凑').click()
      await btn('完成').click()
    }
    for (const key of [
      'home',
      'campus',
      'command',
      'mapedit',
      'lab',
      'team',
      'insights',
      'system',
      'network',
      'parcels',
      'orders',
      'profile',
      'stats',
      'users',
      'audit',
      'issues',
      'notices',
      'ocr',
      'queue',
      'intake',
      'messages',
      'assistant',
      'warehouse',
      'board',
    ]) {
      await page.goto(url + '/#' + key)
      await page.waitForFunction(
        (key) =>
          document.querySelector('[data-view=' + key + '] .content')?.innerText.length > 0 &&
          !document.querySelector('.skeleton,.loading-panel'),
        key,
      )
      await page.waitForTimeout(key === 'warehouse' ? 500 : 230)
      for (const width of [320, 360, 390, 630, 768, 980, 1024, 1280, 1440]) {
        await page.setViewportSize({ width, height: width >= 1024 ? 800 : 844 })
        await page.waitForTimeout(50)
        const result = await page.evaluate(() => {
          const root = document.documentElement
          const bad = []
          if (root.scrollWidth > innerWidth) bad.push(['overflow', root.scrollWidth])
          const title = document.querySelector('.hero h1')
          if (title && title.scrollWidth > title.clientWidth + 1)
            bad.push(['greeting', title.scrollWidth, title.clientWidth])
          for (const element of document.querySelectorAll(
            '.hero .btn,.metric,.dock button,.card-header,.page-heading,.parcels .controls,.topbar,.metric-title,.shortcuts,.toolbar,.ticket,.order-search,.assistant header',
          )) {
            if (element.getBoundingClientRect().width && element.scrollWidth > element.clientWidth + 2)
              bad.push([element.className, element.scrollWidth, element.clientWidth])
          }
          return bad
        })
        count++
        if (result.length) errors.push([theme, key, width, result])
      }
    }
  }
  assert.deepEqual(errors, [])
  console.log('PASS', count, 'page, viewport and appearance combinations')
} finally {
  await b.close()
}
