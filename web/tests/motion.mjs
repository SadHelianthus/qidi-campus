// Run after building, using the disposable demo server in scripts/test.sh.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const base = new URL(process.env.QIDI_URL)
assert.equal(base.hostname, '127.0.0.1')
assert.notEqual(base.port, '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const p = await browser.newPage({
  viewport: { width: 1366, height: 850 },
  reducedMotion: 'no-preference',
  colorScheme: 'light',
})
p.setDefaultTimeout(9000)
const errors = []
p.on('pageerror', (e) => errors.push(e.message))
p.on('response', (r) => {
  if (r.status() >= 400) errors.push(r.url())
})
const button = (name) => p.getByRole('button', { name, exact: true })
const click = (name) => button(name).click()
const ready = () => p.locator('.art.ready').waitFor()
const phase = async (time, weather) =>
  p.locator('.map[data-phase=' + time + '][data-weather=' + weather + ']').waitFor()
const art = async () => {
  await p.waitForTimeout(850)
  return p.locator('.art').screenshot()
}
try {
  await p.goto(base.href)
  await ready()
  const initial = await art()
  const bounds = await p.locator('.art').boundingBox()
  await p.mouse.move(bounds.x + bounds.width * 0.78, bounds.y + bounds.height * 0.38)
  const tilted = await art()
  assert.notDeepEqual(initial, tilted)
  // Keep the full scene visible. Element screenshots otherwise scroll it back into view.
  await p.evaluate((y) => scrollTo(0, y), Math.max(50, bounds.y - 70))
  await p.locator('.topbar.lifted').waitFor()
  assert.notDeepEqual(tilted, await art())
  assert.match(
    await p.locator('.topbar').evaluate((el) => getComputedStyle(el, '::before').backdropFilter),
    /blur/,
  )
  await click('切换外观')
  await click('减少动效')
  await click('完成')
  await p.reload()
  await p.locator('html[data-motion=reduce] .hero img').waitFor()
  assert.equal(await p.locator('.art.ready').count(), 0)
  await click('切换外观')
  await click('跟随系统设置')
  await click('完成')
  await ready()
  await p.emulateMedia({ reducedMotion: 'reduce' })
  await p.locator('html[data-motion=reduce] .art:not(.ready)').waitFor()
  await click('智能仓库')
  await p.locator('.stage canvas').waitFor()
  await click('场景环境')
  await click('黄昏')
  await click('飘雪')
  await click('完成')
  await phase('dusk', 'snow')
  await p.reload()
  await phase('dusk', 'snow')
  await p.emulateMedia({ reducedMotion: 'no-preference' })
  await click('场景环境')
  await click('夜晚')
  await click('雨天')
  await click('完成')
  await phase('night', 'rain')
  await p.locator('.map .rain .precipitation').waitFor()
  await click('平面')
  assert.equal(await p.locator('.map .campus-sky').count(), 0)
  await click('3D')
  await click('预约叫号')
  await p.locator('.ticker .night.rain').waitFor()
  await click('场景环境')
  await click('恢复默认')
  await click('完成')
  await p.locator('.ticker .clear').waitFor()
  for (const width of [320, 390, 768]) {
    await p.setViewportSize({ width, height: 790 })
    await click('场景环境')
    const panel = p.getByRole('dialog')
    assert.equal(await panel.evaluate((el) => el.scrollWidth <= el.clientWidth + 1), true)
    await click('完成')
  }
  await p.goto(base.href + '#home')
  await ready()
  await p.locator('.art canvas').evaluate((canvas) => canvas.dispatchEvent(new Event('webglcontextlost')))
  await p.locator('.art:not(.ready) img').evaluate((img) => img.decode())
  assert.deepEqual(errors, [])
  console.log(
    'PASS 3D parallax, floating navigation, motion preference, weather, lighting, responsive controls and poster fallback',
  )
} finally {
  await browser.close()
}
