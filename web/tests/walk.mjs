// Run only against a disposable six-site demo. Provisions two real parcels for the student.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.ok(origin.port && origin.port !== '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
async function request(page, path, data) {
  const r = await page.request.fetch(origin.origin + '/api' + path, { method: data ? 'POST' : 'GET', data })
  assert.ok(r.ok(), path + ' ' + r.status())
  return r.json()
}
const errors = []
async function login(username) {
  const p = await browser.newPage({
    viewport: { width: 1360, height: 935 },
    locale: 'zh-CN',
    reducedMotion: 'reduce',
  })
  p.setDefaultTimeout(12000)
  p.on('pageerror', (e) => errors.push(e.message))
  assert.equal((await request(p, '/session')).demo, true)
  await request(p, '/session', { username, password: username + '123' })
  return p
}
try {
  const a = await login('admin')
  const s = await login('student')
  const tracking = 'WK' + Date.now()
  for (const site of [2, 3]) {
    const receipt = await request(a, '/network', {
      action: 'manifest',
      site,
      items: [{ username: 'student', carrier: '顺丰速运', tracking: tracking + site, size: 'S' }],
    })
    await request(a, '/network', { action: 'receive', id: receipt.id })
  }
  const parcels = await request(s, '/parcels')
  const pending = parcels.filter((p) => p.status === 'stored' && !p.blocked && !p.service)
  const ownSites = new Set(pending.map((p) => p.siteId))
  assert.ok(ownSites.size >= 2)
  const visible = await request(s, '/branches')
  assert.ok(visible.length >= 6 && visible.length <= 12)
  await s.goto(origin.origin + '/#walk')
  const page = s.locator('.walk')
  const click = (name) => page.getByRole('button', { name, exact: true }).click()
  await page.locator('.leg').first().waitFor()
  assert.equal(await page.locator('.leg').count(), ownSites.size)
  assert.ok((await page.locator('.summary').innerText()).includes(pending.length + ' 件待取'))
  assert.equal(await page.getByLabel('步行起点').inputValue(), '同大公寓3栋')
  assert.equal((await page.innerText()).includes(tracking), false)
  await click('全选')
  await click('返回起点')
  assert.equal(await page.locator('.leg').count(), visible.length + 1)
  await click('选站顺序')
  await click('最短路线')
  await click('查看第 2 段路线')
  await page.locator('.segment-summary').waitFor()
  await click('全程')
  await page.getByLabel('步行起点').selectOption('图书馆')
  await click('设为我的宿舍')
  await click('单程')
  if (process.env.QIDI_SHOTS) {
    await s.evaluate(() => window.scrollTo(0, 0))
    await s.screenshot({ path: '../target/qidi-studio/walk.png', fullPage: true })
  }
  await s.emulateMedia({ colorScheme: 'dark' })
  for (const width of [915, 390, 320]) {
    await s.setViewportSize({ width, height: 844 })
    await s.waitForTimeout(180)
    assert.ok(
      await s.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
      'overflow at ' + width,
    )
    assert.equal(await page.locator('.pin').count(), visible.length + 1)
  }
  await click('清空')
  await page.locator('.empty-route').waitFor()
  await click('我的待取')
  const site = visible.find((b) => b.id === 2)
  await page.locator('.leg').filter({ hasText: site.name }).locator('.details button').click()
  await s.getByLabel('选择取件站点').waitFor()
  assert.equal(await s.getByLabel('选择取件站点').inputValue(), '2')
  assert.deepEqual(errors, [])
  console.log(
    'PASS student parcel grouping, pickup route, private details, mobile layout and branch booking link',
  )
} finally {
  await browser.close()
}
