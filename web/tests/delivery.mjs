// Run only against a throwaway local demo, e.g. QIDI_URL=http://127.0.0.1:<port> node tests/delivery.mjs.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'

const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.ok(origin.port && origin.port !== '8787')
const browser = await chromium.launch()
const stamp = String(Date.now()).slice(-9),
  errors = []
async function request(p, path, data, code = 200) {
  const response = await p.request.fetch(origin.origin + '/api/' + path, {
    method: data ? 'POST' : 'GET',
    data,
  })
  const result = await response.json()
  assert.equal(response.status(), code, path + ' ' + JSON.stringify(result).slice(0, 160))
  return result
}
const act = (p, data, code) => request(p, 'network', data, code)
async function login(username, mobile = false) {
  const p = await browser.newPage({
    viewport: mobile ? { width: 390, height: 844 } : { width: 1340, height: 910 },
  })
  p.on('pageerror', (e) => errors.push(e.message))
  p.setDefaultTimeout(8500)
  assert.equal((await request(p, 'session')).demo, true)
  await request(p, 'session', { username, password: username + '123' })
  return p
}
const click = (p, name) => p.getByRole('button', { name, exact: true }).click()
const modal = (p) => p.locator('dialog[open]')
const row = (p, n) => p.locator('.work article').filter({ hasText: 'ZT' + stamp + n })
async function submit(p) {
  await click(modal(p), '确认')
  await modal(p).waitFor({ state: 'hidden' })
}
const show = async (p) => {
  await p.goto(origin.origin + '/#network')
  await p.locator('.network .scene').first().waitFor()
}
const shot = async (p, key) => {
  if (process.env.QIDI_SHOTS)
    await p.screenshot({ path: '../target/ops/' + key + '.png', animations: 'disabled' })
}
try {
  const a = await login('admin'),
    s = await login('student', true)
  const { id: site } = await act(a, {
    action: 'site',
    name: '配送站' + stamp,
    body: '南校区',
    capacity: 320,
  })
  const hire = async (prefix, kind, at = site) =>
    (
      await act(a, {
        action: 'staff',
        site: at,
        kind,
        name: '员工' + prefix,
        username: prefix + stamp,
        password: prefix + stamp + '123',
      })
    ).id
  const first = await hire('first', 'driver'),
    second = await hire('second', 'driver')
  await hire('other', 'driver', 1)
  const boss = await hire('boss', 'manager')
  const d = await login('first' + stamp, true),
    off = await login('second' + stamp),
    m = await login('boss' + stamp)
  const shipment = await act(a, {
    action: 'manifest',
    site,
    items: [1, 2, 3, 4].map((n) => ({
      tracking: 'ZT' + stamp + n,
      carrier: '中通快递',
      username: 'student',
      size: n === 4 ? 'L' : 'S',
    })),
  })
  await act(m, { action: 'receive', id: shipment.id })
  const stock = await request(s, 'network?tab=stock&size=2&page=2&site=' + site + '&q=' + stamp)
  assert.equal(stock.total, 4)
  assert.equal(stock.packages.length, 2)
  assert.equal(stock.packages[1].tracking, 'ZT' + stamp + '1')
  const window = stock.windows.at(-1),
    day = window.slice(0, 10)
  await request(a, 'team', { action: 'add', site, employee: first, day, start: 1080, end: 1200 })
  await request(a, 'team', { action: 'add', site, employee: second, day, start: 540, end: 660 })
  await Promise.all([show(s), show(m), show(d)])
  await s.getByLabel('当前站点').selectOption(String(site))
  await shot(m, 'station-delivery')
  await click(row(s, 1), '送到宿舍')
  await modal(s).getByLabel('配送时段').selectOption(window)
  await modal(s).getByLabel('宿舍楼及房间号').fill('同大公寓 1 栋 201')
  await submit(s)
  const packages = (await request(s, 'network?tab=stock&site=' + site)).packages.reverse()
  for (const [index, body] of [
    [1, '东区宿舍 3 栋 404'],
    [2, '同大公寓 1 栋 305'],
  ]) {
    await act(s, { action: 'delivery', id: packages[index].id, body, window })
  }
  const waiting = await request(d, 'network?tab=delivery&site=' + site)
  assert.equal(waiting.total, 3)
  assert.ok(waiting.jobs.every((j) => !j.address && !j.building && !j.shelf))
  await act(off, { action: 'accept', id: waiting.jobs[0].id }, 409)
  await request(m, 'network?tab=delivery&site=1', null, 403)
  await click(m, '上门配送')
  await click(m, '智能派单')
  await submit(m)
  const active = await request(m, 'network?tab=delivery&site=' + site + '&size=1')
  assert.equal(active.total, 3)
  assert.equal(active.route.length, 3)
  assert.equal(active.driver, first)
  await d.locator('.route-map').waitFor()
  assert.equal(await d.locator('.route-card .stop').count(), 2)
  await d.locator('.comparison button').last().click()
  await shot(d, 'delivery-mobile')
  await shot(m, 'delivery-plan')
  await click(row(d, 1), '配送异常')
  await submit(d)
  await click(row(d, 1), '重试配送')
  await submit(d)
  await click(row(d, 1), '标记送达')
  await submit(d)
  await click(row(s, 1), '确认签收')
  await submit(s)
  await click(row(s, 1), '评价配送')
  await click(modal(s), '4 分')
  await submit(s)
  await row(s, 1).getByText('4 分').waitFor()
  await act(s, { action: 'score', id: active.route[0].id, rating: 5 }, 409)
  await click(row(d, 2), '配送异常')
  await submit(d)
  await click(row(s, 2), '改约配送')
  await modal(s).getByLabel('宿舍楼及房间号').fill('同大南 2 栋 301')
  await submit(s)
  await row(m, 2).getByText('改约待回站').waitFor()
  await act(m, { action: 'back', id: active.route[1].id, body: 'wrong' }, 400)
  assert.equal((await request(s, 'parcels/' + packages[1].id)).pickupCode, null)
  const back = async (n) => {
    await click(row(m, n), '确认退回')
    await modal(m)
      .getByLabel('实物运单号')
      .fill(packages[n - 1].tracking)
    await submit(m)
  }
  await back(2)
  await row(m, 2).getByText('等待接单').waitFor()
  await click(row(s, 3), '拒收退站')
  await submit(s)
  await row(m, 3).getByText('退站中').waitFor()
  await back(3)
  assert.ok((await request(s, 'parcels/' + packages[2].id)).pickupCode)
  await click(s, '在库包裹')
  await click(row(s, 4), '提交工单')
  assert.equal(await modal(s).getByLabel('关联包裹').inputValue(), String(packages[3].id))
  await modal(s).getByLabel('工单类型').selectOption('丢件申诉')
  await modal(s).getByLabel('问题描述').fill('在货架上找不到包裹')
  await submit(s)
  await click(m, '在线工单')
  await click(row(m, 4), '转为异常')
  await modal(m).getByLabel('处理说明').fill('核实货架记录')
  await submit(m)
  await row(s, 4).getByText('已冻结取件').waitFor()
  assert.equal((await request(s, 'parcels/' + packages[3].id)).pickupCode, null)
  await act(s, { action: 'delivery', id: packages[3].id, body: '同大公寓 1 栋 305' }, 409)
  await click(row(m, 4), '异常结案')
  await modal(m).getByLabel('处理说明').fill('已核实在架')
  await submit(m)
  await row(s, 4).getByText('已完成').waitFor()
  assert.ok((await request(s, 'parcels/' + packages[3].id)).pickupCode)
  await request(a, 'team', {
    action: 'limits',
    employee: boss,
    disabled: ['manage_jobs', 'manage_tickets'],
  })
  await request(m, 'network?tab=tickets&site=' + site, null, 403)
  await act(m, { action: 'dispatch', site }, 403)
  const summary = await request(m, 'network')
  assert.equal(summary.jobs.length + summary.tickets.length, 0)
  for (const p of [s, m, d])
    assert.equal(await p.evaluate(() => document.documentElement.scrollWidth - innerWidth), 0)
  assert.deepEqual(errors, [])
  console.log(
    'PASS delivery windows, role and shift checks, route grouping, retry, rescheduling, return, rating, linked incident freeze and release, paging',
  )
} finally {
  await browser.close()
}
