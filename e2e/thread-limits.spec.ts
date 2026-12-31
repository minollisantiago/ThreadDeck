import { expect, test } from './fixtures'
import type { Snapshot } from '../shared/model'

for (const width of [390, 1280]) for (const protectedCount of [0, 35, 55, 65]) {
  test(`All caps each project with ${protectedCount} protected threads at ${width}px`, async ({ page }) => {
    const now = Date.now(), total = protectedCount ? protectedCount + 30 : 65
    const snapshot: Snapshot = { health: 'connected', checkedAt: now, lastSuccessAt: now, attentionAvailable: true, inventoryLimited: false, message: null,
      projects: ['alpha', 'beta'].map((id, p) => ({ id, name: id, directory: `/${id}`, sessions: Array.from({ length: total }, (_, i) => ({
        id: `${id}-${i}`, title: `${id} thread ${i}`, projectId: id, threadId: String(100000000000000001n + BigInt(p * 1_000 + i)), guildId: null,
        status: 'idle', agentCount: 0, updatedAt: now - i, responseAt: now - i,
      })) })) }
    const protectedKeys = snapshot.projects.flatMap(project => project.sessions.slice(30, 30 + protectedCount).map(session => `${session.projectId}:${session.threadId}`))
    await page.addInitScript(keys => {
      localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(keys))
      localStorage.setItem('threaddeck:later-threads', JSON.stringify(keys))
    }, protectedKeys)
    await page.route('**/api/snapshot', route => route.fulfill({ json: snapshot }))
    await page.setViewportSize({ width, height: 900 })
    await page.goto('/')
    await page.getByRole('button', { name: 'All sessions', exact: true }).click()
    const expected = 30
    await expect(page.locator('[data-session-id]')).toHaveCount(expected * 2)
    await expect(page.getByRole('button', { name: /Show .*more/ })).toHaveCount(0)
    await expect(page.locator('.paged-list-footer')).toHaveCount(0)
    if (protectedCount === 35) {
      await expect(page.locator('[data-session-id="alpha-59"]')).toHaveCount(1)
      await expect(page.locator('[data-session-id="alpha-60"]')).toHaveCount(0)
      await expect(page.locator('[data-session-id="alpha-15"]')).toHaveCount(0)
    }
    if (protectedCount > 50) await expect(page.locator('[data-session-id="alpha-0"]')).toHaveCount(0)
    // Unread counts and bulk read scope still cover every known session, not just mounted rows.
    await expect(page.getByRole('button', { name: 'Mark all threads as read', description: /^alpha/ })).toHaveText(`${total} unread`)
    await page.getByRole('button', { name: 'Thread options' }).click()
    await page.getByRole('menuitem', { name: 'Group by state', exact: true }).click()
    await expect(page.locator('[data-session-id]')).toHaveCount(expected * 2)
    if (protectedCount) {
      await page.getByRole('button', { name: 'Later', exact: true }).click()
      await expect(page.locator('[data-session-id]')).toHaveCount(protectedCount * 2)
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  })
}

for (const width of [390, 1280]) test(`pin warning and deferred Active sessions at ${width}px`, async ({ page }) => {
  const now = Date.now()
  const sessions = Array.from({ length: 40 }, (_, i) => ({ id: `session-${i}`, title: `Thread ${i}`, projectId: 'alpha', threadId: String(100000000000000001n + BigInt(i)), guildId: null, status: 'idle' as const, agentCount: 0, updatedAt: now - i, responseAt: now - i }))
  const snapshot: Snapshot = { health: 'connected', checkedAt: now, lastSuccessAt: now, attentionAvailable: true, inventoryLimited: false, message: null, projects: [{ id: 'alpha', name: 'Alpha', directory: '/alpha', sessions }] }
  await page.addInitScript(keys => localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(keys)), sessions.slice(0, 10).map(s => `${s.projectId}:${s.threadId}`))
  await page.route('**/api/snapshot', route => route.fulfill({ json: snapshot }))
  await page.setViewportSize({ width, height: 900 })
  await page.goto('/')
  await page.getByRole('button', { name: 'All sessions', exact: true }).click()
  await expect(page.locator('[data-session-id]')).toHaveCount(30)
  const pin = page.getByRole('button', { name: 'Pin Thread 10', exact: true })
  await pin.focus(); await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog', { name: 'Pin limit reached' })
  await expect(dialog).toBeVisible()
  await expect(page.getByRole('button', { name: 'Got it', exact: true })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Got it', exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(pin).toBeFocused()
  await expect(pin).toHaveAttribute('aria-pressed', 'false')
  await page.getByRole('button', { name: 'Unpin Thread 0', exact: true }).click()
  await pin.click()
  await expect(page.getByRole('button', { name: 'Unpin Thread 10', exact: true })).toBeVisible()
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!).length)).toBe(10)
  await page.getByRole('button', { name: 'Active sessions', exact: true }).click()
  // Later wins even over both pinned and unread membership.
  await page.locator('[data-session-id="session-10"]').scrollIntoViewIfNeeded()
  await page.locator('[data-session-id="session-10"]').press('Shift+F10')
  await page.getByRole('menuitem', { name: 'Save for later', exact: true }).click()
  await expect(page.locator('[data-session-id="session-10"]')).toHaveCount(0)
  await page.getByRole('button', { name: 'Thread options', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Group by state', exact: true }).click()
  await expect(page.locator('[data-session-id="session-10"]')).toHaveCount(0)
  await page.getByRole('button', { name: 'Later', exact: true }).click()
  await expect(page.locator('[data-session-id]')).toHaveCount(1)
  await expect(page.getByRole('button', { name: 'Unpin Thread 10', exact: true })).toBeVisible()
  await page.locator('[data-session-id="session-10"]').press('Shift+F10')
  await page.getByRole('menuitem', { name: 'Remove from Later', exact: true }).click()
  await page.getByRole('button', { name: 'Active sessions', exact: true }).click()
  await expect(page.locator('[data-session-id="session-10"]')).toHaveCount(1)
})

