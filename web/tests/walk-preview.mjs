// Local, read-only after login. Run against a disposable demo database.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { cardinal, directions } from '../src/walkDirections.ts'

assert.deepEqual([0, 90, 180, -90].map(cardinal), ['北', '东', '南', '西'])
const turns = directions([
  {
    points: [
      [0, 0],
      [0, -2],
      [0, -4],
      [4, -4],
      [4, -8],
      [4, -4],
    ],
  },
  { points: [[4, -4]] },
])
assert.deepEqual(
  turns.map((t) => t.action),
  ['straight', 'right', 'left', 'back', 'arrive', 'arrive'],
)
assert.deepEqual(
  turns.map((t) => t.before),
  [0, 4, 8, 12, 16, 16],
)

const url = new URL(process.env.QIDI_URL)
assert.equal(url.hostname, '127.0.0.1')
assert.ok(url.port && url.port !== '8787')
const browser = await chromium.launch()
try {
  const page = await browser.newPage({
    viewport: { width: 390, height: 844 },
    reducedMotion: 'reduce',
    hasTouch: true,
    locale: 'zh-CN',
  })
  page.setDefaultTimeout(12000)
  const errors = []
  page.on('pageerror', (e) => errors.push(e.message))
  const login = await page.request.post(url.origin + '/api/session', {
    data: { username: 'student', password: 'student123' },
  })
  assert.ok(login.ok())
  await page.goto(url.origin + '/#walk')
  const root = page.locator('.walk')
  const button = (name) => root.getByRole('button', { name, exact: true })
  await root.locator('.leg').first().waitFor()
  await root.locator('.pin').nth(1).waitFor()
  const grip = button('调整行程卡片高度')
  const { x, y, width, height } = await grip.boundingBox()
  await page.mouse.move(x + width / 2, y + height / 2)
  await page.mouse.down()
  await page.mouse.move(x + width / 2, y - 89, { steps: 6 })
  await page.mouse.up()
  assert.equal(await grip.getAttribute('aria-expanded'), 'true')
  await button('收起行程').tap()
  await button('展开行程').tap()
  const box = () => root.locator('.sheet').first().getAttribute('viewBox')
  // The expanded drawer resizes the map. Wait until its ResizeObserver has
  // committed the new projection before recording the reference viewBox.
  await page.waitForFunction(() => {
    const sheet = document.querySelector('.walk-map .sheet')
    const { width, height } = sheet.getBoundingClientRect()
    const b = sheet.viewBox.baseVal
    return Math.abs(b.width / b.height - width / height) < 0.001
  })
  const home = await box()
  await button('放大路线').tap()
  assert.notEqual(await box(), home)
  await button('居中路线').tap()
  assert.equal(await box(), home)
  await button('路线预览').tap()
  await root.locator('.guidance').waitFor()
  assert.ok(await button('上一步').isDisabled())
  const first = await root.locator('.guidance h2').innerText()
  await button('下一步').tap()
  await button('上一步').tap()
  assert.equal(await root.locator('.guidance h2').innerText(), first)
  const count = Number(await root.locator('progress').getAttribute('max'))
  assert.ok(count >= 2)
  for (let i = 1; i < count; i++) await button('下一步').tap()
  assert.match(await root.locator('.guidance h2').innerText(), /^到达/)
  await button('完成预览').tap()
  await button('选择站点').tap()
  await button('全选').tap()
  await button('查看行程').tap()
  await root.locator('.pin').nth(6).waitFor()
  for (const [width, height] of [
    [320, 740],
    [667, 375],
    [844, 390],
    [1024, 745],
    [1440, 960],
  ]) {
    await page.setViewportSize({ width, height })
    await page.waitForTimeout(190)
    const issues = await root.evaluate((el) => {
      const panel = el.querySelector('.route-panel').getBoundingClientRect()
      const failures = []
      for (const target of el.querySelectorAll('.pin,.control button,.walk-title button,.summary button')) {
        const r = target.getBoundingClientRect()
        if (
          r.left < 0 ||
          r.top < 0 ||
          r.right > innerWidth ||
          r.bottom > innerHeight ||
          !target.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2))
        )
          failures.push(target.outerHTML.slice(0, 100))
      }
      if (panel.bottom > innerHeight + 1) failures.push('panel extends below viewport')
      return failures
    })
    assert.deepEqual(issues, [], width + 'px')
  }
  assert.deepEqual(errors, [])
  console.log(
    'PASS walking directions, step preview, gestures, map zoom, fit and controls in portrait, landscape and desktop',
  )
} finally {
  await browser.close()
}
