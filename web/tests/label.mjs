// Generate a fictitious local exercise label with a valid Code 128 barcode.
import { chromium } from 'playwright'
import { writeFile } from 'node:fs/promises'
const b = await chromium.launch(),
  p = await b.newPage()
await p.addScriptTag({ path: 'node_modules/jsbarcode/dist/JsBarcode.all.min.js' })
const data = await p.evaluate(() => {
  const c = document.createElement('canvas'),
    ctx = c.getContext('2d')
  c.width = 1200
  c.height = 850
  ctx.fillStyle = 'white'
  ctx.fillRect(0, 0, 1200, 850)
  const bar = document.createElement('canvas')
  JsBarcode(bar, 'SF202612173309', { format: 'CODE128', width: 5, height: 140, displayValue: false })
  ctx.drawImage(bar, (1200 - bar.width) / 2, 144)
  ctx.fillStyle = '#172839'
  ctx.font = 'bold 50px PingFang SC'
  ctx.fillText('顺丰速运', 70, 94)
  ctx.font = '34px PingFang SC'
  ctx.fillText('教学示例 · 无物流效力', 789, 94)
  ctx.font = '44px PingFang SC'
  ;['运单号：SF202612173309', '收件人：陈思远', '电话：17000000002', '地址：同大公寓 3 栋 412'].forEach(
    (s, i) => ctx.fillText(s, 82, 385 + 107 * i),
  )
  for (const y of [120, 431, 780]) ctx.fillRect(62, y, 1076, 3)
  return c.toDataURL().split(',')[1]
})
await writeFile('public/sample-waybill.png', Buffer.from(data, 'base64'))
await b.close()
