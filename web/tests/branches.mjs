// Run against a disposable local demo. This creates a branch, an employee and three parcels.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.notEqual(origin.port, '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const suffix = String(Date.now()).slice(-9)
const errors = []
async function request(p, path, method = 'GET', data, status = 200) {
  const r = await p.request.fetch(origin.origin + '/api' + path, { method, data })
  const body = await r.json()
  assert.equal(r.status(), status, method + ' ' + path + ' ' + JSON.stringify(body).slice(0, 250))
  return body
}
async function login(username, mobile = false) {
  const p = await browser.newPage({
    viewport: mobile ? { width: 390, height: 844 } : { width: 1420, height: 960 },
  })
  p.on('pageerror', (e) => errors.push(e.message))
  p.setDefaultTimeout(15000)
  assert.equal((await request(p, '/session')).demo, true)
  await request(p, '/session', 'POST', { username, password: username + '123' })
  return p
}
const click = (p, name) => p.getByRole('button', { name, exact: true }).click()
const visit = (p, page) => p.goto(origin.origin + '/#' + page)
async function layout(p, name) {
  assert.equal(
    await p.evaluate(() => document.documentElement.scrollWidth > innerWidth),
    false,
    name + ' overflows',
  )
  if (process.env.QIDI_SHOTS) {
    await p.locator('.toast').first().waitFor({ state: 'hidden' })
    await p.evaluate(() => window.scrollTo(0, 0))
    await p.screenshot({ path: '../target/branches/' + name + '.png', animations: 'disabled' })
  }
}
try {
  const a = await login('admin')
  const s = await login('student', true)
  const { id: site } = await request(a, '/network', 'POST', {
    action: 'site',
    name: '湖畔驿站',
    body: '西区' + suffix,
    capacity: 83,
  })
  const username = 'branch' + suffix
  const { id: employee } = await request(a, '/network', 'POST', {
    action: 'staff',
    site,
    username,
    password: username + '123',
    name: '站长甲',
    kind: 'manager',
  })
  const m = await login(username)
  const stock = '/warehouse?site=' + site
  const desk = '/queue?site=' + site
  assert.equal((await request(m, '/branches')).length, 1)
  await request(m, '/warehouse?site=1', 'GET', undefined, 403)
  await request(m, '/queue?site=1', 'GET', undefined, 403)
  await request(s, stock, 'GET', undefined, 403)
  const main = await request(a, '/warehouse')
  const branch = await request(m, stock)
  assert.equal(
    branch.racks.reduce((n, r) => n + r.capacity, 0),
    83,
  )
  const items = ['S', 'M', 'L'].map((size) => ({
    size,
    username: 'student',
    tracking: 'PK' + suffix + size,
    carrier: '顺丰速运',
  }))
  const receipt = await request(m, '/network', 'POST', { site, action: 'manifest', items })
  await request(m, '/network', 'POST', { action: 'receive', id: receipt.id })
  const occupied = await request(m, stock)
  for (const item of items) {
    const p = occupied.parcels.find((p) => p.tracking === item.tracking)
    assert.equal(p.shelf, branch.recommended[item.size])
    assert.equal(p.rack, branch.target[item.size])
    assert.equal(p.recipientId, null)
  }
  const source = occupied.parcels[0]
  const sourceRack = occupied.racks.find((r) => r.code === source.rack)
  const remove = { site, rev: occupied.rev, racks: occupied.racks.filter((r) => r !== sourceRack) }
  await request(m, '/layout', 'PATCH', remove, 409)
  await visit(m, 'warehouse')
  await m.locator('.stage canvas').waitFor()
  await m.getByPlaceholder('搜索运单号、货架号').fill(source.tracking)
  await m.locator('.matches button').click()
  await m.locator('.inventory .found').getByText(source.tracking).waitFor()
  await click(m, '编辑布局')
  const modal = m.getByRole('dialog')
  await modal.locator('.places button').last().click()
  await click(m, '保存布局')
  await modal.waitFor({ state: 'hidden' })
  const updated = await request(m, stock)
  assert.equal(updated.racks.find((r) => r.code === source.rack).position, 35)
  assert.deepEqual(updated.parcels, occupied.parcels)
  await request(m, '/layout', 'PATCH', { site, rev: occupied.rev, racks: occupied.racks }, 409)
  await click(m, '盘点')
  await modal.locator('textarea').fill(source.tracking)
  await click(m, '生成盘点报告')
  await modal.getByText('账实相符').waitFor()
  await m.keyboard.press('Escape')
  assert.equal((await request(m, '/checks?site=' + site)).length, 1)
  assert.deepEqual(await request(a, '/warehouse'), main)
  await layout(m, 'rack')
  console.log('PASS sized placement, rack movement, stock checks, cross-site access and stale layout')
  await visit(m, 'queue')
  await m.locator('.queuesign').waitFor()
  await click(m, '营业设置')
  await modal.getByLabel('开始营业').selectOption('600')
  await modal.getByLabel('结束营业').selectOption('720')
  await modal.getByLabel('每半小时预约名额').fill('1')
  await click(m, '保存设置')
  await modal.waitFor({ state: 'hidden' })
  const schedule = await request(m, desk)
  assert.equal(schedule.slots.length, 4)
  assert.equal(schedule.capacity, 1)
  await visit(s, 'queue')
  await s.getByLabel('选择取件站点').selectOption(String(site))
  await s.locator('.queuesign').filter({ hasText: suffix }).waitFor()
  await click(s, '全选')
  await s.locator('.dates button').nth(1).click()
  await s.locator('.dates .on').filter({ hasText: '明天' }).waitFor()
  await s.locator('.suggestion').click()
  await layout(s, 'booking')
  await click(s, '确认预约')
  await s.getByText('电子取号凭证').waitFor()
  const hours = { site, opens: 660, closes: 720, rev: schedule.rev, quota: 1 }
  await request(s, '/branches', 'PATCH', hours, 403)
  await request(m, '/branches', 'PATCH', hours, 409)
  await request(m, '/branches', 'PATCH', { ...hours, opens: 601 }, 400)
  await click(s, '取消预约')
  await click(s, '全选')
  await click(s, '现场取号')
  await s.getByText('排队中', { exact: true }).waitFor()
  const ticket = (await request(m, desk)).tickets[0]
  assert.equal(ticket.code, 'Q001')
  assert.equal(ticket.parcels.length, 3)
  assert.equal(
    (await request(a, '/queue')).tickets.some((t) => t.id === ticket.id),
    false,
  )
  await click(m, '语音播报开')
  await click(m, '呼叫下一位')
  await s.getByText('请到服务台', { exact: true }).waitFor()
  await layout(m, 'calling')
  await click(m, '规划拣货')
  await m.locator('.trail').filter({ hasText: '拣货 3 件' }).waitFor()
  await m.locator('.stage canvas').waitFor()
  await visit(m, 'queue')
  await m.locator('.visit.called').waitFor()
  const code = (await request(s, '/parcels/' + source.id)).pickupCode
  await click(m, '取件核验')
  await modal.getByPlaceholder('请输入 6 位数字取件码').fill(code)
  await click(m, '确认取件')
  await modal.waitFor({ state: 'hidden' })
  assert.equal((await request(m, desk)).tickets[0].parcels.length, 2)
  await click(m, '结束服务')
  await s.locator('.stub').waitFor({ state: 'hidden' })
  await request(a, '/team', 'POST', {
    action: 'limits',
    employee,
    disabled: ['manage_stock', 'manage_queue'],
  })
  await request(m, desk, 'GET', undefined, 403)
  await request(m, stock, 'GET', undefined, 403)
  await request(m, '/branches', 'PATCH', hours, 403)
  assert.deepEqual(errors, [])
  console.log(
    'PASS hours, quota, booking protection, branch calling, routing, pickup and revoked permissions',
  )
} finally {
  await browser.close()
}
