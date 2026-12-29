// Use a disposable fresh six-site demo. Only the temporary administrator's chat history changes.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.notEqual(origin.port, '8787')
const b = await chromium.launch()
const p = await b.newPage({ viewport: { width: 1440, height: 960 }, reducedMotion: 'reduce' })
const errors = []
p.on('pageerror', (err) => errors.push(err.message))
p.setDefaultTimeout(16000)
const click = (root, name) => root.getByRole('button', { name, exact: true }).click()
const assistant = p.locator('.assistant')
const panel = assistant.locator('.ops').last()
const newQuestion = async (q) => {
  const count = (await panel.count()) ? await assistant.locator('.ops').count() : 0
  await assistant.getByLabel('问题', { exact: true }).fill(q)
  await click(assistant, '发送问题')
  await assistant.locator('.ops').nth(count).waitFor({ timeout: 49000 })
}
const screen = async () =>
  p.waitForFunction(
    () =>
      document.documentElement.scrollWidth <= innerWidth &&
      Array.from(document.querySelectorAll('.ops,.assistant,.analytics,.rank,.assistant header')).every(
        (el) => el.scrollWidth <= el.clientWidth + 1,
      ),
  )
try {
  await p.goto(origin.origin + '/#assistant')
  await assistant.locator('.analytics button').nth(5).waitFor()
  const campus = async () => await (await p.request.get(origin.origin + '/api/campus')).json()
  const { sites, trips } = await campus()
  assert.equal(sites.length, 6)
  await screen()
  await assistant.locator('.analytics button').filter({ hasText: '库存对比' }).click()
  await panel.locator('.rank').nth(5).waitFor()
  assert.match(await panel.locator('.rank').first().innerText(), /申通拼多多驿站/)
  await click(panel, '排队')
  await click(panel, '库位使用率')
  await click(panel, '测算本站调拨')
  await assistant.locator('.plan').waitFor()
  assert.match(await panel.locator('.plan').innerText(), /申通拼多多驿站/)
  await click(panel, '去发出站选件')
  await p.getByLabel('当前站点').waitFor()
  assert.equal(await p.getByLabel('当前站点').inputValue(), '6')
  assert.deepEqual((await campus()).trips, trips)
  await p.goto(origin.origin + '/#assistant')
  await click(assistant, '历史对话')
  await p.getByRole('dialog').locator('.session button').first().click()
  await assistant.locator('.plan').waitFor()
  assert.equal(await assistant.getByRole('button', { name: '去发出站选件' }).count(), 0)
  await click(assistant, '新对话')
  await assistant.getByLabel('助手默认站点').selectOption('3')
  await newQuestion('生成本站运营简报')
  assert.equal(await panel.locator('.rank').count(), 1)
  assert.match(await panel.locator('.rank').innerText(), /菜鸟驿站/)
  await newQuestion('全校哪个站最忙，应该如何排班？')
  assert.equal(await panel.locator('.rank').count(), 6)
  await p.setViewportSize({ width: 320, height: 820 })
  await screen()
  await newQuestion('全校异常原因分析')
  await screen()
  await newQuestion('全校综合研判')
  await screen()
  await click(assistant, '新对话')
  await screen()
  await click(assistant, '常用查询')
  await assistant.locator('.suggestions button').filter({ hasText: '超期提醒' }).waitFor()
  assert.deepEqual(errors, [])
  console.log(
    'PASS operations assistant, scoped analysis, safe transfer preview, history, 320px and fallback',
  )
} finally {
  await b.close()
}
