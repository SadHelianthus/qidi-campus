// Creates one real transfer on a fresh disposable six-site demo. Never run on the normal service.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { chromium } from 'playwright'

const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.ok(origin.port && origin.port !== '8787', '请使用独立的临时演示库')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const page = await browser.newPage({ viewport: { width: 1440, height: 960 }, reducedMotion: 'reduce' })
page.setDefaultTimeout(16000)
const errors = []
const writes = []
page.on('pageerror', (error) => errors.push(error.message))
const lab = page.locator('.lab')
const modal = page.getByRole('dialog')
const button = (root, name) => root.getByRole('button', { name, exact: true })
const click = (name, root = lab) => button(root, name).click()
const field = (name, root = lab) => root.getByLabel(name, { exact: true })
const campus = async () => {
  const result = await page.request.get(origin.origin + '/api/campus')
  assert.equal(result.status(), 200)
  const data = await result.json()
  return {
    sites: data.sites.map(({ id, used, incoming, outgoing }) => ({ id, used, incoming, outgoing })),
    trips: data.trips,
  }
}
async function layout(width, colorScheme) {
  await page.emulateMedia({ colorScheme })
  await page.setViewportSize({ width, height: width >= 1024 ? 960 : 844 })
  await page.evaluate(() => document.fonts.ready)
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  )
  const overflow = await page.evaluate(() => {
    const targets = [
      document.documentElement,
      ...document.querySelectorAll('.lab .modes, .lab .panel, dialog[open]'),
    ]
    return targets
      .filter((el) => el.scrollWidth > el.clientWidth + 2)
      .map((el) => [el.tagName, el.className, el.scrollWidth, el.clientWidth])
  })
  assert.deepEqual(
    overflow,
    [],
    '调度页面溢出 ' + width + '/' + colorScheme + ': ' + JSON.stringify(overflow),
  )
}
try {
  const session = await page.request.get(origin.origin + '/api/session')
  assert.equal((await session.json()).demo, true, '仅允许临时演示环境')
  const login = await page.request.post(origin.origin + '/api/session', {
    data: { username: 'admin', password: 'admin123' },
  })
  assert.equal(login.status(), 200)
  const start = await campus()
  assert.equal(start.sites.length, 6)
  assert.deepEqual(
    start.sites.map((s) => s.used),
    [246, 55, 55, 23, 19, 48],
    '请为调度测试建立一份全新的演示库',
  )
  assert.equal(start.trips.length, 2)
  page.on('request', (req) => {
    const path = new URL(req.url()).pathname
    if (path.startsWith('/api/') && !['HEAD', 'GET', 'OPTIONS'].includes(req.method())) {
      writes.push({ method: req.method(), path, body: req.postDataJSON() })
    }
  })
  await page.goto(origin.origin + '/#lab')
  await lab
    .locator('.paths article')
    .filter({ hasText: '申通拼多多驿站' })
    .filter({ hasText: '菜鸟驿站' })
    .waitFor()
  assert.equal(await lab.locator('.display strong').innerText(), '6')
  assert.equal(await lab.locator('.meters article').count(), 6)
  await click('计算说明')
  await modal.getByText('两小时模拟', { exact: true }).waitFor()
  await click('关闭', modal)
  await click('协作规则')
  await field('接收站', modal).selectOption('3')
  await modal.getByLabel('仅允许同片区协作').check()
  await click('清空', modal)
  await click('应用规则', modal)
  await lab.getByText('当前规则下暂无可调路线。').waitFor()
  assert.equal(await lab.locator('.display strong').innerText(), '0')
  await click('调整规则')
  await click('恢复全部默认', modal)
  await click('应用规则', modal)
  await button(lab, '选件调拨').waitFor()
  await layout(320, 'light')
  await layout(390, 'dark')
  console.log('PASS six-site recommendation, carrier restrictions and policy reset')

  await click('高峰到件')
  assert.equal(await field('到件增长').inputValue(), '300')
  const delta = lab.locator('.delta')
  await delta.getByText(/累计 400 件/).waitFor()
  assert.equal(await button(lab, '选件调拨').count(), 0)
  const summary = delta.locator('.compare > div').first()
  const [a, b] = await Promise.all([summary.locator('span').innerText(), summary.locator('b').innerText()])
  assert.ok(parseInt(b, 10) > parseInt(a, 10))
  await click('原站处理')
  assert.equal(await button(lab, '原站处理').getAttribute('aria-pressed'), 'true')
  await click('跨站分流')
  await click('播放推演')
  await click('暂停推演')
  await field('推演进度').press('Home')
  await delta.getByText(/累计 0 件/).waitFor()
  await field('推演进度').press('End')
  await delta.getByText(/累计 400 件/).waitFor()
  const [download] = await Promise.all([page.waitForEvent('download'), click('导出报告')])
  assert.match(download.suggestedFilename(), /高峰到件.*\.txt$/u)
  const report = await readFile(await download.path(), 'utf8')
  assert.match(report, /模拟总量 400 件/)
  assert.match(report, /第 120 分钟/)
  assert.ok(report.includes('已入库 ' + parseInt(a, 10) + ' → ' + parseInt(b, 10)))
  assert.match(report, /额外处置费/)
  assert.match(report, /建议路线/)
  assert.doesNotMatch(report, /HB[A-F0-9]{8}\d{4}/)
  for (const [width, theme] of [
    [320, 'dark'],
    [390, 'light'],
    [768, 'light'],
    [1024, 'dark'],
    [1440, 'light'],
  ])
    await layout(width, theme)
  await click('临时停业')
  assert.equal(await field('停业站点').inputValue(), '6')
  await lab
    .locator('.meters article')
    .filter({ hasText: '申通拼多多驿站' })
    .filter({ hasText: '停业' })
    .waitFor()
  await click('人手不足')
  assert.equal(await field('缺员比例').inputValue(), '65')
  await click('暴雨天气')
  assert.equal(await lab.getByLabel('暴雨模式').isChecked(), true)
  await click('自定义')
  await field('常态两小时到件').press('Home')
  await field('到件增长').press('Home')
  await field('缺员比例').press('End')
  await field('停业站点').selectOption('4')
  await field('新到品牌').selectOption({ label: '京东物流' })
  await delta.getByText(/累计 10 件/).waitFor()
  assert.equal(await summary.locator('b').innerText(), '0 件')
  assert.equal(await lab.locator('.paths article').count(), 0)
  assert.deepEqual(await campus(), start)
  assert.deepEqual(writes, [])
  console.log('PASS four scenarios, custom parameters, timeline, report contents and read-only simulation')

  await click('库存调拨')
  await click('选件调拨')
  const submit = button(modal, '确认发起 1 件调拨')
  assert.equal(await submit.isDisabled(), true)
  const box = modal.getByRole('checkbox')
  assert.equal(await box.isDisabled(), true)
  const pick = field('选择调拨件', modal)
  await pick.selectOption({ index: 1 })
  assert.equal(await submit.isDisabled(), true)
  await box.check()
  assert.equal(await submit.isEnabled(), true)
  await pick.selectOption({ index: 2 })
  assert.equal(await box.isChecked(), false)
  assert.equal(await submit.isDisabled(), true)
  await click('取消', modal)
  assert.deepEqual(await campus(), start)
  assert.deepEqual(writes, [])
  await click('选件调拨')
  await pick.selectOption({ index: 1 })
  const parcel = Number(await pick.inputValue())
  await box.check()
  await submit.click()
  await button(lab, '查看调拨单').waitFor()
  assert.deepEqual(writes, [
    { method: 'POST', path: '/api/network', body: { action: 'transfer', site: 6, dest: 3, id: parcel } },
  ])
  const end = await campus()
  assert.deepEqual(
    end.sites.map((s) => s.used),
    start.sites.map((s) => s.used),
  )
  assert.equal(end.sites[5].outgoing, start.sites[5].outgoing + 1)
  assert.equal(end.sites[2].incoming, start.sites[2].incoming + 1)
  assert.equal(end.trips.find((t) => t.site === 6 && t.dest === 3 && t.stage === 'moving')?.count, 1)
  await click('查看调拨单')
  const selector = page.getByLabel('当前站点')
  await selector.waitFor()
  assert.equal(await selector.inputValue(), '3')
  assert.deepEqual(errors, [])
  console.log(
    'PASS manual confirmation, change-of-selection reset, cancellation, single transfer and destination handoff',
  )
} finally {
  await browser.close()
}
