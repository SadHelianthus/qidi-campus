// Run against a disposable demo database. Leaves one new student for each run.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const url = new URL(process.env.QIDI_URL || 'http://127.0.0.1:8789')
assert.equal(url.hostname, '127.0.0.1', '请使用本机临时演示库')
const browser = await chromium.launch()
const button = (root, name) => root.getByRole('button', { name, exact: true })

async function transact(control, method, path, expected = 200) {
  const [response] = await Promise.all([
    control
      .page()
      .waitForResponse(
        (res) => new URL(res.url()).pathname === '/api' + path && res.request().method() === method,
      ),
    control.click(),
  ])
  const body = await response.json()
  assert.equal(response.status(), expected, JSON.stringify(body))
  return body
}

try {
  const mobile = await browser.newPage({ viewport: { width: 390, height: 844 } })
  const admin = await browser.newPage({ viewport: { width: 1440, height: 960 } })
  const errors = []
  for (const page of [mobile, admin]) {
    page.setDefaultTimeout(10000)
    page.on('pageerror', (e) => errors.push(e.message))
  }
  const session = await mobile.request.get(new URL('/api/session', url).href)
  assert.equal((await session.json()).demo, true, '请使用临时演示数据库')
  const mobileDialog = mobile.getByRole('dialog')
  const dialog = admin.getByRole('dialog')
  const username = 'student_' + Date.now()
  const title = '测试营业时间调整 ' + username
  const dorm = '松苑 3 栋 402'
  const password = 'Example-Student-1'
  const updatedPassword = 'Example-Student-2'

  // The first visit on a demo database signs in as the station administrator.
  await mobile.goto(url.href)
  await button(mobile, '账户菜单').click()
  await transact(button(mobile, '退出登录'), 'DELETE', '/session')
  await button(mobile, '注册学生账号').click()
  const fields = { username, name: '顾同学', phone: '17000000198', password, confirmation: password }
  for (const [name, value] of Object.entries(fields)) {
    await mobile.locator('input[name=' + name + ']').fill(value)
  }
  const { user } = await transact(button(mobile, '注册并登录'), 'POST', '/register', 201)
  assert.equal(user.role, 'student')
  await button(mobile, '账户菜单').click()
  await button(mobile, '个人设置').click()
  await mobile.getByLabel('所在楼栋').fill(dorm)
  const profile = await transact(button(mobile, '保存修改'), 'PATCH', '/profile')
  assert.equal(profile.dorm, dorm)
  await button(mobile, '修改密码').click()
  await mobileDialog.getByLabel('原密码').fill(password)
  await mobileDialog.getByLabel('新密码', { exact: true }).fill(updatedPassword)
  await mobileDialog.getByLabel('确认新密码').fill(updatedPassword)
  await transact(button(mobileDialog, '确认修改'), 'PATCH', '/password')
  await mobileDialog.waitFor({ state: 'hidden' })

  // Publish from the other browser context. The student opens the notification on mobile.
  await admin.goto(url.href)
  await button(admin, '更多功能').click()
  await button(admin.locator('nav'), '驿站公告').click()
  await button(admin, '发布公告').click()
  await dialog.getByLabel('公告分类').selectOption('schedule')
  await dialog.getByLabel('标题').fill(title)
  await dialog.getByLabel('正文').fill('本周六上午十点营业。')
  const notice = await transact(button(dialog, '确认发布'), 'POST', '/notices', 201)
  assert.equal(notice.category, 'schedule')
  await mobile.reload()
  await button(mobile, '消息通知，1 条未读').click()
  await button(mobile, '查看全部消息').click()
  await mobile.getByLabel('按消息类型筛选').selectOption('notice')
  const item = mobile.locator('.inbox .item').filter({ hasText: title })
  await button(item, '标为已读').click()
  await button(mobile, '消息通知，0 条未读').waitFor()
  await mobile.reload()
  await button(mobile, '已读').click()
  await item.getByText(title, { exact: true }).click()
  await mobileDialog.getByText('本周六上午十点营业。').waitFor()
  assert.equal(await button(mobileDialog, '编辑').count(), 0)

  // Editing an announcement makes the corresponding notification unread again.
  await admin.locator('.bulletin').filter({ hasText: title }).click()
  await button(dialog, '编辑').click()
  await dialog.getByLabel('正文').fill('本周六上午九点营业。')
  await transact(button(dialog, '保存修改'), 'PATCH', '/notices/' + notice.id)
  await mobile.reload()
  await button(mobile, '消息通知，1 条未读').click()
  const popover = mobile.locator('.inbox-pop')
  await popover.getByText('本周六上午九点营业。').waitFor()
  await transact(button(popover, '全部已读'), 'PATCH', '/messages')
  await button(mobile, '消息通知，0 条未读').waitFor()
  await popover.getByText(title, { exact: true }).click()
  await mobileDialog.getByText('本周六上午九点营业。').waitFor()
  await admin.locator('.bulletin').filter({ hasText: title }).click()
  await button(dialog, '删除公告').click()
  await transact(button(dialog, '确认删除'), 'DELETE', '/notices/' + notice.id)
  await dialog.waitFor({ state: 'hidden' })
  await mobile.reload()
  await mobile.getByLabel('搜索公告').fill(title)
  await mobile.getByText('暂无匹配的公告').waitFor()

  // Disabling the account must terminate its active session. Re-enable and check persistence.
  await button(admin, '更多功能').click()
  await button(admin.locator('nav'), '用户管理').click()
  await admin.getByLabel('搜索用户').fill(username)
  const row = admin.locator('.directory tbody tr').filter({ hasText: username })
  await row.getByText('松苑 3 栋 ···').waitFor()
  assert.equal(await row.getByText(dorm).count(), 0)
  assert.equal(await row.getByText(fields.phone).count(), 0)
  await button(row, '详情').click()
  await dialog.getByText(dorm).waitFor()
  await dialog.getByText(fields.phone).waitFor()
  await dialog.locator('footer').getByRole('button', { name: '关闭' }).click()
  await dialog.waitFor({ state: 'hidden' })
  await button(row, '停用').click()
  await transact(button(dialog, '确认停用'), 'PATCH', '/users/' + user.id)
  await mobile.reload()
  await mobile.getByLabel('用户名').fill(username)
  await mobile.getByLabel('密码', { exact: true }).fill(updatedPassword)
  await transact(button(mobile, '登录'), 'POST', '/session', 403)
  await mobile.getByRole('alert').filter({ hasText: '已停用' }).waitFor()
  await button(admin, '已停用').click()
  await button(row, '启用').click()
  await transact(button(dialog, '确认启用'), 'PATCH', '/users/' + user.id)
  const restored = await transact(button(mobile, '登录'), 'POST', '/session')
  assert.equal(restored.user.id, user.id)
  assert.equal(restored.user.dorm, dorm)
  await button(mobile, '账户菜单').waitFor()
  assert.deepEqual(errors, [])
  console.log('账号与消息通过。已验证注册、资料、改密、公告、消息已读、停用与恢复登录。')
} finally {
  await browser.close()
}
