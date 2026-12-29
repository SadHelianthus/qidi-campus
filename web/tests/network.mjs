// Independent browser sessions on a disposable database, never the user's demo.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { mkdir } from 'node:fs/promises'
const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.notEqual(origin.port, '8787')
const browser = await chromium.launch()
const errors = [],
  pages = []
const suffix = String(Date.now()).slice(-8)
const click = (p, name) => p.getByRole('button', { name, exact: true }).click()
const dialog = (p) => p.locator('dialog[open]')
const confirm = async (p) => {
  await click(dialog(p), '确认')
  await dialog(p).waitFor({ state: 'hidden' })
}
const shot = async (p, key) => {
  if (!process.env.QIDI_SHOTS) return
  await p.mouse.move(0, 0)
  await p.locator('.toast').first().waitFor({ state: 'hidden' })
  await p.waitForTimeout(400)
  await p.screenshot({ path: '../target/ops/' + key + '.png', animations: 'disabled' })
}
const login = async (username, mobile = false) => {
  const p = await browser.newPage({
    viewport: mobile ? { width: 390, height: 844 } : { width: 1340, height: 910 },
  })
  p.setDefaultTimeout(7000)
  pages.push(p)
  p.on('pageerror', (e) => errors.push(e.message))
  p.on('response', (r) => {
    if (r.status() >= 400) errors.push([r.status(), r.url()])
  })
  const session = await (await p.request.get(origin.origin + '/api/session')).json()
  assert.equal(session.demo, true)
  const r = await p.request.post(origin.origin + '/api/session', {
    data: { username, password: username + '123' },
  })
  assert.equal(r.status(), 200)
  await p.goto(origin.origin + '/#network')
  await p.locator('.network .scene').waitFor()
  return p
}
try {
  await mkdir('../target/ops', { recursive: true })
  const a = await login('admin')
  const s = await login('student', true)
  await click(a, '新增站点')
  await dialog(a).getByLabel('校区').fill('西校区')
  await dialog(a).getByLabel('站点名称').fill('松苑驿站')
  await confirm(a)
  await a.waitForFunction(() => document.querySelector('.scene select')?.value !== '1')
  const branch = await a.locator('.scene select').inputValue()
  for (const role of ['manager', 'driver', 'courier']) {
    await click(a, '创建员工')
    const d = dialog(a)
    await d.getByLabel('岗位').selectOption(role)
    await d.getByLabel('员工姓名').fill({ manager: '李站长', driver: '孙明', courier: '王晓航' }[role])
    await d.getByLabel('登录账号').fill(role + suffix)
    await d.getByLabel('初始密码').fill(role + suffix + '123')
    await confirm(a)
  }
  const m = await login('manager' + suffix)
  const d = await login('driver' + suffix, true)
  const c = await login('courier' + suffix)
  const tracking = 'SF' + suffix
  const row = (p, n) => p.locator('.work article').filter({ hasText: tracking + n })
  const csv = [1, 2, 3].map((n) => tracking + n + ',顺丰速运,student').join('\n')
  await click(c, '批量交接')
  await dialog(c)
    .getByLabel('导入 CSV')
    .setInputFiles({
      name: 'manifest.csv',
      mimeType: 'text/csv',
      buffer: Buffer.from('运单号,快递公司,学生账号\n' + csv),
    })
  await dialog(c)
    .locator('textarea')
    .evaluate((el) => el.focus())
  await c.waitForFunction(() => document.querySelector('#job textarea').value.includes('student'))
  await confirm(c)
  await click(m, '到站交接')
  await click(m, '确认入库')
  await confirm(m)
  await row(s, 1).waitFor()
  await click(row(s, 1), '送到宿舍')
  await dialog(s).getByLabel('宿舍楼及房间号').fill('松苑 2 栋 201')
  await confirm(s)
  await click(row(d, 1), '接单')
  await confirm(d)
  await shot(d, 'driver')
  await click(row(d, 1), '标记送达')
  await confirm(d)
  await click(row(s, 1), '确认签收')
  await confirm(s)
  await row(s, 1).getByText('已完成').waitFor()
  console.log('PASS staff accounts, branch, CSV receipt, SSE sync, delivery, signature')
  await click(row(m, 2), '存柜')
  await confirm(m)
  await m.locator('.doors .used').first().click()
  await dialog(m).locator('img').waitFor()
  const qr = await dialog(m).locator('img').getAttribute('src')
  await click(dialog(m), '关闭')
  await shot(m, 'locker')
  await click(s, '智能快递柜')
  await click(row(s, 2), '扫码开柜')
  await dialog(s)
    .locator('input[type=file]')
    .setInputFiles({
      name: 'qr.png',
      mimeType: 'image/png',
      buffer: Buffer.from(qr.split(',')[1], 'base64'),
    })
  await click(row(s, 2), '关门签收')
  await confirm(s)
  await row(s, 2).getByText('已完成').waitFor()
  await click(m, '在库包裹')
  await click(row(m, 3), '调拨')
  await dialog(m).getByLabel('接收站点').selectOption('1')
  await confirm(m)
  await a.locator('.scene select').selectOption('1')
  await click(a, '跨站调拨')
  await click(row(a, 3), '接收入库')
  await confirm(a)
  await click(s, '在库包裹')
  await click(row(s, 3), '轨迹')
  await dialog(s).getByText('调拨已接收').waitFor()
  await shot(s, 'timeline')
  await click(dialog(s), '关闭')
  await click(s, '新建工单')
  await dialog(s).getByLabel('所属站点').selectOption(branch)
  await dialog(s).getByLabel('问题描述').fill('请问取件点在哪里？')
  await confirm(s)
  await click(s, '在线工单')
  await click(m, '在线工单')
  await click(m, '办结')
  await dialog(m).getByLabel('处理说明').fill('松苑一号楼旁，西门入口。')
  await confirm(m)
  await click(s, '评价')
  await click(dialog(s), '5 分')
  await confirm(s)
  await s.getByText('5 分', { exact: true }).waitFor()
  await shot(s, 'ticket')
  console.log('PASS scanned QR, locker checkout, transfer, trace, ticket rating')
  for (const p of pages)
    assert.equal(await p.evaluate(() => document.documentElement.scrollWidth - innerWidth), 0)
  await a.goto(origin.origin + '/#system')
  await click(a, '立即备份')
  const manual = a.locator('.backups .row').filter({ hasText: '手动备份' }).first()
  const [download] = await Promise.all([a.waitForEvent('download'), manual.getByText('导出').click()])
  await a.locator('input[type=file]').setInputFiles(await download.path())
  await a.getByText('已导入', { exact: true }).first().waitFor()
  await a.evaluate(() => navigator.serviceWorker.ready)
  assert.deepEqual(errors, [])
  console.log('PASS backup/export/reimport and service worker')
} catch (e) {
  for (const p of pages) console.log((await p.locator('body').innerText()).slice(-340))
  console.log(errors)
  throw e
} finally {
  await browser.close()
}
