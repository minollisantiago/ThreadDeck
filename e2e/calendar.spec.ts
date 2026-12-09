import { randomUUID } from 'node:crypto'
import { expect, test, type Page } from '@playwright/test'
import { currentWeek, type CalendarReport, type CalendarRequest } from '../shared/calendar'
import type { Snapshot } from '../shared/model'
import { reportData } from '../server/plugins/fixtures.test-support'

async function fixture(page: Page, initiallyEnabled = false, dense = false) {
  let enabled = initiallyEnabled, report: CalendarReport | null = null, refreshing = false
  const reports = new Map<string, CalendarReport>()
  const operations: string[] = [], chunks: string[] = []
  const calendarData = (request: CalendarRequest) => {
    const data = reportData(request)
    if (dense) {
      data.sessions[0].title = 'A very long calendar event title that cannot fit inside a narrow event block and must be hidden completely'
      data.blocks[0].duration = 28
      data.blocks[0].end = data.blocks[0].start + 28 * 60_000
    }
    return { ...data, repositoryActivity: [{ directory: '/fixture/threaddeck', days: data.dates.map((_, index) => ({ available: index !== 2, commits: index === 0 ? 4 : 0 })) }] }
  }
  const project = { id: '100000000000000010', name: 'ThreadDeck', directory: '/fixture/threaddeck', sessions: [{ id: 'ses_calendar', title: 'Calendar integration', projectId: '100000000000000010', threadId: '1580231103979978864', guildId: '1526236793048141935', status: 'idle' as const, agentCount: 0, updatedAt: Date.now() }] }
  const snapshot: Snapshot = { health: 'connected', checkedAt: Date.now(), lastSuccessAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null, projects: [project] }
  const plugins = () => ({ plugins: [{ id: 'calendar', enabled, available: true, reason: null, timezone: 'UTC' }] })
  page.on('request', request => { if (/\/assets\/view-[^/]+\.js/.test(request.url())) chunks.push(request.url()) })
  await page.route('**/api/events', route => route.abort())
  await page.route('**/api/snapshot', route => route.fulfill({ json: snapshot }))
  await page.route('**/api/chat/**', route => {
    const url = route.request().url()
    if (url.endsWith('/info')) return route.fulfill({ json: { protocol: 1, kimakiVersion: 'fixture', capabilities: [], actor: 'local-operator' } })
    if (url.includes('/messages')) return route.fulfill({ json: { messages: [], cursor: '', before: null, stale: false } })
    if (url.includes('/changes')) return route.fulfill({ json: { cursor: '', resync: false, stale: false, changes: [] } })
    return route.fulfill({ status: 503, json: { error: 'Unavailable in fixture' } })
  })
  await page.route('**/api/plugins', route => {
    if (route.request().method() === 'POST') enabled = route.request().postDataJSON().enabled
    return route.fulfill({ json: plugins() })
  })
  await page.route('**/api/plugins/calendar/*', route => {
    const operation = route.request().url().split('/').at(-1)!
    operations.push(operation)
    if (!enabled) return route.fulfill({ status: 409, json: { error: 'Calendar is disabled' } })
    if (operation === 'refresh') {
      const request = route.request().postDataJSON() as CalendarRequest
      report = { id: randomUUID(), generatedAt: Date.now(), request, data: calendarData(request) }
      reports.set(JSON.stringify(request), report)
      refreshing = true
      return route.fulfill({ json: { report: null, refreshing, error: null } })
    }
    refreshing = false
    if (operation === 'read') report = reports.get(JSON.stringify(route.request().postDataJSON())) || null
    if (operation === 'saved' && !report) {
      const request = { ...currentWeek('UTC'), timezone: 'UTC', projects: [] }
      report = { id: route.request().postDataJSON().id, generatedAt: Date.now(), request, data: calendarData(request) }
    }
    return route.fulfill({ json: { report, refreshing, error: null } })
  })
  await page.addInitScript(() => {
    localStorage.setItem('threaddeck:appearance', JSON.stringify('dark'))
    localStorage.setItem('threaddeck:read-receipts:v1', '{}')
  })
  return { operations, chunks, plugins }
}
test('Calendar stays unloaded until enabled and opened; disabling removes its contribution', async ({ page }) => {
  const { operations, chunks } = await fixture(page)
  await page.goto('/')
  await page.getByRole('button', { name: 'Plugins', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Your workspace, extended' })).toBeVisible()
  await page.screenshot({ path: 'artifacts/plugin-manager.png', animations: 'disabled' })
  expect(chunks).toHaveLength(0); expect(operations).toHaveLength(0)
  await expect(page.getByRole('button', { name: 'Calendar', exact: true })).toHaveCount(0)
  await page.getByRole('checkbox', { name: 'Enable Calendar' }).click()
  await expect(page.getByRole('checkbox', { name: 'Enable Calendar' })).toBeChecked()
  await expect(page.getByRole('button', { name: 'Calendar', exact: true })).toBeVisible()
  expect(chunks).toHaveLength(0)
  await page.getByRole('button', { name: 'Open Calendar', exact: true }).click()
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  expect(chunks).toHaveLength(1)
  expect(operations.filter(op => op === 'refresh')).toHaveLength(1)
  await page.getByRole('button', { name: 'Plugins', exact: true }).click()
  await page.getByRole('checkbox', { name: 'Enable Calendar' }).click()
  await expect(page.getByRole('checkbox', { name: 'Enable Calendar' })).not.toBeChecked()
  await expect(page.getByRole('button', { name: 'Calendar', exact: true })).toHaveCount(0)
})
for (const width of [430, 1600]) test(`Calendar uses native styling, accessible details and bounded ranges at ${width}px`, async ({ page }) => {
  await page.setViewportSize({ width, height: 1000 })
  const { operations } = await fixture(page, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  await expect(page.locator('.calendar-day-heading')).toHaveCount(7)
  await expect(page.locator('.calendar-day-heading').first()).toContainText('Sun')
  await expect(page.locator('.calendar-day-heading').last()).toContainText('Sat')
  await expect(page.locator('.calendar-day-heading[data-today=true]')).toHaveCount(1)
  await expect(page.locator('#session-manager .calendar-summary')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Activity by day' })).toBeVisible()
  await expect(page.locator('.calendar-bar')).toHaveCount(7)
  await expect(page.getByRole('cell', { name: /4 commits/ })).toHaveCount(1)
  await expect(page.getByRole('cell', { name: /Git evidence unavailable/ })).toHaveCount(1)
  if (width === 1600) expect(await page.evaluate(() => document.querySelector('.calendar-summary')!.getBoundingClientRect().right <= document.querySelector('.calendar-pane')!.getBoundingClientRect().left)).toBe(true)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  await page.screenshot({ path: `artifacts/calendar-${width}.png`, animations: 'disabled' })
  if (width === 430) await page.getByRole('button', { name: 'Toggle session sidebar', exact: true }).click()
  const block = page.locator('.calendar-block')
  await block.focus(); await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog', { name: 'Calendar integration' })
  await expect(dialog).toBeVisible()
  await expect(dialog).toContainText('Calendar report prepared.')
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(block).toBeFocused()
  await page.locator('.calendar-range-picker summary').click()
  await page.getByLabel('From', { exact: true }).fill('2026-12-01')
  await page.getByLabel('To', { exact: true }).fill('2026-12-09')
  await page.getByRole('button', { name: 'Show range' }).click()
  await expect(page.getByRole('alert')).toContainText('1–7')
  expect(operations.filter(op => op === 'refresh')).toHaveLength(1)
  await page.getByLabel('To', { exact: true }).fill('2026-12-03')
  await page.getByRole('button', { name: 'Show range' }).click()
  await expect(page.locator('.calendar-day-heading')).toHaveCount(3)
  await page.getByRole('button', { name: 'This week', exact: true }).click()
  await expect(page.locator('.calendar-day-heading')).toHaveCount(7)
  await page.locator('.calendar-block').click()
  await page.getByRole('button', { name: 'Open thread', exact: true }).click()
  await expect(page.locator('.calendar-pane')).toHaveCount(0)
  await expect(page.locator('.chat-thread-title')).toContainText('Calendar integration')
})
test('compact events hide all overflowing text but keep accessible details and evidence coloring', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  await fixture(page, true, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  const block = page.locator('.calendar-block')
  await expect(block).toHaveAttribute('data-text-fits', 'false')
  await expect(block).toHaveAttribute('data-unlinked', 'true')
  await expect(block.locator('.calendar-block-content')).toBeHidden()
  await expect(block).toHaveAccessibleName(/A very long calendar event title/)
  await block.evaluate(element => { element.style.height = '400px' })
  await expect(block).toHaveAttribute('data-text-fits', 'true')
  await expect(block.locator('.calendar-block-content')).toBeVisible()
  await block.evaluate(element => { element.style.height = '24px' })
  await expect(block).toHaveAttribute('data-text-fits', 'false')
  await block.click()
  await expect(page.getByRole('dialog')).toContainText('A very long calendar event title')
})
test('saved report links show the exact snapshot without triggering collection', async ({ page }) => {
  const { operations } = await fixture(page, true)
  await page.goto(`/?calendar-report=${randomUUID()}`)
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  await expect(page.locator('.calendar-status')).toContainText('Saved snapshot')
  await expect(page.getByRole('button', { name: 'Refresh calendar', exact: true })).toBeDisabled()
  expect(operations).toEqual(['saved'])
})
