// Run only against the isolated HTTPS fixture created by scripts/test-phone.sh.
import { chromium } from 'playwright'
import assert from 'node:assert/strict'
const origin = new URL(process.env.QIDI_PHONE_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.equal(origin.protocol, 'https:')
assert.ok(process.env.SPKI)
const b = await chromium.launch({ args: ['--ignore-certificate-errors-spki-list=' + process.env.SPKI] })
try {
  const p = await b.newPage({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true })
  const a = await b.newPage()
  const errors = []
  for (const page of [a, p]) {
    page.setDefaultTimeout(8000)
    page.on('pageerror', (e) => errors.push(e.message))
  }
  async function post(page, path, data, expected) {
    const r = await page.evaluate(
      async ({ url, data }) => {
        const r = await fetch(url, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(data),
        })
        return { status: r.status, body: await r.json() }
      },
      { url: '/api/' + path, data },
    )
    assert.equal(r.status, expected, JSON.stringify(r.body))
    return r.body
  }
  await Promise.all([a.goto(origin.href), p.goto(origin.href)])
  const user = await post(
    a,
    'session',
    { username: 'admin', password: process.env.QIDI_ADMIN_PASSWORD },
    200,
  )
  assert.equal(user.demo, false)
  assert.equal(user.user.role, 'admin')
  assert.ok((await a.context().cookies()).some((c) => c.secure && c.httpOnly))
  const stamp = String(Date.now())
  const student = await post(
    p,
    'register',
    {
      name: '联动学生',
      username: 'phone' + stamp,
      password: 'test-only-password',
      phone: '170' + stamp.slice(-8),
    },
    201,
  )
  assert.equal(await p.evaluate(() => performance.getEntriesByType('navigation')[0].nextHopProtocol), 'h2')
  await p.reload()
  await p.goto(origin.href + '#network')
  await p.locator('.network .scene').waitFor()
  await p.waitForFunction(() => navigator.serviceWorker.controller !== null)
  await p.waitForTimeout(500)
  const tracking = 'TLS' + stamp
  await post(
    a,
    'parcels',
    { recipientId: student.user.id, tracking, carrier: '顺丰速运', shelf: 'auto:S' },
    201,
  )
  await p.locator('.network .work article').filter({ hasText: tracking }).waitFor()
  const cached = await p.evaluate(async () =>
    Promise.all(
      (await caches.keys()).map(async (key) =>
        (await (await caches.open(key)).keys()).map((req) => new URL(req.url).pathname),
      ),
    ),
  )
  assert.deepEqual(cached.flat().sort(), ['/app-192.png', '/offline.html'])
  await p.context().setOffline(true)
  await p.reload()
  await p.getByText('暂时无法连接驿站').waitFor()
  await p.context().setOffline(false)
  await p.getByText('重新连接').click()
  await p.waitForFunction(() => !!document.querySelector('#app'))
  assert.deepEqual(errors, [])
  console.log('PASS HTTPS h2, secure session, desktop → mobile SSE, offline page and reconnect')
} finally {
  await b.close()
}
