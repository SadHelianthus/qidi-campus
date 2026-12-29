// This test provisions a synthetic account and receives a transfer. Use a fresh, disposable demo.
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { chromium } from 'playwright'

const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.notEqual(origin.port, '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const errors = []
async function visit(view) {
  const p = await browser.newPage({ viewport: { width: 1440, height: 950 }, reducedMotion: 'reduce' })
  p.setDefaultTimeout(13000)
  p.on('pageerror', (e) => errors.push(e.message))
  await p.goto(origin.origin + '/#' + view)
  return p
}
const click = (p, name) => p.getByRole('button', { name, exact: true }).click()
const checkSite = async (p, id) => {
  await p.waitForFunction((id) => document.querySelector('[aria-label=查看站点]')?.value === String(id), id)
}
try {
  const a = await visit('campus')
  const root = a.locator('.campus')
  const card = root.locator('.overview .grid button')
  const badges = root.locator('button.callout:visible')
  await card.nth(5).waitFor()
  await badges.nth(5).waitFor()
  assert.equal(await card.count(), 6)
  assert.equal(await root.locator('.grid [data-level=alert]').count(), 1)
  assert.match(await card.nth(5).innerText(), /容量预警/)
  for (const width of [1440, 980, 630, 390, 320, 1440]) {
    await a.setViewportSize({ width, height: 950 })
    await a.waitForTimeout(350)
    await badges.nth(5).waitFor()
    assert.ok(
      await badges.evaluateAll((nodes) => {
        const boxes = nodes.map((n) => n.getBoundingClientRect())
        return boxes.every(
          (b, i) =>
            b.left >= 0 &&
            b.right <= innerWidth &&
            boxes
              .slice(i + 1)
              .every((r) => r.right <= b.left || r.left >= b.right || r.bottom <= b.top || r.top >= b.bottom),
        )
      }),
      'overlapping badges at ' + width,
    )
    assert.equal(await a.evaluate(() => document.documentElement.scrollWidth > innerWidth), false)
  }
  await click(root, '配送路线')
  const jump = root.getByLabel('查看其他站点路线')
  await jump.selectOption({ index: 1 })
  await root.locator('.destination').waitFor()
  assert.equal(await jump.inputValue(), '')
  const first = await a.getByLabel('查看站点').inputValue()
  await jump.selectOption({ index: 1 })
  assert.notEqual(await a.getByLabel('查看站点').inputValue(), first)
  await click(root, '周边网点')
  assert.equal(await root.locator('.references button').count(), 7)
  assert.equal(await root.locator('.references button').filter({ hasText: '待核实' }).count(), 1)
  for (const item of await root.locator('.references button').all()) {
    await item.click()
    await root
      .locator('.marker.callout.chosen:visible')
      .filter({ hasText: (await item.innerText()).split('\n')[0] })
      .waitFor()
  }
  await click(root, '驿站分布')
  await card.nth(5).click()
  await checkSite(a, 6)
  await click(root, '进入仓库')
  await a.getByLabel('选择仓库站点').waitFor()
  assert.equal(await a.getByLabel('选择仓库站点').inputValue(), '6')
  await click(a, '在数字校园中查看本站')
  await checkSite(a, 6)
  await click(root, '选件调拨')
  await a.getByLabel('当前站点').waitFor()
  assert.equal(await a.getByLabel('当前站点').inputValue(), '6')
  await a.getByRole('button', { name: '调拨', exact: true }).first().waitFor()
  console.log('PASS six independent labels, seven reference points, scoped warehouse and stock links')
  await a.goto(origin.origin + '/#campus')
  for (const [index, label, site, from, detail] of [
    [1, '查看配送单', 2, 2, '同大公寓4栋'],
    [0, '查看调拨单', 3, 5, '菜鸟驿站'],
  ]) {
    await root.locator('.overview .actions button').nth(index).click()
    await checkSite(a, from)
    await root.locator('.destination').filter({ hasText: detail }).waitFor()
    await click(root, label)
    await a.getByLabel('当前站点').waitFor()
    assert.equal(await a.getByLabel('当前站点').inputValue(), String(site))
    await click(a, '地图查看')
    await root.locator('.destination').filter({ hasText: detail }).waitFor()
    await checkSite(a, site)
    await click(root, '驿站分布')
  }
  const other = await visit('users')
  await other.getByLabel('按角色筛选').selectOption('demo')
  await other.getByLabel('搜索用户').fill('hbeu3_manager')
  await click(other, '详情')
  await click(other, '设置演示密码')
  const password = randomUUID()
  await other.getByLabel('管理员当前密码').fill('admin123')
  await other.getByLabel('演示账号新密码').fill(password)
  await other.getByLabel('确认新密码').fill(password)
  await click(other, '确认设置')
  await other.locator('#demo-password').waitFor({ state: 'hidden' })
  const m = await browser.newPage({ reducedMotion: 'reduce' })
  const login = await m.request.post(origin.origin + '/api/session', {
    data: { username: 'hbeu3_manager', password },
  })
  assert.equal(login.status(), 200)
  await m.goto(origin.origin + '/#campus')
  await m.locator('.overview .grid button').waitFor()
  assert.equal(await m.locator('.overview .grid button').count(), 1)
  assert.match(await m.locator('.overview .grid button').innerText(), /菜鸟驿站/)
  assert.equal(await m.getByLabel('查看站点').count(), 0)
  await m.locator('.overview .actions button').first().click()
  await click(m, '查看调拨单')
  await click(m, '接收入库')
  const modal = m.getByRole('dialog')
  await click(modal, '确认')
  await a.waitForFunction(
    () => document.querySelector('.overview .actions strong')?.textContent === '0',
    null,
    { timeout: 21000 },
  )
  assert.match(await card.nth(2).innerText(), /56 \/ 90/)
  assert.match(await card.nth(4).innerText(), /18 \/ 54/)
  assert.deepEqual(errors, [])
  console.log(
    'PASS round trips for grouped routes, password provisioning, station isolation, receipt and live dashboard',
  )
} finally {
  await browser.close()
}
