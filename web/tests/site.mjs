// Run the built GitHub Pages site without a Rust server. Any API call is a failure.
import assert from 'node:assert/strict'
import { resolve } from 'node:path'
import { preview } from 'vite'
import { chromium } from 'playwright'
const live = process.argv.includes('--live')
const server = live
  ? null
  : await preview({ configFile: resolve('vite.site.ts'), preview: { host: '127.0.0.1', port: 0 } })
const url = server?.resolvedUrls.local[0] || 'https://sadhelianthus.github.io/qidi-campus/'
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const errors = []
try {
  for (const width of [1350, 390]) {
    const p = await browser.newPage({
      viewport: { width, height: 850 },
      locale: 'zh-CN',
      reducedMotion: width > 500 ? 'no-preference' : 'reduce',
      colorScheme: width > 500 ? 'light' : 'dark',
    })
    p.setDefaultTimeout(live ? 35000 : 20000)
    p.on('pageerror', (e) => errors.push(e.message))
    p.on('response', (r) => {
      if (r.status() >= 400) errors.push(r.status() + ' ' + r.url())
    })
    p.on('request', (r) => {
      if (!r.url().startsWith(url) || r.url().includes('/api/')) errors.push(r.url())
    })
    const click = (name) => p.getByRole('button', { name, exact: true }).click()
    const follow = (name) => p.getByRole('link', { name, exact: true }).click()
    const fits = async () =>
      assert(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1))
    await p.goto(url)
    assert.match(await p.locator('h1').innerText(), /校园快递管理系统/)
    assert.equal(await p.locator('#flow li').count(), 4)
    assert.equal(
      await p.getByRole('link', { name: '在线体验', exact: true }).getAttribute('href'),
      './demo.html#tour',
    )
    await fits()
    await click('放大管理端 · 驿站工作台')
    const full = p.locator('dialog[open] img')
    await full.evaluate((el) => el.decode())
    await click('查看细节')
    assert(await full.evaluate((el) => el.clientWidth > innerWidth))
    await p.keyboard.press('Escape')
    if (width <= 500) await click('展开导航')
    await follow('角色与功能')
    await p.waitForURL('**/#explore')
    if (width <= 500)
      assert.equal(await p.getByRole('button', { name: '展开导航' }).getAttribute('aria-expanded'), 'false')
    await p.locator('.student .media img').evaluate((el) => el.decode())
    const result = p.locator('.results')
    assert.match(await result.innerText(), /分流后多入库 97 件/)
    const volume = p.getByLabel('两小时到件量')
    await volume.press('End')
    assert.equal(await volume.inputValue(), '700')
    assert.doesNotMatch(await result.innerText(), /分流后多入库 97 件/)
    await fits()
    await p.locator('#campus canvas').scrollIntoViewIfNeeded()
    await p.locator('canvas.shown').waitFor()
    const destination = p.getByLabel('选择取件驿站')
    const distance = p.locator('.distance')
    const initial = await distance.innerText()
    assert.match(initial, /米.*分钟/)
    assert.equal(await destination.locator('option').count(), 6)
    for (const value of ['2', '3', '4', '5', '6']) {
      await destination.selectOption(value)
      const text = await distance.innerText()
      assert.match(text, /米.*分钟/)
      assert.notEqual(text, initial)
    }
    await click('黄昏')
    await p.locator('[data-time=dusk]').waitFor()
    await fits()
    await follow('栖递 Qidi')
    await click('观看短片')
    const film = p.locator('dialog[open] video')
    await film.waitFor()
    if (await film.evaluate((el) => !!el.canPlayType('video/mp4; codecs="avc1.64001f"'))) {
      await p.waitForFunction(() => document.querySelector('video').currentTime > 0)
      assert.equal(Math.round(await film.evaluate((el) => el.duration)), 52)
    }
    await click('关闭预览')
    await follow('探索校园')
    await click('夜晚')
    await click('环绕')
    if (width > 500) await click('暂停环绕')
    else assert.equal(await p.getByLabel('暂停环绕').count(), 0)
    await fits()
    await follow('三维仓库')
    await p.locator('#rack-id').selectOption({ label: 'A01' })
    await click('A01 第 2 号位')
    await click('定位包裹')
    await fits()
    await follow('学生取件')
    const card = p.locator('.ticket b')
    const before = await card.innerText()
    await click('下一件')
    assert.notEqual(await card.innerText(), before)
    await click('往返')
    await fits()
    await follow('调度推演')
    await click('暴雨')
    await click('还原推演参数')
    assert.match(await p.locator('.compare').innerText(), /368/)
    await follow('沉浸演示')
    await click('跳到仓库')
    await p.locator('.room-host canvas').waitFor()
    await click('跳到入库')
    await p.locator('img[alt="虚构教学面单"]').evaluate((el) => el.decode())
    await click('退出演示')
    await p.locator('.compare').waitFor()
    await p.close()
    console.log('Passed public overview, tour and demo at', width)
  }
  assert.deepEqual(errors, [])
} finally {
  await browser.close()
  server?.httpServer.close()
}
