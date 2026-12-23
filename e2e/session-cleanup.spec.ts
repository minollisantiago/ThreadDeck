import { expect, test } from '@playwright/test'
import type { Session, Snapshot } from '../shared/model'

for (const width of [430, 1440]) test(`hidden conversation management, keyboard focus and restore at ${width}px`, async ({ page }) => {
  await page.setViewportSize({ width, height: 1000 })
  const now = Date.now(), day = 86_400_000
  const row = (id: string, patch: Partial<Session> = {}): Session => ({ id, title: `Conversation ${id}`, projectId: 'project', threadId: id, guildId: null, status: 'idle', agentCount: 0, updatedAt: now - 90 * day, activityAt: now - 90 * day, cleanupProtected: false, cleanupCheckedAt: now, ...patch })
  const snapshot: Snapshot = {
    health: 'connected', checkedAt: now, lastSuccessAt: now, attentionAvailable: true, inventoryLimited: false, cleanupAvailable: true, message: null,
    projects: [{ id: 'project', name: 'ThreadDeck', directory: '/fixture', sessions: [row('old'), row('saved'), row('later'), row('working', { status: 'working', agentCount: 1 }), row('queued', { cleanupProtected: true })] }],
  }
  await page.addInitScript(() => {
    localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(['project:saved']))
    localStorage.setItem('threaddeck:later-threads', JSON.stringify(['project:later']))
  })
  await page.route('**/api/events', route => route.abort())
  await page.route('**/api/snapshot', route => route.fulfill({ json: snapshot }))
  await page.route('**/api/chat/info', route => route.fulfill({ json: { protocol: 1, kimakiVersion: '1.4.0', actor: 'local-operator', capabilities: [] } }))
  await page.goto('/')
  const trigger = page.getByRole('button', { name: 'Manage conversations and automatic cleanup' })
  await expect(page.getByRole('button', { name: '1 older conversation hidden · Manage / Restore' })).toBeVisible()
  await trigger.click()
  const dialog = page.getByRole('dialog', { name: 'Manage conversations', exact: true })
  const search = dialog.getByRole('textbox', { name: 'Search managed conversations' })
  await expect(search).toBeFocused()
  await expect(dialog.getByRole('button', { name: 'Restore Conversation old', exact: true })).toBeVisible()
  await expect(dialog.locator('li')).toHaveCount(1)
  await search.fill('missing')
  await expect(dialog.locator('li')).toHaveCount(0)
  await search.fill('old')
  for (let index = 0; index < 12; index++) {
    await page.keyboard.press('Tab')
    expect(await dialog.evaluate(element => element.contains(document.activeElement))).toBe(true)
  }
  expect(await dialog.evaluate(element => element.scrollWidth <= element.clientWidth)).toBe(true)
  await dialog.getByRole('button', { name: 'Restore Conversation old', exact: true }).click()
  await expect(dialog.locator('li')).toHaveCount(0)
  await dialog.getByRole('combobox', { name: 'Conversation visibility' }).selectOption('all')
  await search.fill('')
  await expect(dialog.locator('li')).toHaveCount(5)
  await page.keyboard.press('Escape')
  await expect(dialog).not.toBeVisible()
  await expect(trigger).toBeFocused()
  await trigger.click()
  await expect(dialog.locator('li')).toHaveCount(0)
  await expect(dialog.getByRole('spinbutton')).toHaveValue('30')
  await dialog.getByRole('checkbox').uncheck()
  await dialog.getByRole('spinbutton').fill('14')
  await dialog.getByRole('button', { name: 'Save policy' }).click()
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('threaddeck:session-cleanup:v1')!).settings)).toEqual({ enabled: false, days: 14 })
})
