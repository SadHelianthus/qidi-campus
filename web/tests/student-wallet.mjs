// On a disposable demo, create and withdraw one delivery to verify live status updates.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const { origin, hostname, port } = new URL(process.env.QIDI_URL)
assert.equal(hostname, '127.0.0.1')
assert.ok(port && port !== '8787')
const browser = await chromium.launch()
const p = await browser.newPage({
  viewport: { width: 390, height: 844 },
  hasTouch: true,
  isMobile: true,
  locale: 'zh-CN',
})
const errors = []
p.on('pageerror', (e) => errors.push(e.message))
p.setDefaultTimeout(12000)
const cdp = await p.context().newCDPSession(p)
const ticket = p.locator('.ticket[tabindex="0"]')
const home = p.locator('.student-home')
const btn = (name) => home.getByRole('button', { name, exact: true })
async function swipe(dx, dy) {
  const r = await ticket.boundingBox()
  const fromX = r.x + r.width / 2,
    fromY = r.y + r.height / 2
  for (let i = 0; i <= 7; i++) {
    await cdp.send('Input.dispatchTouchEvent', {
      type: i === 0 ? 'touchStart' : i === 7 ? 'touchEnd' : 'touchMove',
      touchPoints: i === 7 ? [] : [{ x: fromX + (i * dx) / 6, y: fromY + (i * dy) / 6 }],
    })
  }
  await p.waitForTimeout(520)
}
async function submit(data) {
  const result = await p.request.post(origin + '/api/network', { data })
  assert.equal(result.status(), 200)
  return result.json()
}
try {
  const login = await p.request.post(origin + '/api/session', {
    data: { username: 'student', password: 'student123' },
  })
  assert.ok(login.ok())
  await p.goto(origin + '/#home')
  await ticket.waitFor()
  const parcels = (await (await p.request.get(origin + '/api/parcels')).json()).filter(
    (p) => p.status === 'stored',
  )
  assert.ok(parcels.length >= 2)
  const [a, b] = parcels
  assert.equal(await ticket.locator('strong').innerText(), a.pickupCode)
  await btn('隐藏取件码').click()
  assert.equal(await home.getByText(a.pickupCode).count(), 0)
  await swipe(-117, 1)
  assert.ok((await ticket.innerText()).includes(b.tracking))
  assert.equal(await p.locator('dialog').count(), 0)
  await btn('显示取件码').click()
  assert.equal(await ticket.locator('strong').innerText(), b.pickupCode)
  await swipe(0, -66)
  const modal = p.getByRole('dialog', { name: '包裹详情' })
  await modal.getByText(b.pickupCode).waitFor()
  await modal.getByAltText('取件二维码').waitFor()
  await modal.getByRole('button', { name: '关闭详情' }).click()
  await swipe(110, -3)
  assert.ok((await ticket.innerText()).includes(a.tracking))
  await ticket.focus()
  await p.keyboard.press('ArrowRight')
  await p.waitForTimeout(500)
  assert.ok((await ticket.innerText()).includes(b.tracking))
  await p.keyboard.press('Enter')
  await modal.getByText(b.pickupCode).waitFor()
  await p.keyboard.press('Escape')
  await modal.waitFor({ state: 'detached' })
  console.log('PASS wallet privacy toggle, touch swipes, detail QR, keyboard navigation')
  await p.emulateMedia({ reducedMotion: 'reduce' })
  const { id } = await submit({
    action: 'delivery',
    id: b.id,
    body: '同大公寓 3 栋 510',
    window: '尽快送达',
  })
  await home.locator('.activity.active').getByText('等待接单', { exact: true }).waitFor({ timeout: 36000 })
  assert.ok(!(await ticket.innerText()).includes(b.pickupCode))
  assert.equal(await home.locator('.tracker .current').innerText(), '已申请')
  for (const colorScheme of ['light', 'dark']) {
    await p.emulateMedia({ colorScheme })
    for (const width of [320, 360, 390, 620, 768, 980, 1080, 1440]) {
      await p.setViewportSize({ width, height: 860 })
      await p.waitForTimeout(80)
      const overflow = await p.evaluate(() =>
        Array.from(document.querySelectorAll('html,.ticket,.activity,.quick,.row,.heading,.context'))
          .filter((e) => e.scrollWidth > e.clientWidth + 1)
          .map((e) => [e.className, e.scrollWidth, e.clientWidth]),
      )
      assert.deepEqual(overflow, [], colorScheme + width + JSON.stringify(overflow))
    }
  }
  await submit({ action: 'cancel', id })
  await home.locator('.activity.active').waitFor({ state: 'detached', timeout: 36000 })
  await ticket
    .locator('strong')
    .filter({ hasText: /^\d{6}$/ })
    .waitFor()
  await home.locator('.activity').click()
  await p.getByRole('dialog', { name: '申请上门配送' }).waitFor()
  assert.deepEqual(errors, [])
  console.log(
    'PASS delivery status changes, protected code, renewed code, 16 appearance/viewport checks and service handoff',
  )
} finally {
  await browser.close()
}
