// Run against a disposable demo database at QIDI_URL. This exercise creates two orders.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const url = new URL(process.env.QIDI_URL || 'http://127.0.0.1:8789')
assert.equal(url.hostname, '127.0.0.1', '请使用本机临时演示库')
const browser = await chromium.launch()
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 960 } })
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.setDefaultTimeout(10000)
  const dialog = page.getByRole('dialog')
  const button = (name, root = page) => root.getByRole('button', { name, exact: true })

  async function transact(control, method, path) {
    const [response] = await Promise.all([
      page.waitForResponse(
        (response) =>
          new URL(response.url()).pathname === '/api' + path && response.request().method() === method,
      ),
      control.click(),
    ])
    const body = await response.json()
    assert.ok(response.ok(), JSON.stringify(body))
    return body
  }

  async function switchRole(student) {
    await page.locator('.account-btn').click()
    await page.getByText(student ? '切换为学生' : '切换为管理员', { exact: true }).click()
    await page
      .locator('nav')
      .getByText(student ? '我的寄件' : '寄件订单')
      .first()
      .click()
    await page.getByRole('heading', { name: student ? '我的寄件' : '寄件订单' }).waitFor()
  }

  async function rowFor(order) {
    await page.getByLabel('搜索寄件订单').fill(order.number)
    const row = page.locator('.orders tbody tr').filter({ hasText: order.number })
    await row.waitFor()
    return row
  }

  async function createAndPay() {
    await button('我要寄件').click()
    await dialog.getByPlaceholder('收件人姓名').fill('李小川')
    await dialog.getByPlaceholder('收件人电话').fill('17000000009')
    await dialog.getByPlaceholder('省、市、区及详细门牌号').fill('杭州市西湖区测试街道 17 号 506')
    await dialog.getByRole('spinbutton').fill('1.25')
    await dialog.getByText('¥13.00', { exact: true }).waitFor()
    const order = await transact(button('提交申请', dialog), 'POST', '/orders')
    assert.equal(order.fee, 13)
    assert.equal(order.status, 'pending')
    assert.equal(order.paymentStatus, 'unpaid')
    const paid = await transact(button('确认模拟支付', dialog), 'POST', '/orders/' + order.id + '/pay')
    assert.equal(paid.paymentStatus, 'paid')
    await dialog.waitFor({ state: 'hidden' })
    const row = await rowFor(paid)
    await row.getByText('已支付').waitFor()
    return paid
  }

  const session = await page.request.get(new URL('/api/session', url).href)
  assert.equal((await session.json()).demo, true, '请使用临时演示数据库')
  await page.goto(url.href)
  await switchRole(true)
  await page.setViewportSize({ width: 390, height: 844 })
  const cancelled = await createAndPay()
  await button('详情', await rowFor(cancelled)).click()
  await button('取消订单', dialog).click()
  const refund = await transact(button('确认取消订单', dialog), 'PATCH', '/orders/' + cancelled.id)
  assert.equal(refund.status, 'cancelled')
  assert.equal(refund.paymentStatus, 'refunded')
  await dialog.waitFor({ state: 'hidden' })
  await (await rowFor(cancelled)).getByText('已退款').waitFor()

  const order = await createAndPay()
  await page.setViewportSize({ width: 1440, height: 960 })
  await switchRole(false)
  const row = await rowFor(order)
  for (const [action, status] of [
    ['确认接单', 'accepted'],
    ['标记已寄出', 'shipped'],
  ]) {
    await button(action, row).click()
    const updated = await transact(button(action, dialog), 'PATCH', '/orders/' + order.id)
    assert.equal(updated.status, status)
    await dialog.waitFor({ state: 'hidden' })
  }
  await switchRole(true)
  await (await rowFor(order)).getByText('已寄出').waitFor()
  assert.deepEqual(errors, [])
  console.log('寄件通过：移动端下单、计价、模拟支付、取消退款、管理员接单寄出、学生查看进度')
} finally {
  await browser.close()
}
