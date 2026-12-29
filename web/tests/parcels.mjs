// Exercises the production site on a disposable demo database.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
const url = new URL(process.env.QIDI_URL || 'http://127.0.0.1:8789')
assert.equal(url.hostname, '127.0.0.1')
const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1366, height: 880 } })
page.setDefaultTimeout(7000)
const errors = []
page.on('pageerror', (err) => errors.push(err.message))
const modal = page.getByRole('dialog')
const button = (name, root = page) => root.getByRole('button', { name, exact: true })
const tracking = 'TEST' + Date.now()
async function switchTo(label) {
  await button('账户菜单').click()
  await button('切换为' + label).click()
  await page.locator(label === '学生' ? '.tickets' : '.metrics').waitFor()
}
async function save(control, method, path, status = 200) {
  const [response] = await Promise.all([
    page.waitForResponse(
      (r) => new URL(r.url()).pathname === '/api' + path && r.request().method() === method,
    ),
    control.click(),
  ])
  const data = await response.json()
  assert.equal(response.status(), status, JSON.stringify(data))
  return data
}
async function enter(number) {
  await button('快递入库').click()
  await modal.getByPlaceholder('扫描或输入运单号').fill(number)
  await button('选择收件人', modal).click()
  await modal.getByPlaceholder('搜索姓名、手机号、用户名').fill('陈思远')
  await modal.locator('.students button').first().click()
}
async function search(number) {
  await button('全局搜索').click()
  await modal.getByRole('combobox').fill(number)
  await modal.getByRole('option').filter({ hasText: number }).click()
  await modal.getByText(number).waitFor()
}
try {
  assert.equal((await (await page.request.get(new URL('/api/session', url).href)).json()).demo, true)
  await page.goto(url.href)
  await enter(tracking)
  await modal.getByPlaceholder('例如 A03-12').fill('c08-03')
  const parcel = await save(button('确认入库', modal), 'POST', '/parcels', 201)
  assert.equal(parcel.pickupCode, null)
  assert.equal(parcel.shelf, 'C08-03')
  await modal.waitFor({ state: 'hidden' })
  await page.locator('.recent').getByText(tracking).waitFor()
  await switchTo('学生')
  await page.setViewportSize({ width: 390, height: 844 })
  const ticket = page.locator('.ticket').filter({ hasText: tracking })
  const code = await ticket.locator('strong').textContent()
  assert.match(code, /^[1-9][0-9]{5}$/)
  await ticket.click()
  await modal.getByText(code).waitFor()
  await button('关闭详情', modal).click()
  await switchTo('管理员')
  await button('取件核验').click()
  const input = modal.getByLabel('取件码', { exact: true })
  await input.fill('000000')
  await modal.getByRole('alert').waitFor()
  await input.fill(code)
  await modal.getByText(tracking).waitFor()
  const collected = await save(button('确认取件', modal), 'PATCH', '/parcels/' + parcel.id)
  assert.equal(collected.status, 'picked')
  await page.setViewportSize({ width: 1366, height: 880 })
  await search(tracking)
  await modal.getByText('已取件').first().waitFor()
  await button('关闭详情', modal).click()
  const pending = tracking + 'X'
  await enter(pending)
  await button('预登记', modal).click()
  const pre = await save(button('确认登记', modal), 'POST', '/parcels', 201)
  assert.equal(pre.status, 'pending')
  const query = page.getByLabel('搜索包裹', { exact: true })
  await query.fill(pending)
  const row = page.locator('tbody tr').filter({ hasText: pending })
  await button('入库', row).click()
  await modal.getByPlaceholder('例如 A03-12').fill('B-11')
  await save(button('确认入库', modal), 'PATCH', '/parcels/' + pre.id)
  await row.getByText('B-11').waitFor()
  await button('详情', row).click()
  await button('编辑', modal).click()
  await modal.getByPlaceholder('例如 A03-12').fill('A-12')
  await save(button('保存修改', modal), 'PATCH', '/parcels/' + pre.id)
  await row.getByText('A-12').waitFor()
  await button('详情', row).click()
  await button('删除包裹', modal).click()
  await save(button('确认删除', modal), 'DELETE', '/parcels/' + pre.id)
  await page.getByText('没有符合条件的包裹', { exact: false }).waitFor()
  await button('数据统计', page.locator('nav')).click()
  await page.getByLabel('统计时段').selectOption({ label: '近 30 天' })
  const [download] = await Promise.all([page.waitForEvent('download'), button('导出 CSV').click()])
  const csv = await readFile(await download.path(), 'utf8')
  assert.equal(csv.trim().split('\n').length, 31)
  assert.deepEqual(errors, [])
  console.log('包裹通过：入库、学生取码、错码拒绝、手机核验、全局搜索、预登记、上架、编辑删除、月报导出')
} finally {
  await browser.close()
}
