// Creates synthetic accounts and completes an actual two-parcel pickup.
// Run only on a disposable, seeded local station.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
import { suggest } from '../src/studentTiming.ts'

// A Monday at 09:00 Beijing time. Queue + walk both ways must fit between classes.
const at = Date.parse('2026-11-23T01:00:00Z')
const desk = { opens: 510, closes: 1200, waiting: 2, minutes: 3 }
const lesson = [{ weekday: 1, start: 567, end: 630 }]
assert.equal(suggest(at, 10, desk, lesson).departure, 630)
assert.equal(suggest(at, 10, { ...desk, waiting: 0 }, lesson).departure, 540)
assert.equal(suggest(at, 10, { ...desk, closes: 551 }, []).day, 1)
assert.equal(
  suggest(
    at,
    10,
    desk,
    Array.from({ length: 7 }, (_, weekday) => ({ weekday, start: 0, end: 1440 })),
  ),
  undefined,
)
const { origin, hostname, port } = new URL(process.env.QIDI_URL)
assert.equal(hostname, '127.0.0.1')
assert.ok(port && port !== '8787')
const browser = await chromium.launch({ args: ['--enable-unsafe-swiftshader'] })
const errors = []
const calls = []
async function open(username, register = false) {
  const p = await browser.newPage({
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    locale: 'zh-CN',
    reducedMotion: 'reduce',
  })
  p.setDefaultTimeout(12500)
  p.on('pageerror', (e) => errors.push(e.message))
  p.on('request', (r) => {
    if (username === 'student') calls.push(new URL(r.url()).pathname)
  })
  const data = {
    username,
    password: username + '123',
    ...(register ? { phone: '17000000816', name: '测试学生' } : {}),
  }
  const login = await p.request.post(origin + (register ? '/api/register' : '/api/session'), { data })
  assert.ok(login.ok())
  await p.goto(origin + '/#home')
  return p
}
const click = (p, name) => p.getByRole('button', { name, exact: true }).click()
const close = async (p) => {
  await p.keyboard.press('Escape')
  await p.locator('dialog[open]').waitFor({ state: 'detached' })
}
async function check(p) {
  for (const width of [320, 390, 768, 1320, 390]) {
    await p.setViewportSize({ width, height: 844 })
    await p.waitForTimeout(70)
    assert.deepEqual(
      await p.evaluate(() => {
        const nodes = document.querySelectorAll(
          'html,dialog[open],.student-life,.life-tools,.calendar,.plan,.board,.wallet .heading,.bundle',
        )
        return Array.from(nodes)
          .filter((n) => n.scrollWidth > n.clientWidth + 2)
          .map((n) => [n.className, n.scrollWidth, n.clientWidth])
      }),
      [],
      String(width),
    )
  }
}
async function shot(p, key) {
  if (process.env.QIDI_STUDENT_SHOTS) await p.screenshot({ path: '../target/studentplus/' + key + '.png' })
}
try {
  const s = await open('student')
  const heading = s.locator('.student-life')
  await heading.waitFor()
  await s.getByRole('button', { name: '合并取件' }).waitFor()
  const { parcels } = await (await s.request.get(origin + '/api/student/activity')).json()
  const stored = parcels.filter((p) => p.status === 'stored' && p.pickupCode && p.siteId === 1)
  assert.equal(stored.length, 2)
  assert.ok(calls.includes('/api/student/activity'))
  assert.ok(!calls.includes('/api/queue'))
  await check(s)
  await heading.scrollIntoViewIfNeeded()
  await shot(s, 'life')
  await click(s, '地点课表')
  await s.getByLabel('常用出发地').selectOption({ label: '图书馆' })
  await click(s, '收藏地点')
  await click(s, '添加课程')
  await click(s, '添加课程')
  await s.getByText('与已有课程时段重叠').waitFor()
  await check(s)
  await shot(s, 'plan')
  await close(s)
  await click(s, '地点课表')
  assert.equal(await s.getByLabel('常用出发地').inputValue(), '图书馆')
  await click(s, '查看步行路线')
  await s.locator('.walk .leg').first().waitFor()
  assert.equal(await s.locator('.walk select').first().inputValue(), '图书馆')
  await s.goto(origin + '/#home')
  await s.locator('.tickets').waitFor()
  assert.equal(await s.locator('.ticket[tabindex="0"] strong').textContent(), '••••••')
  await click(s, '显示取件码')
  assert.equal(await s.locator('.ticket[tabindex="0"] strong').textContent(), stored[0].pickupCode)
  await s.locator('.ticket[tabindex="0"]').click()
  await s.getByAltText('取件二维码').waitFor()
  await s.evaluate(() => window.dispatchEvent(new Event('pagehide')))
  await s.locator('dialog[open]').waitFor({ state: 'detached' })
  assert.equal(await s.locator('.ticket[tabindex="0"] strong').textContent(), '••••••')
  await click(s, '地点课表')
  await click(s, '移除课程')
  await click(s, '取消收藏')
  await close(s)
  console.log('PASS favorites, weekly classes, route handoff, code masking and five layouts')
  await click(s, '失物招领')
  await click(s, '登记')
  await click(s, '我捡到了')
  await check(s)
  await shot(s, 'lost')
  await click(s, '发布登记')
  await s.getByText('招领 · 纸箱').first().waitFor()
  const other = await open('life_test', true)
  await click(other, '失物招领')
  await click(other, '申请认领')
  await other.getByLabel('核对线索').fill('蓝色胶带')
  await click(other, '提交线索')
  await other.getByText('已提交线索，等待核对').waitFor()
  await s.getByText('蓝色胶带').waitFor()
  await click(s, '确认线索')
  await click(s, '确认并结束')
  await s.getByText('已确认线索，请到站核对').waitFor()
  await other.getByText('已确认线索，请到站核对').waitFor()
  await click(s, '登记')
  await click(s, '发布登记')
  await click(s, '撤回登记')
  await click(s, '确定撤回')
  await s.getByText('寻物 · 纸箱').waitFor({ state: 'detached' })
  await close(s)
  await other.close()
  console.log('PASS private claim, two-student confirmation, withdrawal and live refresh')
  const day = new Date(Date.now() + 8 * 3600 * 1000).toISOString().slice(0, 10)
  const join = await s.request.post(origin + '/api/queue', {
    data: { site: 1, parcels: stored.map((p) => p.id), day },
  })
  assert.ok(join.ok())
  await s.locator('.island').getByText('排队中').waitFor()
  await s.getByText(/即将叫号，请准备取件/).waitFor()
  await click(s, '取件日历')
  await s.locator('.calendar').waitFor()
  await s
    .getByRole('button', { name: day + ' 已预约', exact: false })
    .or(s.locator('.calendar button[aria-pressed=true] .book'))
    .first()
    .waitFor()
  await click(s, '上个月')
  await click(s, '今天')
  await check(s)
  await shot(s, 'calendar')
  await close(s)
  console.log('PASS SSE queue reminder and collection calendar')
  await click(s, '合并取件')
  await click(s, '生成合并码')
  const image = s.getByAltText('合并取件二维码')
  await image.waitFor()
  const qr = await image.getAttribute('src')
  await s.evaluate(() => window.dispatchEvent(new Event('pagehide')))
  await image.waitFor({ state: 'detached' })
  const admin = await open('admin')
  await admin.setViewportSize({ width: 1360, height: 900 })
  await click(admin, '取件核验')
  await admin
    .locator('dialog input[type=file]')
    .setInputFiles({
      name: 'group.png',
      mimeType: 'image/png',
      buffer: Buffer.from(qr.split(',')[1], 'base64'),
    })
  await admin.getByText('请核对以下 2 件包裹并一并交付').waitFor()
  for (const p of stored) await admin.locator('.bundle').getByText(p.tracking, { exact: false }).waitFor()
  await click(admin, '确认合并取件')
  await s.getByText('目前没有待取包裹').waitFor()
  await click(s, '取件日历')
  await s.getByText(/件已取/).waitFor()
  assert.equal((await s.locator('.plan .event').count()) >= 2, true)
  assert.deepEqual(errors, [])
  console.log('PASS wallet QR generation, scan, atomic review, two-parcel pickup and same-day history')
} finally {
  await browser.close()
}
