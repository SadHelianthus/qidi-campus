import model from '../src/hbeu.json' with { type: 'json' }
const junction = model.roads[19][0]
// Run only on a fresh disposable database. Exercise different sessions against one live map.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
const { hostname, port, origin } = new URL(process.env.QIDI_URL)
assert.equal(hostname, '127.0.0.1')
assert.ok(port && port !== '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const errors = []
const btn = (p, name) => p.getByRole('button', { name, exact: true })
async function open(hash, student = false) {
  const p = await browser.newPage({
    viewport: { width: 1440, height: 960 },
    reducedMotion: 'reduce',
    locale: 'zh-CN',
  })
  p.setDefaultTimeout(15000)
  p.on('pageerror', (e) => errors.push(e.message))
  if (student)
    assert.ok(
      (
        await p.request.post(origin + '/api/session', {
          data: { username: 'student', password: 'student123' },
        })
      ).ok(),
    )
  await p.goto(origin + '/#' + hash)
  if (hash === 'mapedit') await p.locator('.entries button').last().waitFor()
  return p
}
async function project(page, x, y) {
  return page.locator('svg.plan').evaluate(
    (el, [x, y]) => {
      const p = new DOMPoint(x, y).matrixTransform(el.getScreenCTM())
      return [p.x, p.y]
    },
    [x, y],
  )
}
async function publish(page, expected = 200) {
  const promise = page.waitForResponse(
    (r) => r.url().endsWith('/api/campus-map') && r.request().method() === 'PATCH',
  )
  await btn(page, '发布地图').click()
  const r = await promise
  assert.equal(r.status(), expected, await r.text())
  return r.json()
}
try {
  const page = await open('mapedit')
  const initial = await (await page.request.get(origin + '/api/campus-map')).json()
  assert.deepEqual(initial, { rev: 0, closed: [], buildings: [], roads: [], pins: [] })
  const other = await open('mapedit')
  const walk = await open('walk', true)
  const start = walk.getByLabel('步行起点')
  await start.waitFor()
  const command = await open('command')
  const badge = btn(command, '查看东苑驿站')
  await badge.waitFor()
  const before = await badge.boundingBox()
  const pin = await page.locator('svg.plan g.pin').first().boundingBox()
  await page.mouse.move(pin.x + pin.width / 2, pin.y + pin.height / 2)
  await page.mouse.down()
  await page.mouse.move(...(await project(page, ...junction)), { steps: 6 })
  await page.mouse.up()
  await btn(page, '道路').click()
  for (const point of [model.roads[0][0], model.roads[0][2]])
    await page.mouse.click(...(await project(page, ...point)))
  await page.getByText('新增 1 条 · 停用 0 条').waitFor()
  await btn(page, '建筑').click()
  await page.mouse.click(...(await project(page, -30, 98)))
  await page.getByLabel('名称', { exact: true }).fill('联调教学楼')
  await page.getByLabel('名称', { exact: true }).blur()
  await btn(page, '撤销').click()
  await btn(page, '重做').click()
  await page.getByLabel('选择建筑').selectOption({ label: '联调教学楼' })
  page.once('dialog', (d) => d.dismiss())
  await page.goto(origin + '/#home')
  await page.waitForURL('**/#mapedit')
  const saved = await publish(page)
  assert.deepEqual(saved.pins, [{ site: 1, point: junction }])
  assert.equal(saved.roads.length, 1)
  assert.equal(saved.buildings[0].name, '联调教学楼')
  await start.selectOption({ label: '联调教学楼' }, { timeout: 20000 })
  await walk.locator('.walk .leg').first().waitFor()
  await command.waitForFunction(
    (x) =>
      Math.abs(document.querySelector('[aria-label="查看东苑驿站"]').getBoundingClientRect().left - x) > 30,
    before.x,
    { timeout: 20000 },
  )
  console.log(
    'PASS drag, new road, building, undo, route guard and live synchronization to student and command center',
  )
  await other.mouse.click(...(await project(other, ...model.roads[0][20])))
  await publish(other, 409)
  await btn(other, '建筑').click()
  other.once('dialog', (d) => d.accept())
  await btn(other, '重新载入').click()
  await other.getByText('已同步 · V1').waitFor()
  await other.close()
  await btn(command, '正北俯视').click()
  await btn(command, '恢复全景').click()
  await btn(command, '全屏展示').click()
  await btn(command, '退出全屏').click()
  await command.getByRole('button', { name: /全校 AI 简报/ }).click()
  await command.locator('.ops .rank').nth(5).waitFor()
  console.log('PASS recoverable editor conflict, dashboard controls and direct AI brief')
  await page.locator('.editor header .link').click()
  await page.locator('.campus .callout:visible').first().waitFor()
  await btn(page, '地图图层').click()
  for (const name of ['黄昏', '运营热力', '雨天', '夜晚', '飘雪']) {
    const toggle = btn(page, name)
    await toggle.click()
    assert.equal(await toggle.getAttribute('aria-pressed'), 'true')
  }
  await btn(page, '校园地标').click()
  const landmark = btn(page, '联调教学楼')
  await landmark.click()
  assert.equal(await landmark.getAttribute('aria-pressed'), 'true')
  const reset = await open('mapedit')
  reset.once('dialog', (d) => d.accept())
  await btn(reset, '恢复默认布局').click()
  const restored = await publish(reset)
  assert.deepEqual(restored, { ...initial, rev: 2 })
  await walk.waitForFunction(
    () => !document.querySelector('[aria-label="步行起点"]').innerText.includes('联调教学楼'),
    undefined,
    { timeout: 20000 },
  )
  await landmark.waitFor({ state: 'detached', timeout: 20000 })
  assert.deepEqual(errors, [])
  console.log('PASS atmosphere, heat, custom landmark focus and reset in open sessions')
} finally {
  await browser.close()
}
