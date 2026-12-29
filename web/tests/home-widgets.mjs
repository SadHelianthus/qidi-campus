// Uses one fresh browser context with a disposable demo service. No business writes.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'

const server = new URL(process.env.QIDI_URL)
assert.equal(server.hostname, '127.0.0.1')
assert.ok(server.port && server.port !== '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const page = await browser.newPage({
  viewport: { width: 1440, height: 960 },
  colorScheme: 'light',
  reducedMotion: 'reduce',
})
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
page.setDefaultTimeout(15000)
const widgets = page.locator('[data-widget]')
const button = (name) => page.getByRole('button', { name, exact: true })
const saved = () =>
  widgets.evaluateAll((tiles) => tiles.map((t) => [t.dataset.widget, Number(t.dataset.size)]))
async function resize(width) {
  await page.setViewportSize({ width, height: 840 })
  await page.waitForTimeout(170)
  assert.deepEqual(
    await page.evaluate(() => {
      const bad = []
      if (document.documentElement.scrollWidth > innerWidth) bad.push('page')
      for (const node of document.querySelectorAll(
        '.metrics,.metric,.metric-title,.hero h1,.actions,.edit-row,.portal,.dashboard .card-header',
      )) {
        if (node.scrollWidth > node.clientWidth + 2)
          bad.push([node.className, node.scrollWidth, node.clientWidth])
      }
      return bad
    }),
    [],
    width + 'px',
  )
}
try {
  await page.clock.setFixedTime(new Date('2026-11-22T22:10:00Z'))
  await page.goto(server.origin)
  await page.locator('.hero[data-phase=dawn] .panorama.active').waitFor()
  assert.match(await page.locator('.hero h1').innerText(), /早上好/)
  await page.clock.setFixedTime(new Date('2026-11-23T11:30:00Z'))
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
  await page.locator('.hero[data-phase=night]').waitFor()
  assert.match(await page.locator('.hero h1').innerText(), /晚上好/)
  const initial = await saved()
  assert.equal(initial.length, 8)
  await button('编辑组件').click()
  await page.locator('.metrics').scrollIntoViewIfNeeded()
  await widgets.first().locator('.grip').dragTo(widgets.nth(2))
  assert.deepEqual((await saved())[2], initial[0])
  await widgets.nth(2).locator('.grip').press('ArrowLeft')
  assert.deepEqual((await saved())[1], initial[0])
  await widgets.first().locator('.size').click()
  await widgets.nth(2).locator('.size').click()
  await widgets.nth(2).locator('.size').click()
  const changed = await saved()
  assert.equal(changed[0][1], 1)
  assert.equal(changed[2][1], 2)
  await button('完成').click()
  await page.reload()
  await widgets.nth(7).waitFor()
  assert.deepEqual(await saved(), changed)
  await button('编辑组件').click()
  for (const width of [320, 360, 390, 495, 560, 674, 768, 810, 811, 865, 980, 1145, 1440])
    await resize(width)
  await button('重置').click()
  assert.deepEqual(await saved(), initial)
  await button('取消').click()
  assert.deepEqual(await saved(), changed)
  await button('编辑组件').click()
  await button('重置').click()
  await button('完成').click()
  await page.reload()
  await widgets.nth(7).waitFor()
  assert.deepEqual(await saved(), initial)
  await page.evaluate(() => scrollTo(0, 0))
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await button('暂停校园动画').click()
  await button('继续校园动画').click()
  await page.locator('.panorama canvas').dispatchEvent('webglcontextlost')
  await page.locator('.panorama:not(.active)').waitFor()
  await button('探索三维校园').click()
  await page.waitForURL('**/#campus')
  assert.deepEqual(errors, [])
  console.log(
    'PASS Beijing lighting and greeting, 8 desktop widgets, pointer + keyboard, 3 sizes, persistence, cancel, reset, 13 widths and static campus fallback',
  )
} finally {
  await browser.close()
}
