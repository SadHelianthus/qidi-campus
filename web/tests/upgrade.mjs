import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.notEqual(origin.port, '8787', 'Use a disposable database')
const b = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const admin = await b.newPage({ viewport: { width: 1440, height: 960 } })
const student = await b.newPage({ viewport: { width: 390, height: 844 } })
const errors = []
for (const page of [admin, student]) {
  page.setDefaultTimeout(11000)
  page.on('pageerror', (e) => errors.push(e.message))
}
const visit = (page, key) => page.goto(origin.href + '#' + key)
const btn = (page, name) => page.getByRole('button', { name, exact: true })
const shot = async (page, name) => {
  if (process.env.QIDI_SHOTS)
    await page.screenshot({ path: '../target/v3/' + name + '.png', animations: 'disabled' })
}
const ask = async (question) => {
  const count = await admin.locator('.answer').count()
  await admin.getByLabel('问题', { exact: true }).fill(question)
  await btn(admin, '发送问题').click()
  const result = admin.locator('.answer').nth(count)
  await result.waitFor({ timeout: 60000 })
  return result.innerText()
}
try {
  await visit(admin, 'ocr')
  if (existsSync('../bin/waybill')) {
    await btn(admin, '试用示例面单').click()
    await admin.waitForFunction(
      () => document.querySelector('input[placeholder="手机号"]')?.value === '17000000002',
      undefined,
      { timeout: 52000 },
    )
    assert.equal(await admin.getByLabel('绑定学生').inputValue(), '2')
    assert.equal(await admin.getByLabel('运单号', { exact: true }).inputValue(), 'SF202612173309')
    await shot(admin, 'recognized')
    // Exercise the capture UI and its JPEG encode using a synthetic camera.
    await admin.evaluate(() => {
      const img = document.querySelector('.photo img')
      const canvas = document.createElement('canvas')
      canvas.width = img.naturalWidth
      canvas.height = img.naturalHeight
      const ctx = canvas.getContext('2d')
      ctx.drawImage(img, 0, 0)
      navigator.mediaDevices.getUserMedia = async () => {
        const source = canvas.captureStream(10)
        const timer = setInterval(() => {
          if (!source.active) clearInterval(timer)
          else ctx.drawImage(canvas, 0, 0)
        }, 100)
        return source
      }
    })
    await btn(admin, '拍摄面单').click()
    await admin.waitForFunction(() => document.querySelector('video')?.videoWidth)
    await btn(admin, '拍照识别').click()
    await admin.waitForFunction(
      () => document.querySelector('input[placeholder="手机号"]')?.value === '17000000002',
      undefined,
      { timeout: 52000 },
    )
    assert.equal(await admin.getByLabel('绑定学生').inputValue(), '2')
    assert.equal(await admin.getByLabel('运单号', { exact: true }).inputValue(), 'SF202612173309')
    const no = 'SF' + Date.now()
    await admin.getByLabel('运单号', { exact: true }).fill(no)
    await btn(admin, '确认入库').click()
    await btn(admin, '查看货架').click()
    await admin.locator('.inventory .found').getByText(no).waitFor()
    await admin.locator('.stage canvas').waitFor()
    await admin.waitForTimeout(900)
    await shot(admin, 'found')
    console.log('PASS Vision label and simulated camera, account match, storage and camera target')
  } else await visit(admin, 'warehouse')
  await btn(admin, '漫游').click()
  await admin.locator('.stage canvas').press('w')
  await btn(admin, '退出漫游').click()
  await btn(admin, '编辑布局').click()
  const modal = admin.getByRole('dialog')
  await modal.locator('.places button').first().dragTo(modal.locator('.places button').nth(1))
  await btn(modal, '新增货架').click()
  await btn(modal, '保存布局').click()
  await modal.waitFor({ state: 'hidden' })
  await admin.getByLabel('选择货架').selectOption({ label: 'F01' })
  await btn(admin, '盘点').click()
  await modal.locator('textarea').fill('EXTRA-123456')
  await btn(modal, '生成盘点报告').click()
  await modal
    .getByText(/多出 1 件/)
    .first()
    .waitFor()
  await admin.keyboard.press('Escape')
  await btn(admin, '编辑布局').click()
  await btn(modal, '移除空架').click()
  await btn(modal, '保存布局').click()
  await modal.waitFor({ state: 'hidden' })
  console.log('PASS walk, move racks, add/remove, inventory variance')
  await visit(student, 'home')
  await btn(student, '账户菜单').click()
  await btn(student, '切换为学生').click()
  await student.locator('.tickets').waitFor()
  await visit(student, 'queue')
  await btn(student, '全选').click()
  await student.locator('.dates button').nth(1).click()
  await student.locator('.dates button.on').filter({ hasText: '明天' }).waitFor()
  await student.locator('.suggestion').click()
  await btn(student, '确认预约').click()
  await student.getByText('电子取号凭证').waitFor()
  await shot(student, 'pass')
  await btn(student, '取消预约').click()
  await btn(student, '全选').click()
  await btn(student, '现场取号').click()
  await student.getByText('排队中', { exact: true }).waitFor()
  await visit(admin, 'queue')
  await btn(admin, '语音播报开').click()
  await btn(admin, '呼叫下一位').click()
  await student.getByText('请到服务台', { exact: true }).waitFor()
  await shot(admin, 'called')
  await admin.locator('.visit .link').click()
  await admin.locator('.trail').waitFor()
  await admin.locator('.stage canvas').waitFor()
  await admin.waitForTimeout(1300)
  await shot(admin, 'trail')
  await visit(admin, 'queue')
  await btn(admin, '结束服务').click()
  await student.locator('.stub').waitFor({ state: 'hidden' })
  console.log('PASS multi-parcel booking, cancellation, live ticket, call, picking route and completion')
  await visit(admin, 'assistant')
  assert.match(await ask('帮我生成最近一周运营报告'), /七天业务简报/)
  await admin.locator('.bars').waitFor()
  if (process.env.QIDI_SHOTS) {
    await admin.locator('.toast').waitFor({ state: 'hidden' })
    await admin.locator('.thread').evaluate((el) => (el.scrollTop = 0))
    await shot(admin, 'chat')
  }
  await ask('帮我找出超过三天没有取的顺丰快递')
  await admin.locator('.package').first().waitFor()
  await ask('给这些包裹拟定催取提醒')
  await admin.getByRole('button', { name: /核对提醒/ }).click()
  await modal.locator('.targets label').first().waitFor()
  await btn(modal, '取消').click()
  await btn(admin, '新对话').click()
  await btn(admin, '历史对话').click()
  await modal.locator('.session button').first().click()
  await admin.locator('.thread small').filter({ hasText: '历史快照' }).first().waitFor()
  assert.equal(await admin.getByRole('button', { name: /核对提醒/ }).count(), 0)
  await btn(admin, '切换外观').click()
  await btn(admin, '深色模式').click()
  assert.equal(await admin.locator('html').getAttribute('data-theme'), 'dark')
  await admin.reload()
  assert.equal(await admin.locator('html').getAttribute('data-theme'), 'dark')
  assert.deepEqual(errors, [])
  console.log('PASS stream, trend chart, parcel cards, reminder preview, session restore, saved theme')
} catch (e) {
  console.log(
    errors,
    'admin',
    (await admin.locator('body').innerText()).slice(-510),
    'student',
    (await student.locator('body').innerText()).slice(-210),
  )
  throw e
} finally {
  await b.close()
}
