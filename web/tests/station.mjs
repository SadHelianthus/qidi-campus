// Run only on a disposable demo database. No physical camera is requested.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const url = new URL(process.env.QIDI_URL)
assert.equal(url.hostname, '127.0.0.1')
assert.ok(url.port && url.port !== '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const pages = await Promise.all(
  Array.from({ length: 4 }, () => browser.newPage({ viewport: { width: 1440, height: 920 } })),
)
const [admin, board, student, warehouse] = pages
const errors = []
for (const p of pages) {
  p.setDefaultTimeout(8500)
  p.on('pageerror', (e) => errors.push(e.message))
  p.on('response', (r) => {
    if (r.status() >= 400) console.warn(r.status(), r.url())
  })
}
const button = (root, name) => root.getByRole('button', { name, exact: true })
const goto = (p, route) => p.goto(url.href + '#' + route)
const upload = (p, src) =>
  p.locator('input[type=file]').setInputFiles({
    name: 'scan.png',
    mimeType: 'image/png',
    buffer: Buffer.from(src.split(',')[1], 'base64'),
  })
const count = async (n) =>
  board.waitForFunction(
    (x) => Number(document.querySelectorAll('.counters strong')[2]?.textContent) === x,
    n,
    { timeout: 5200 },
  )
const no = 'SF' + Date.now(),
  second = 'JD' + Date.now()
try {
  await Promise.all([
    goto(admin, 'intake'),
    goto(board, 'board'),
    goto(warehouse, 'warehouse'),
    goto(student, 'home'),
  ])
  await board.getByText('实时同步').waitFor()
  await warehouse.locator('.stage canvas').waitFor()
  const base = Number(await board.locator('.counters strong').nth(2).innerText())
  const stock = () => student.locator('.metrics .rolling').nth(2).textContent()
  assert.equal(Number(await stock()), base)
  await admin.getByLabel('后续扫描的收件人').selectOption('2')
  await admin.addScriptTag({ path: 'node_modules/jsbarcode/dist/JsBarcode.all.min.js' })
  const code = await admin.evaluate((x) => {
    const canvas = document.createElement('canvas')
    window.JsBarcode(canvas, x, { format: 'CODE128', width: 3, height: 100, margin: 30 })
    return canvas.toDataURL()
  }, no)
  await upload(admin, code)
  await admin.locator('.line').waitFor()
  assert.equal(await admin.locator('.line select').first().inputValue(), '顺丰速运')
  // Use a canvas video track to exercise the entire continuous camera decoder.
  await admin.evaluate((x) => {
    const c = document.createElement('canvas')
    window.JsBarcode(c, x, { format: 'CODE128', width: 3, height: 120, margin: 32 })
    navigator.mediaDevices.getUserMedia = async () => {
      const stream = c.captureStream(10)
      const ctx = c.getContext('2d')
      const timer = setInterval(() => {
        if (!stream.active) clearInterval(timer)
        else ctx.drawImage(c, 0, 0)
      }, 100)
      return stream
    }
  }, second)
  await button(admin, '相机扫码').click()
  await admin.locator('.line').nth(1).waitFor()
  await button(admin, '停止扫描').first().click()
  assert.equal(await admin.locator('.line').nth(1).locator('select').first().inputValue(), '京东物流')
  await button(admin, '确认批量入库').click()
  await admin.locator('.receipt').filter({ hasText: no }).waitFor()
  await count(base + 2)
  await student.waitForFunction(
    (x) => Number(document.querySelectorAll('.metrics .rolling')[2]?.textContent) === x,
    base + 2,
  )
  assert.equal(Number(await stock()), base + 2)
  const locate = warehouse.getByPlaceholder('搜索运单号、货架号')
  await locate.fill(no)
  await warehouse.locator('.matches button').filter({ hasText: no }).click()
  await warehouse.locator('.inventory').getByText(no).waitFor()
  await button(warehouse, '平面').click()
  assert.equal(await warehouse.locator('.flat .grid button').count(), 30)
  await button(warehouse, '3D').click()
  console.log('PASS CODE128 image + video, carrier, batch, SSE stock and 3D shelf search')
  await goto(student, 'home')
  await button(student, '账户菜单').click()
  await button(student, '切换为学生').click()
  // A batch creates multiple passes. Switch via the wallet instead of clicking a hidden slide.
  const pass = student.locator('.ticket').filter({ hasText: no })
  await pass.waitFor({ state: 'attached' })
  const passes = await student.locator('.ticket').count()
  for (let i = 1; i < passes && (await pass.getAttribute('tabindex')) !== '0'; i++)
    await button(student, '下一个包裹').click()
  assert.equal(await pass.getAttribute('tabindex'), '0')
  await pass.click()
  const qr = student.getByAltText('取件二维码')
  await qr.waitFor()
  const personal = await qr.getAttribute('src')
  await button(student, '授权代取').click()
  await student.getByPlaceholder('代取人姓名').fill('许同学')
  await button(student, '生成代取码').click()
  await qr.waitFor()
  const img = await qr.getAttribute('src')
  assert.notEqual(img, personal)
  await goto(admin, 'home')
  await button(admin, '取件核验').click()
  const dialog = admin.getByRole('dialog')
  await upload(dialog, img)
  await dialog.getByText(/请核对代取人姓名.*许同学/).waitFor()
  await button(dialog, '确认取件').click()
  await dialog.waitFor({ state: 'hidden' })
  await count(base + 1)
  await warehouse.locator('.inventory').getByText(no).waitFor({ state: 'hidden' })
  console.log('PASS dynamic QR, delegated pickup, real-time rack and board synchronization')
  await goto(admin, 'issues')
  await button(admin, '登记异常').click()
  await dialog.getByPlaceholder('输入完整运单号').fill(second)
  const record = admin.locator('.record').filter({ hasText: second })
  for (const [text, action, stage] of [
    ['包装凹陷', '提交异常', '待受理'],
    ['正在核实', '确认受理', '处理中'],
    ['收件人确认完好', '确认结案', '已结案'],
  ]) {
    if (action !== '提交异常') await record.click()
    await dialog.locator('textarea').fill(text)
    await button(dialog, action).click()
    await record.getByText(stage).waitFor()
  }
  await goto(admin, 'audit')
  await admin.getByPlaceholder('操作人、动作、运单号').fill(second)
  await admin.locator('tbody tr').filter({ hasText: second }).filter({ hasText: '异常结案' }).waitFor()
  await goto(admin, 'assistant')
  await admin.getByLabel('问题', { exact: true }).fill('还有多少待取包裹？')
  await button(admin, '发送问题').click()
  await admin.locator('.answer').waitFor({ timeout: 46000 })
  assert.ok((await admin.locator('.answer').innerText()).includes('有 ' + (base + 1) + ' 件待取'))
  assert.deepEqual(errors, [])
  console.log('PASS incident lifecycle, audit and assistant match database')
} catch (e) {
  console.error(errors, (await admin.locator('body').innerText()).slice(-450))
  throw e
} finally {
  await browser.close()
}
