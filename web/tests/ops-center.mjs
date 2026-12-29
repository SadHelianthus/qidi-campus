// Only use this against a fresh local demo. Sending prompts writes chat history.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'

const { hostname, port, origin } = new URL(process.env.QIDI_URL)
assert.equal(hostname, '127.0.0.1')
assert.ok(port && port !== '8787')
const b = await chromium.launch()
const p = await b.newPage({ viewport: { width: 1440, height: 960 }, reducedMotion: 'reduce' })
const endpoint = origin + '/api/insights/center'
const errors = []
p.on('pageerror', (e) => errors.push(e.message))
p.setDefaultTimeout(15000)
const studio = p.locator('.studio')
const button = (name, root = p) => root.getByRole('button', { name, exact: true })
const click = (name, root = p) => button(name, root).click()
async function download() {
  const [file] = await Promise.all([p.waitForEvent('download'), click('下载全校日报')])
  return readFile(await file.path(), 'utf8')
}
async function checkWidths() {
  for (const width of [320, 390, 650, 760, 865, 1010, 1280, 1440]) {
    await p.setViewportSize({ width, height: 844 })
    await p.emulateMedia({ colorScheme: width % 3 === 0 ? 'dark' : 'light' })
    await p.waitForTimeout(90)
    assert.deepEqual(
      await p.evaluate(() =>
        Array.from(
          document.querySelectorAll('html,.studio,.studio-top,.digest,.bars,.line,.ask-box,.split'),
        )
          .filter((el) => el.scrollWidth > el.clientWidth + 1)
          .map((el) => el.className),
      ),
      [],
      'overflow at ' + width,
    )
  }
}
try {
  const student = await b.newContext()
  assert.equal((await student.request.get(endpoint)).status(), 401)
  assert.ok(
    (
      await student.request.post(origin + '/api/session', {
        data: { username: 'student', password: 'student123' },
      })
    ).ok(),
  )
  assert.equal((await student.request.get(endpoint)).status(), 403)
  assert.equal(
    (
      await student.request.post(origin + '/api/assistant', {
        data: { question: '预计明天下午各站到件量和排班缺口' },
      })
    ).status(),
    403,
  )
  await student.close()
  await p.goto(origin + '/#insights')
  await click('智能运营')
  await studio.locator('.staff').waitFor()
  const report = await (await p.request.get(endpoint)).json()
  assert.equal(report.sites.length, 6)
  assert.doesNotMatch(
    JSON.stringify(report),
    /"(pickupCode|recipient|recipientId|phone|username|tracking|email|shelf|owner|employee|room|address)"/,
  )
  assert.equal(await studio.locator('.staff article').count(), report.sites.length)
  assert.equal(await studio.locator('.bars button').count(), 14)
  const sum = report.sites.reduce((n, s) => n + s.daily[0].received, 0)
  assert.equal(Number((await studio.locator('.main-stat strong').textContent()).replace(/,/g, '')), sum)
  assert.ok(report.sites[0].forecast.samples >= 14)
  for (const s of report.sites) {
    if (s.forecast.samples < 14) assert.equal(s.forecast.total, null)
    if (s.forecast.afternoon !== null) assert.ok(s.forecast.afternoon <= s.forecast.total)
    if (s.forecast.peak) {
      const { needed, scheduled, gap } = s.forecast.peak
      assert.equal(gap, Math.max(0, needed - scheduled))
    }
    for (const day of s.daily)
      assert.equal(day.net, day.received + day.incoming - day.picked - day.closed - day.outgoing)
  }
  await checkWidths()
  await click('分析依据')
  await p.locator('dialog .source').waitFor()
  await p.keyboard.press('Escape')
  const text = await download()
  assert.match(text, /当前预警与跟进建议/)
  assert.match(text, /到件与排班建议/)
  assert.doesNotMatch(text, /<script|<iframe/)
  await studio.locator('.bars button').nth(1).click()
  assert.ok((await studio.locator('.archive h2').textContent()).includes(report.sites[0].daily[1].date))
  const prior = await download()
  assert.match(prior, /当日复核建议/)
  assert.doesNotMatch(prior, /当前预警|排班建议/)
  await click('回到今天')
  const trend = report.sites[0]
  await click('预测与排班')
  const answer = p.locator('.thread .answer').first()
  await answer.waitFor()
  const result = await answer.innerText()
  assert.ok(result.includes('全天约 ' + trend.forecast.total + ' 件'))
  assert.ok(result.includes('样本不足'))
  await click('查看全校日报和排班建议')
  await click(trend.name + '明日排班')
  assert.equal(await p.getByLabel('排班起始日期').inputValue(), report.tomorrow)
  await p.goto(origin + '/#assistant')
  await click('智能运营')
  await studio.locator('.station').nth(2).click()
  assert.equal(await p.getByLabel('洞察站点').inputValue(), String(report.sites[2].id))
  await click('智能运营')
  await studio.locator('.transport .scroll-list button').first().click()
  await p.locator('.lab').waitFor()
  const updated = await (await p.request.get(endpoint)).json()
  assert.deepEqual(updated.stock, report.stock)
  assert.deepEqual(errors, [])
  console.log(
    'PASS admin-only aggregated forecasts, read-only routing, staffing handoff, historical and live reports, assistant and 8 layouts',
  )
} finally {
  await b.close()
}
