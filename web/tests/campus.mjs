// Run only on a disposable local demo. Creates a branch, a manager and a shipping order.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.notEqual(origin.port, '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const errors = []
const suffix = String(Date.now()).slice(-9)
const click = (root, name) => root.getByRole('button', { name, exact: true }).click()
const visit = (p, page) => p.goto(origin.origin + '/#' + page)
const hidden = { state: 'hidden' }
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
async function layout(p) {
  assert.equal(
    await p.evaluate(() => document.documentElement.scrollWidth > innerWidth),
    false,
    p.url() + ' overflows',
  )
}
async function preferences(p, name, key, count) {
  await visit(p, 'messages')
  const modal = p.getByRole('dialog')
  const option = modal.getByRole('switch', { name, exact: true })
  const original = await request(p, '/preferences')
  await click(p, '提醒偏好')
  await option.waitFor()
  assert.equal(await modal.getByRole('switch').count(), count)
  assert.equal(await option.getAttribute('aria-checked'), String(!original.includes(key)))
  await option.click()
  await click(modal, '保存偏好')
  await modal.waitFor(hidden)
  assert.equal((await request(p, '/preferences')).includes(key), !original.includes(key))
  await click(p, '提醒偏好')
  assert.equal(await option.getAttribute('aria-checked'), String(original.includes(key)))
  await option.click()
  await click(modal, '保存偏好')
  await modal.waitFor(hidden)
  assert.deepEqual((await request(p, '/preferences')).sort(), original.sort())
  await layout(p)
}
try {
  const a = await login('admin')
  const s = await login('student', true)
  const { id: site } = await request(a, '/network', 'POST', {
    action: 'site',
    name: '全景测试站',
    body: '东区' + suffix,
    capacity: 90,
  })
  const username = 'team' + suffix
  const { id: employee } = await request(a, '/network', 'POST', {
    action: 'staff',
    site,
    username,
    password: username + '123',
    name: '陈站长',
    kind: 'manager',
  })
  const m = await login(username, true)
  await request(s, '/campus', 'GET', undefined, 403)
  assert.deepEqual(
    (await request(m, '/campus')).sites.map((r) => r.id),
    [site],
  )
  await visit(a, 'campus')
  const campus = a.locator('.campus')
  await campus.getByText('湖北工程学院', { exact: true }).waitFor()
  await click(campus, '校园地标')
  const compass = campus.getByRole('button', { name: '正北俯视' })
  await compass.click()
  assert.equal(await compass.getAttribute('aria-pressed'), 'true')
  await campus.locator('.street-name').filter({ hasText: '航空路' }).waitFor()
  await click(campus, '下一组地标')
  await click(campus, '三里公寓')
  assert.equal(await compass.getAttribute('aria-pressed'), 'false')
  await campus.locator('.place.chosen').filter({ hasText: '三里公寓' }).waitFor()
  await click(campus, '图书馆')
  await campus.locator('.place.chosen').filter({ hasText: '图书馆' }).waitFor()
  await click(campus, '恢复全景')
  await a.setViewportSize({ width: 360, height: 800 })
  await click(campus, '图书馆')
  await campus.locator('.place.chosen').filter({ hasText: '图书馆' }).waitFor()
  await click(campus, '春晖湖')
  await campus.locator('.place-list [aria-pressed=true]').filter({ hasText: '春晖湖' }).waitFor()
  await layout(a)
  await a.setViewportSize({ width: 1420, height: 960 })
  await click(campus, '驿站分布')
  await click(campus, '自动巡览')
  await click(campus, '停止巡览')
  await click(campus, '放大')
  await click(campus, '恢复全景')
  await campus.getByLabel('查看站点').selectOption(String(site))
  await campus
    .locator('.site small')
    .getByText('东区' + suffix)
    .waitFor()
  await campus.locator('.stat').filter({ hasText: '在库包裹' }).getByText('/ 90').waitFor()
  await click(campus, '配送路线')
  await click(campus, '预览配送路线')
  await campus
    .locator('.journey')
    .filter({ hasText: /[1-9]\d* 米/ })
    .waitFor()
  await campus.locator('.destination').filter({ hasText: '同大公寓 4 栋' }).waitFor()
  await layout(a)
  await click(campus, '结束演示')
  await campus.locator('canvas').dispatchEvent('webglcontextlost')
  await campus.getByAltText('校园全景静态图').waitFor()
  await a.waitForFunction(() => document.querySelector('.campus img.still')?.naturalWidth > 0)
  await click(campus, '排班绩效')
  console.log('PASS campus rendering, site metrics, tour, preview, context-loss fallback and site navigation')

  const team = a.locator('.team')
  const modal = a.getByRole('dialog')
  await team.locator('.schedule').getByText('陈站长').waitFor()
  assert.equal(await team.getByLabel('员工所属站点').inputValue(), String(site))
  const day = await team.getByLabel('排班起始日期').inputValue()
  const path = '/team?site=' + site + '&day=' + day
  await request(m, '/team?site=1&day=' + day, 'GET', undefined, 403)
  await request(s, path, 'GET', undefined, 403)
  const add = '陈站长 ' + day + ' 排班'
  await click(team, add)
  await modal.getByLabel('开始时间').fill('10:15')
  await modal.getByLabel('结束时间').fill('15:30')
  await click(modal, '保存班次')
  await modal.waitFor(hidden)
  const shift = team.getByRole('button', { name: '10:15 – 15:30' })
  await shift.waitFor()
  const shifts = (await request(m, path)).shifts
  assert.equal(shifts.length, 1)
  assert.deepEqual([shifts[0].employee, shifts[0].start, shifts[0].end], [employee, 615, 930])
  await click(team, add)
  await click(modal, '保存班次')
  await modal.getByText('该时段已有排班').waitFor()
  await click(modal, '取消')
  await shift.click()
  await click(modal, '撤销班次')
  await shift.waitFor(hidden)
  assert.deepEqual((await request(m, path)).shifts, [])
  await click(team, '设置权限')
  await modal.getByLabel('全景与预测').uncheck()
  await modal.getByLabel('员工排班').uncheck()
  await click(modal, '保存权限')
  await modal.waitFor(hidden)
  await request(m, '/campus', 'GET', undefined, 403)
  await request(m, '/team', 'POST', { action: 'add', employee, day, start: 540, end: 600 }, 403)
  await visit(m, 'team')
  await m.getByText('仅查看已安排的班次').waitFor()
  assert.equal(await m.locator('.schedule .add').count(), 0)
  await layout(m)
  await layout(a)
  console.log('PASS scheduling, conflict protection, removal, site isolation and permissions')

  await preferences(a, '容量预警', 'capacity', 1)
  await preferences(s, '预约将开始', 'visit', 5)
  console.log('PASS student and admin reminder settings round trips')
  await visit(s, 'orders')
  const draft = s.getByRole('dialog')
  await click(s, '我要寄件')
  const recipient = draft.getByPlaceholder('收件人姓名')
  const phone = draft.getByPlaceholder('收件人电话')
  const address = draft.getByPlaceholder('省、市、区及详细门牌号')
  const weight = draft.getByRole('spinbutton')
  await recipient.fill('周同学')
  const posts = []
  s.on('request', (r) => {
    if (r.method() === 'POST' && new URL(r.url()).pathname === '/api/orders') posts.push(r)
  })
  await s.context().setOffline(true)
  await s.locator('.disconnected').waitFor()
  await phone.fill('17000000009')
  await address.fill('孝感市孝南区测试路 108 号')
  await weight.fill('2.25')
  await click(draft, '提交申请')
  await draft.getByText('网络已断开，恢复连接后请再提交').waitFor()
  await s.context().setOffline(false)
  await s.locator('.disconnected').waitFor(hidden)
  await s.reload()
  await click(s, '我要寄件')
  await draft.getByText('已恢复此标签页的寄件草稿').waitFor()
  assert.equal(await recipient.inputValue(), '周同学')
  assert.equal(await phone.inputValue(), '17000000009')
  assert.equal(await address.inputValue(), '孝感市孝南区测试路 108 号')
  assert.equal(await weight.inputValue(), '2.25')
  assert.equal(posts.length, 0)
  await click(draft, '提交申请')
  await draft.getByText('确认模拟支付').waitFor()
  assert.equal(posts.length, 1)
  await s.reload()
  await click(s, '我要寄件')
  assert.equal(await recipient.inputValue(), '')
  assert.equal(await draft.getByText('清空草稿').count(), 0)
  await layout(s)
  console.log('PASS offline rejection, draft restoration after reload, single submission and cleanup')

  const { routes } = await request(a, '/system')
  assert.ok(routes.every((r) => !r.route.includes('?')))
  const row = routes.find((r) => r.route === 'GET /api/campus')
  assert.ok(row && row.count >= 3 && row.errors >= 2 && row.p95 >= 0)
  assert.equal(row.rate.toFixed(1), ((100 * row.errors) / row.count).toFixed(1))
  await visit(a, 'system')
  const metrics = a.locator('.perf tbody tr').filter({ has: a.getByText(row.route, { exact: true }) })
  await metrics.waitFor()
  assert.deepEqual(await metrics.locator('td').allTextContents(), [
    row.route,
    String(row.count),
    row.p95.toFixed(1) + ' ms',
    String(row.errors),
    row.rate.toFixed(1) + '%',
  ])
  await metrics.locator('td.alarm').waitFor()
  await layout(a)
  assert.deepEqual(errors, [])
  console.log('PASS system route counts, P95, error count and error rate')
} finally {
  await browser.close()
}
