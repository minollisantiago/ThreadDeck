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
    const expected = protectedCount > 50 ? Math.min(60, protectedCount) : 50
    await expect(page.locator('[data-session-id]')).toHaveCount(expected * 2)
    await expect(page.getByRole('button', { name: /Show .*more/ })).toHaveCount(0)
    await expect(page.locator('.paged-list-footer')).toHaveCount(0)
    if (protectedCount === 35) {
      await expect(page.locator('[data-session-id="alpha-64"]')).toHaveCount(1)
      await expect(page.locator('[data-session-id="alpha-15"]')).toHaveCount(0)
    }
    if (protectedCount > 50) await expect(page.locator('[data-session-id="alpha-0"]')).toHaveCount(0)
    // Unread counts and bulk read scope still cover every known session, not just mounted rows.
    await expect(page.getByRole('button', { name: 'Mark all threads as read', description: /^alpha/ })).toHaveText(`${total} unread`)
    await page.getByRole('button', { name: 'Group threads' }).click()
    await page.getByRole('menuitemradio', { name: 'By state', exact: true }).click()
    await expect(page.locator('[data-session-id]')).toHaveCount(expected * 2)
    if (protectedCount) {
      await page.getByRole('button', { name: 'Later', exact: true }).click()
      await expect(page.locator('[data-session-id]')).toHaveCount(protectedCount * 2)
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  })
}
