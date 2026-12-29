// Feed a synthetic recording through a virtual Chromium microphone.
import { chromium } from 'playwright'
import { resolve } from 'node:path'
import assert from 'node:assert/strict'
const origin = new URL(process.env.QIDI_URL)
assert.equal(origin.hostname, '127.0.0.1')
assert.notEqual(origin.port, '8787')
const browser = await chromium.launch({
  args: [
    '--use-fake-device-for-media-stream',
    '--use-fake-ui-for-media-stream',
    '--use-file-for-fake-audio-capture=' + resolve(process.env.QIDI_AUDIO) + '%noloop',
  ],
})
const page = await browser.newPage()
try {
  await page.goto(origin.href + '#assistant')
  await page
    .getByText(/本地千问 · Qwen/)
    .first()
    .waitFor()
  await page.getByRole('button', { name: '语音输入' }).click()
  await page.getByRole('button', { name: '停止录音' }).waitFor({ timeout: 5000 })
  await page.waitForTimeout(3500)
  await page.getByRole('button', { name: '停止录音' }).click()
  await page.waitForFunction(() => document.querySelector('textarea')?.value, undefined, { timeout: 11000 })
  const text = await page.getByLabel('问题', { exact: true }).inputValue()
  assert.match(text, /快递|领取/)
  assert.equal(await page.locator('.answer').count(), 0)
  console.log('PASS offline dictation, no automatic submission', text)
} catch (e) {
  console.log(await page.locator('body').innerText())
  throw e
} finally {
  await browser.close()
}
