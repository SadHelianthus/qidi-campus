// No GPS, account edits or campus edits. Exercise a disposable local demo in a clean browser.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
import { geoFit, nearestStreet, dormitories } from '../src/campusExplore.ts'
import data from '../src/hbeu.json' with { type: 'json' }
const { origin, port, hostname } = new URL(process.env.QIDI_URL)
assert.equal(hostname, '127.0.0.1')
assert.ok(port && port !== '8787')
assert.ok(dormitories.some((d) => d.name === '同大公寓3栋'))
assert.deepEqual(
  nearestStreet(
    [4, -5],
    [
      [
        [0, 0],
        [9, 0],
      ],
    ],
  ),
  { closest: [4, 0], distance: 5 },
)
const coords = [
  { id: 0, lng: 110, lat: 30 },
  { id: 4, lng: 109.995, lat: 29.9983 },
]
assert.equal(geoFit([coords[0], coords[0]]), undefined)
const fit = geoFit(coords)
assert.ok(fit)
for (const s of coords) {
  const [lng, lat] = fit.transform(data.landmarks[s.id].point)
  assert.ok(Math.abs(lng - s.lng) < 1e-8 && Math.abs(lat - s.lat) < 1e-8)
}
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
try {
  const page = await browser.newPage({
    viewport: { width: 1390, height: 920 },
    reducedMotion: 'reduce',
    locale: 'zh-CN',
  })
  const errors = []
  page.setDefaultTimeout(16000)
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('console', (e) => {
    if (e.type() === 'error') errors.push(e.text().slice(0, 1200))
  })
  const click = (name) => page.getByRole('button', { name, exact: true }).click()
  async function shot(name) {
    if (process.env.QIDI_SHOTS) {
      await page.waitForTimeout(600)
      await page.screenshot({ path: '../target/atlas6/' + name + '.png' })
    }
  }
  async function search(text) {
    await click('搜索地点')
    const search = page.getByRole('searchbox')
    await search.fill(text)
    await search.press('Enter')
  }
  await page.goto(origin + '/#campus')
  await page.locator('.callout').first().waitFor()
  await shot('overview')
  await search('同大3')
  await page.getByAltText('同大公寓3栋模型预览').waitFor()
  await page.locator('.place-info h2').filter({ hasText: '同大公寓3栋' }).waitFor()
  await shot('dorm')
  await click('搜索地点')
  await click('性能')
  await page.getByText('几何体').waitFor()
  await click('校准')
  const save = page.getByRole('button', { name: '保存校准' })
  assert.equal(await save.isDisabled(), true)
  for (const [i, c] of coords.entries()) {
    await page.getByLabel('经度 ' + (i + 1)).fill(String(c.lng))
    await page.getByLabel('纬度 ' + (i + 1)).fill(String(c.lat))
  }
  await save.click()
  await page.locator('.place-info .gps').waitFor()
  await search('图书馆')
  await page.getByAltText('图书馆模型预览').waitFor()
  await shot('lib')
  await page.locator('.picture input').setInputFiles('public/app-192.png')
  await page.getByAltText('图书馆本机照片').waitFor()
  await click('移除本机照片')
  await page.getByAltText('图书馆模型预览').waitFor()
  for (const mode of ['步行漫游', '自由飞行', '建筑环绕']) {
    await click('校园漫游')
    await click(mode)
    await page.locator('.pilot').waitFor()
    await page.keyboard.down('w')
    await page.waitForTimeout(240)
    await page.keyboard.up('w')
    await click('回到起点')
    await shot(mode)
    await page.keyboard.press('Escape')
    await page.locator('.pilot').waitFor({ state: 'hidden' })
  }
  await search('菜鸟')
  await page.locator('.right-panel .gps').waitFor()
  await click('恢复全景')
  await page.setViewportSize({ width: 390, height: 844 })
  await page.locator('.atlas.compact').waitFor()
  await click('搜索地点')
  await shot('search')
  await click('校准')
  await click('清除校准')
  await search('图书馆')
  await page.getByAltText('图书馆模型预览').waitFor()
  await shot('mobile')
  await click('从这里漫游')
  await click('自由飞行')
  await click('上升')
  await shot('mobile-fly')
  await click('退出漫游')
  await click('关闭详情')
  await click('恢复全景')
  await click('驿站分布')
  for (const width of [320, 390, 590, 755, 1051, 1170, 1440]) {
    await page.setViewportSize({ width, height: 850 })
    await page.waitForTimeout(250)
    assert.ok(
      await page.evaluate(() => {
        const camera = document.querySelector('.camera').getBoundingClientRect()
        const bar = document.querySelector('.lightbar').getBoundingClientRect()
        return (
          camera.right <= innerWidth &&
          camera.left >= 0 &&
          (camera.bottom <= bar.top || camera.left >= bar.right)
        )
      }),
      'camera layout ' + width,
    )
  }
  assert.deepEqual(errors, [])
  console.log(
    'PASS campus search, dorm / site focus, local landmark photos, calibration, monitoring, three camera modes and compact layouts',
  )
} finally {
  await browser.close()
}