for (const width of [390, 1280]) test(`pin budgets are independent per project at ${width}px`, async ({ page }) => {
  const now = Date.now()
  const projects: Snapshot['projects'] = ['alpha', 'beta'].map((id, p) => ({ id, name: id, directory: `/${id}`, sessions: Array.from({ length: 12 }, (_, i) => ({
    id: `${id}-${i}`, title: `${id} thread ${i}`, projectId: id, threadId: String(100000000000000001n + BigInt(p * 100 + i)), guildId: null,
    status: 'idle', agentCount: 0, updatedAt: now - i,
  })) }))
  const snapshot: Snapshot = { health: 'connected', checkedAt: now, lastSuccessAt: now, attentionAvailable: true, inventoryLimited: false, message: null, projects }
  const keys = projects.flatMap((project, p) => project.sessions.slice(0, p === 0 ? 10 : 9).map(s => `${s.projectId}:${s.threadId}`))
  await page.addInitScript(saved => {
    if (!localStorage.getItem('threaddeck:pinned-threads')) localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(saved))
  }, keys)
  await page.route('**/api/snapshot', route => route.fulfill({ json: snapshot }))
  await page.setViewportSize({ width, height: 900 })
  await page.goto('/')
  await expect(page.locator('[data-session-id]')).toHaveCount(19)
  await page.getByRole('button', { name: 'All sessions', exact: true }).click()
  // Ten alpha pins must not prevent beta's tenth pin, including via the menu.
  await page.locator('[data-session-id="beta-9"]').scrollIntoViewIfNeeded()
  await page.locator('[data-session-id="beta-9"]').press('Shift+F10')
  await page.getByRole('menuitem', { name: 'Pin to Active', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Unpin beta thread 9', exact: true })).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.getByRole('button', { name: 'Pin alpha thread 10', exact: true }).click()
  await expect(page.getByRole('dialog', { name: 'Pin limit reached' })).toContainText('10 sessions per project/channel')
  await page.getByRole('button', { name: 'Got it', exact: true }).click()
  // Releasing alpha's slot must not release a slot in beta.
  await page.getByRole('button', { name: 'Unpin alpha thread 0', exact: true }).click()
  await page.getByRole('button', { name: 'Pin beta thread 10', exact: true }).click()
  await expect(page.getByRole('dialog', { name: 'Pin limit reached' })).toBeVisible()
  await page.keyboard.press('Escape')
  await page.getByRole('button', { name: 'Pin alpha thread 10', exact: true }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.getByRole('button', { name: 'Active sessions', exact: true }).click()
  await expect(page.locator('[data-session-id]')).toHaveCount(20)
  await expect(page.locator('[data-session-id="alpha-10"]')).toHaveCount(1)
  await expect(page.locator('[data-session-id="beta-10"]')).toHaveCount(0)
  await page.getByRole('button', { name: 'Thread options', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Group by state', exact: true }).click()
  await expect(page.locator('[data-session-id]')).toHaveCount(20)
  await page.reload()
  await expect(page.locator('[data-session-id]')).toHaveCount(20)
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!).length)).toBe(20)
})
