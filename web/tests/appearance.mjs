// Use a fresh browser context and a disposable station. No viewport or theme preference is changed outside this test.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { mkdir } from 'node:fs/promises'
const base = new URL(process.env.QIDI_URL)
assert.equal(base.hostname, '127.0.0.1')
assert.notEqual(base.port, '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const page = await browser.newPage({
  viewport: { width: 1440, height: 960 },
  colorScheme: 'light',
  reducedMotion: 'reduce',
})
const errors = []
page.on('pageerror', (err) => errors.push(err.message))
page.on('response', (res) => {
  if (res.status() >= 400) errors.push([res.status(), res.url()])
})
page.setDefaultTimeout(11000)
const button = (name) => page.getByRole('button', { name, exact: true })
async function imageLoaded(selector) {
  await page.locator(selector).waitFor()
  await page.locator(selector).evaluate((img) => img.decode())
}
async function viewport(width, height = 844) {
  await page.setViewportSize({ width, height })
  await page.waitForTimeout(160)
  assert.equal(
    await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),
    0,
    'overflow at ' + width,
  )
}
async function shot(name, fullPage = false) {
  if (!process.env.QIDI_SHOTS) return
  await mkdir('../target/design', { recursive: true })
  await page.waitForTimeout(400)
  await page.screenshot({ path: '../target/design/' + name + '.png', fullPage })
}
try {
  await page.goto(base.href)
  await imageLoaded('.hero img')
  assert.match(await page.locator('.hero img').getAttribute('src'), /collection-[\w-]+\.png/)
  assert.doesNotMatch(await page.locator('.hero img').getAttribute('src'), /collection-night/)
  await page.locator('.chart svg').waitFor()
  await shot('dashboard', true)
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.waitForFunction(() => document.querySelector('.hero img')?.src.includes('collection-night'))
  await imageLoaded('.hero img')
  await shot('dashboard-night', true)
  await page.emulateMedia({ colorScheme: 'light' })
  await button('切换到柱状图').click()
  await page.getByLabel('统计时段').selectOption('14')
  await page.locator('.carriers').getByText('近 14 天').waitFor()
  await page.locator('.chart[aria-label$=柱状图] svg').waitFor()
  const company = page.locator('.distribution li button').first()
  await company.click()
  assert.equal(await company.getAttribute('aria-pressed'), 'true')
  assert.equal(
    await page.locator('.ring > div > span').innerText(),
    await company.locator('span').innerText(),
  )
  const count = (await company.getAttribute('aria-label')).match(/(\d+) 件/)[1]
  assert.equal((await page.locator('.ring strong').innerText()).replaceAll(',', ''), count)
  await page.mouse.move(0, 0)
  await shot('chart-bars', true)
  await company.click()
  await page.reload()
  await button('切换到折线图').click()
  await button('取件量').click()
  await button('入库量').click()
  assert.equal(await button('取件量').getAttribute('aria-pressed'), 'true')
  await button('入库量').click()
  await button('切换外观').click()
  await shot('appearance')
  await button('侧栏').click()
  await button('墨青').click()
  assert.equal(await page.locator('html').getAttribute('data-sidebar'), 'ink')
  await button('跟随主题').click()
  await button('紧凑').click()
  const rows = page.locator('dialog .sections .item')
  await rows.first().dragTo(rows.last())
  assert.match(await rows.last().innerText(), /今日概览/)
  await button('上移今日概览').click()
  await button('完成').click()
  await page.reload()
  await page.locator('.dashboard .metrics').waitFor()
  const root = page.locator('html')
  assert.equal(await root.getAttribute('data-sidebar'), 'paper')
  assert.equal(await root.getAttribute('data-density'), 'compact')
  assert.equal(await page.locator('.dashboard > .duo + .metrics').count(), 1)
  await button('折叠侧栏').click()
  await button('展开侧栏').click()
  await shot('compact')
  await viewport(320)
  await button('展开菜单').click()
  await page.locator('dialog.directory[open]').waitFor()
  await button('关闭菜单').click()
  await button('切换外观').click()
  await button('恢复默认').click()
  await button('完成').click()
  assert.equal(await root.getAttribute('data-sidebar'), 'paper')
  assert.equal(await root.getAttribute('data-density'), 'regular')
  assert.equal(await page.locator('.dashboard > .hero + .metrics').count(), 1)
  await viewport(1440, 960)
  await page.locator('.primary-nav').waitFor()
  await button('更多功能').click()
  await page.locator('dialog.directory[open]').waitFor()
  await shot('directory')
  await page.keyboard.press('Escape')
  await page.locator('dialog.directory').waitFor({ state: 'detached' })
  await button('更多功能').click()
  await button('使用帮助').click()
  await page.getByRole('heading', { name: '使用帮助' }).waitFor()
  await page.keyboard.press('Escape')
  await button('账户菜单').click()
  await page.mouse.click(25, 240)
  await page.locator('.account-menu').waitFor({ state: 'detached' })
  for (const width of [1280, 1024, 980, 768, 630, 430, 390, 360, 320]) {
    await viewport(width)
    const items = await page.locator('.hero .actions button').all()
    for (const item of items) {
      const rect = await item.boundingBox()
      assert.ok(rect.x >= 0 && rect.x + rect.width <= width)
    }
  }
  await viewport(390)
  await shot('mobile-home')
  await viewport(1440, 960)
  await button('包裹管理').click()
  await page.locator('.find-shelf').first().waitFor()
  await shot('parcel-list')
  await page.locator('.find-shelf').first().click()
  await page.locator('.stage canvas').waitFor()
  await page.locator('.inventory .found').waitFor()
  await button('账户菜单').click()
  await button('切换为学生').click()
  await page.locator('.tickets').waitFor()
  await viewport(390)
  await shot('mobile-student')
  await page.emulateMedia({ colorScheme: 'dark' })
  await shot('mobile-student-dark')
  await page.locator('.ticket:not(.blocked)').first().click()
  await imageLoaded('.pass img')
  const smallCode = await page.locator('.pass img').getAttribute('src')
  await button('放大二维码').click()
  await imageLoaded('.full-code img')
  assert.equal(await page.locator('.full-code img').getAttribute('src'), smallCode)
  await page.keyboard.press('Escape')
  await page.locator('.full-code').waitFor({ state: 'detached' })
  await page.locator('.pass img').waitFor()
  await page.keyboard.press('Escape')
  await page.locator('dialog').waitFor({ state: 'detached' })
  await button('账户菜单').click()
  await button('退出登录').click()
  await imageLoaded('.campus picture img')
  for (const width of [320, 360, 390, 430, 630, 768, 980]) {
    await viewport(width)
    const switcher = await button('切换到 3D 场景').boundingBox()
    assert.ok(switcher.x + switcher.width <= width)
  }
  await viewport(390)
  await shot('login-mobile')
  await viewport(1440, 960)
  await page.emulateMedia({ colorScheme: 'light' })
  await imageLoaded('.campus picture img')
  await shot('signin')
  await button('切换到 3D 场景').click()
  await page.locator('.welcome-scene canvas').waitFor()
  await shot('signin-3d')
  await button('切换到产品图').click()
  await imageLoaded('.campus picture img')
  assert.deepEqual(errors, [])
  console.log(
    'PASS day/night artwork, top and side navigation, menu and help, trend modes, carrier selection, drag and keyboard layout, saved theme and density, responsive layout, shelf navigation, student tickets, QR zoom, login scenes',
  )
} catch (e) {
  console.error(errors, (await page.locator('body').innerText()).slice(0, 240))
  throw e
} finally {
  await browser.close()
}
