// No real accounts, no writes. Exercises full screen, focus and theme persistence.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const { origin, port, hostname } = new URL(process.env.QIDI_URL)
assert.equal(hostname, '127.0.0.1')
assert.ok(port && port !== '8787')
const b = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
try {
  const p = await b.newPage({
    viewport: { width: 1440, height: 900 },
    colorScheme: 'light',
    reducedMotion: 'reduce',
    locale: 'zh-CN',
  })
  p.setDefaultTimeout(15000)
  const errors = [],
    writes = []
  p.on('pageerror', (e) => errors.push(e.message))
  const btn = (name) => p.getByRole('button', { name, exact: true }).click()
  const shot = async (name) => {
    if (process.env.QIDI_SHOTS) {
      await p.mouse.move(0, 0)
      await p.waitForTimeout(570)
      await p.screenshot({ path: '../target/qidi-studio/' + name + '.png' })
    }
  }
  await p.clock.setFixedTime(
    new Date(new Date(Date.now() + 28800000).toISOString().slice(0, 10) + 'T02:30:00Z'),
  )
  await p.goto(origin)
  await p.locator('.panorama.active').waitFor()
  await shot('home')
  await btn('切换外观')
  await btn('松石')
  await btn('暮色')
  await btn('专注')
  await btn('完成')
  await p.reload()
  await p.locator('html[data-studio=focus][data-palette=jade] .wallpaper.glow').waitFor()
  await btn('展开菜单')
  await p.keyboard.press('Escape')
  await btn('切换外观')
  await btn('极简')
  await btn('完成')
  await p.locator('.hero.plain').waitFor()
  await btn('切换外观')
  await btn('恢复默认')
  await btn('完成')
  await btn('编辑组件')
  await btn('运营优先')
  await p.locator('.arrange').getByText('今日取件').click()
  await btn('完成')
  await p.reload()
  await p.locator('.panorama.active').waitFor()
  assert.equal(await p.locator('[data-widget]').count(), 7)
  await btn('编辑组件')
  await btn('重置')
  await btn('完成')
  p.on('request', (r) => {
    if (!['GET', 'HEAD'].includes(r.method())) writes.push(r.method() + ' ' + new URL(r.url()).pathname)
  })
  await btn('沉浸演示')
  const dialog = p.locator('dialog.tour-film')
  await dialog.locator('canvas').waitFor()
  await shot('tour')
  if (await p.evaluate(() => document.fullscreenEnabled)) {
    await btn('切换演示全屏')
    await p.waitForFunction(() => !!document.fullscreenElement)
    await btn('退出演示')
    await p.waitForFunction(() => !document.fullscreenElement)
    await btn('沉浸演示')
  }
  await btn('播放演示')
  await p.waitForFunction(() => document.querySelector('.chapters u').style.scale !== '0 1')
  await btn('暂停演示')
  await btn('下一幕')
  await btn('下一幕')
  await dialog.locator('.room-host canvas').waitFor()
  await shot('room')
  for (const item of ['入库', '通知', '步行', '核验', '联动', '分析']) {
    await btn('跳到' + item)
    await dialog.getByText(new RegExp('第 . 幕.*' + item)).waitFor()
    if (item === '步行') await dialog.locator('.walk-map').waitFor()
    if (item === '核验') await dialog.locator('.ticket-demo img').waitFor()
    if (item === '分析') await shot('analysis')
  }
  await p.setViewportSize({ width: 375, height: 812 })
  for (const item of ['分析', '入库', '步行', '核验', '通知', '联动']) {
    await btn('跳到' + item)
    assert.ok(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth), item + ' 溢出')
  }
  await shot('narrow')
  await btn('重新演示')
  await p.keyboard.press('Escape')
  await dialog.waitFor({ state: 'hidden' })
  await p.locator('.panorama.active').waitFor()
  assert.deepEqual(errors, [])
  assert.deepEqual(writes, [])
  console.log(
    'PASS workspace preferences, widget selection, 9 chapters, playback, mobile, no business writes',
  )
} finally {
  await b.close()
}
