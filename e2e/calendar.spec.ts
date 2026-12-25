import { randomUUID } from 'node:crypto'
import { cp, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { expect, test, type Page } from '@playwright/test'
import { productionAssets } from '../server/production-assets'
import { currentWeek, type CalendarReport, type CalendarRequest } from '../shared/calendar'
import type { Snapshot } from '../shared/model'
import { reportData } from '../server/plugins/fixtures.test-support'

async function fixture(page: Page, initiallyEnabled = false, dense = false, holdCollection = false, withEvidence = false, eventColor?: string) {
  let enabled = initiallyEnabled, report: CalendarReport | null = null, refreshing = false
  let heldReport: CalendarReport | null = null, failure: string | null = null
  const reports = new Map<string, CalendarReport>()
  const operations: string[] = [], chunks: string[] = []
  const calendarData = (request: CalendarRequest) => {
    const data = reportData(request)
    if (eventColor) {
      data.sessions[0].color = eventColor
      data.blocks[0].duration = 180
      data.blocks[0].end = data.blocks[0].start + 180 * 60_000
    }
    if (dense) {
      data.sessions[0].title = 'A very long calendar event title that cannot fit inside a narrow event block and must be hidden completely'
      data.blocks[0].duration = 28
      data.blocks[0].end = data.blocks[0].start + 28 * 60_000
    }
    return { ...data, ...(withEvidence && {
      sessions: [{ ...data.sessions[0], status: '2 linked commits', models: ['test-model', 'review-model'], commits: [{ hash: 'abc123456789', subject: 'Add calendar hover previews', files: ['view.tsx'], stats: { added: 120, deleted: 35, binary: 1 } }, { hash: 'def456789012', subject: 'Cover keyboard and pointer previews', files: ['calendar.spec.ts'] }] }],
      blocks: [{ ...data.blocks[0], usage: { total: 123_456, recorded: 2, missing: 1 } }],
      usage: { total: 1_250_000, recorded: 10, missing: 2, input: 500_000, output: 100_000, reasoning: 25_000, cache: { read: 600_000, write: 50_000 }, delegated: 3 },
      projects: [{ ...data.projects[0], usage: { total: 1_250_000, recorded: 10, missing: 2, delegated: 3 } }],
      dailyUsage: data.dates.map((_, index) => ({ total: index === 0 ? 1_250_000 : 0, recorded: index === 0 ? 10 : 0, missing: index === 0 ? 2 : 0 })),
      branches: [{ project: 'ThreadDeck', name: 'feature/calendar', commits: 2 }], unattributedBranchCommits: 1,
      summary: { ...data.summary, followups: [{ id: 'ses_calendar', text: 'Inspect calendar evidence' }] },
    }), repositoryActivity: [{ directory: '/fixture/threaddeck', days: data.dates.map((_, index) => ({ available: index !== 2, commits: index === 0 ? 4 : 0, ...(withEvidence ? { files: index === 0 ? 7 : 0, added: index === 0 ? 450 : 0, deleted: index === 0 ? 80 : 0, binary: index === 0 ? 1 : 0, missingStats: index === 0 ? 1 : 0 } : {}) })) }] }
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
      heldReport = reports.get(JSON.stringify(request)) || null; failure = null
      report = { id: randomUUID(), generatedAt: Date.now(), request, data: calendarData(request) }
      reports.set(JSON.stringify(request), report)
      refreshing = true
      return route.fulfill({ json: { report: heldReport, refreshing, error: null } })
    }
    if (operation === 'read' && failure) return route.fulfill({ json: { report: heldReport, refreshing: false, error: failure } })
    if (operation === 'read' && holdCollection && refreshing) return route.fulfill({ json: { report: heldReport, refreshing: true, error: null } })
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
  return { operations, chunks, plugins, hold: () => { holdCollection = true }, finish: () => { holdCollection = false }, fail: (error: string) => {
    failure = error; holdCollection = false
    if (report) {
      const key = JSON.stringify(report.request)
      if (heldReport) reports.set(key, heldReport); else reports.delete(key)
    }
    report = heldReport
  } }
}
test('Calendar opens after a rebuild removes its lazy chunk', async ({ page }, testInfo) => {
  const dist = testInfo.outputPath('dist')
  await cp('dist', dist, { recursive: true })
  const server = createServer(await productionAssets(dist))
  try {
    await new Promise<void>(resolve => server.listen(0, '127.0.0.1', resolve))
    const address = server.address()
    if (!address || typeof address === 'string') throw new Error('Missing test server port')
    const { chunks } = await fixture(page, true)
    await page.goto(`http://127.0.0.1:${address.port}/`)
    const calendar = page.getByRole('button', { name: 'Calendar', exact: true })
    await expect(calendar).toBeVisible()
    expect(chunks).toHaveLength(0)
    await rm(dist, { recursive: true })
    await calendar.click()
    await expect(page.locator('.calendar-block')).toBeVisible()
    expect(chunks).toHaveLength(1)
  } finally {
    server.close()
    server.closeAllConnections()
  }
})
for (const linked of [false, true]) for (const color of ['#9ccfbd', '#192353']) {
  test(`Calendar event contrast for ${linked ? 'solid' : 'striped'} ${color}`, async ({ page }) => {
    await page.setViewportSize({ width: 1600, height: 1000 })
    const { operations } = await fixture(page, true, false, false, linked, color)
    await page.goto('/')
    await page.getByRole('button', { name: 'Calendar', exact: true }).click()
    const block = page.locator('.calendar-block')
    await expect(block.locator('small')).toBeVisible()
    expect(operations.filter(op => op === 'refresh')).toHaveLength(1)
    await block.hover()
    for (const selector of ['strong', 'span', 'small']) {
      await expect(block.locator(selector)).toHaveCSS('color', color === '#9ccfbd' ? 'rgb(0, 0, 0)' : 'rgb(255, 255, 255)')
    }
  })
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
  if (width === 430) await page.getByRole('button', { name: 'Open workspace navigation' }).click()
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  await expect(page.locator('.calendar-day-heading')).toHaveCount(7)
  await expect(page.locator('.calendar-day-heading').first()).toContainText('Sun')
  await expect(page.locator('.calendar-day-heading').last()).toContainText('Sat')
  await expect(page.locator('.calendar-day-heading[data-today=true]')).toHaveCount(1)
  await expect(page.locator('#session-manager .calendar-summary')).toBeVisible()
  await expect(page.getByRole('group', { name: 'Activity by day' })).toBeVisible()
  await expect(page.locator('.calendar-bars:not(.calendar-token-bars) .calendar-bar')).toHaveCount(7)
  await expect(page.getByRole('cell', { name: /4 commits/ })).toHaveCount(1)
  await expect(page.getByRole('cell', { name: /Git evidence unavailable/ })).toHaveCount(1)
  if (width === 1600) expect(await page.evaluate(() => document.querySelector('.calendar-summary')!.getBoundingClientRect().right <= document.querySelector('.calendar-pane')!.getBoundingClientRect().left)).toBe(true)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  await page.screenshot({ path: `artifacts/calendar-${width}.png`, animations: 'disabled' })
  if (width === 430) {
    await page.keyboard.press('Escape')
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
    await page.screenshot({ path: 'artifacts/calendar-toolbar-A-mobile.png', animations: 'disabled' })
  }
  const block = page.locator('.calendar-block')
  await block.focus(); await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog', { name: 'Calendar integration' })
  await expect(dialog).toBeVisible()
  await expect(dialog).toContainText('Calendar report prepared.')
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(block).toBeFocused()
  await page.getByRole('button', { name: 'Dates and reporting timezone', exact: true }).click()
  await expect(page.getByRole('dialog', { name: 'Dates and reporting timezone', exact: true })).toBeVisible()
  const settingsBounds = await page.locator('.calendar-range-picker').boundingBox()
  expect(settingsBounds!.x).toBeGreaterThanOrEqual(8)
  expect(settingsBounds!.x + settingsBounds!.width).toBeLessThanOrEqual(width - 8)
  await page.screenshot({ path: `artifacts/calendar-toolbar-A-settings-${width}.png`, animations: 'disabled' })
  await page.getByLabel('From', { exact: true }).fill('2026-12-01')
  await page.getByLabel('To', { exact: true }).fill('2026-12-09')
  await page.getByRole('button', { name: 'Show range' }).click()
  await expect(page.getByRole('alert')).toContainText('1–7')
  expect(operations.filter(op => op === 'refresh')).toHaveLength(1)
  await page.getByLabel('To', { exact: true }).fill('2026-12-03')
  await page.getByRole('button', { name: 'Show range' }).click()
  await expect(page.locator('.calendar-day-heading')).toHaveCount(3)
  await expect(page.getByRole('dialog', { name: 'Dates and reporting timezone', exact: true })).toBeHidden()
  await page.getByRole('button', { name: 'This week', exact: true }).click()
  await expect(page.locator('.calendar-day-heading')).toHaveCount(7)
  await page.locator('.calendar-block').click()
  await page.getByRole('button', { name: 'Open thread', exact: true }).click()
  await expect(page.locator('.calendar-pane')).toHaveCount(0)
  await expect(page.locator('.chat-thread-title')).toContainText('Calendar integration')
})
for (const width of [1024, 1600]) test(`calendar controls use one row and settings do not move the grid at ${width}px`, async ({ page }) => {
  await page.setViewportSize({ width, height: 1000 })
  await fixture(page, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  if (width === 1024) await page.getByRole('button', { name: 'Toggle session sidebar', exact: true }).click()
  const toolbar = page.locator('.calendar-toolbar')
  const height = await toolbar.evaluate(element => element.getBoundingClientRect().height)
  expect(height).toBeLessThanOrEqual(54)
  const top = await page.locator('.calendar-grid').evaluate(element => element.getBoundingClientRect().top)
  const trigger = page.getByRole('button', { name: 'Dates and reporting timezone', exact: true })
  await trigger.focus(); await page.keyboard.press('Enter')
  const settings = page.getByRole('dialog', { name: 'Dates and reporting timezone', exact: true })
  await expect(settings).toBeVisible()
  await expect(page.getByLabel('From', { exact: true })).toBeFocused()
  expect(await page.locator('.calendar-grid').evaluate(element => element.getBoundingClientRect().top)).toBe(top)
  await page.keyboard.press('Escape')
  await expect(settings).toBeHidden()
  await expect(trigger).toBeFocused()
  await page.getByRole('button', { name: /^Choose dates,/ }).click()
  await expect(settings).toBeVisible()
  await page.getByLabel('Reporting timezone', { exact: true }).fill('Not/A-Timezone')
  await page.getByRole('button', { name: 'Show range', exact: true }).click()
  await expect(settings.getByRole('alert')).toContainText('IANA timezone')
  await page.getByRole('button', { name: 'Close calendar settings', exact: true }).click()
  await expect(settings).toBeHidden()
  await page.screenshot({ path: `artifacts/calendar-toolbar-A-${width}.png`, animations: 'disabled' })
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
  const shaderChunks: string[] = []
  page.on('request', request => { if (/\/assets\/loom-[^/]+\.js/.test(request.url())) shaderChunks.push(request.url()) })
  await page.goto(`/?calendar-report=${randomUUID()}`)
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  await expect(page.locator('.calendar-status')).toContainText('Saved snapshot')
  await expect(page.getByRole('button', { name: 'Refresh calendar', exact: true })).toBeDisabled()
  expect(operations).toEqual(['saved'])
  expect(shaderChunks).toEqual([])
})

test('event hover previews expose clipped information, remain hoverable, and dismiss on Escape and scroll', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  await fixture(page, true, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  const event = page.locator('.calendar-block'), card = page.locator('.calendar-event-hover')
  await expect(event).toHaveAttribute('data-text-fits', 'false')
  await event.hover()
  await expect(card).toBeVisible()
  await expect(card).toContainText('A very long calendar event title')
  await expect(card).toContainText('UTC · 0h 28m estimated activity')
  await expect(card).toContainText('Event tokens unavailable')
  await expect(card).toContainText('No linked commits does not imply unfinished work.')
  await expect(card).toContainText('Build a calendar.')
  await expect(card).toContainText('Calendar report prepared.')
  const bounds = (await card.boundingBox())!
  expect(bounds.x).toBeGreaterThanOrEqual(12)
  expect(bounds.x + bounds.width).toBeLessThanOrEqual(1588)
  expect(bounds.y).toBeGreaterThanOrEqual(12)
  expect(bounds.y + bounds.height).toBeLessThanOrEqual(988)
  await card.hover()
  await expect(card).toBeVisible()
  await page.screenshot({ path: 'artifacts/calendar-event-hover.png', animations: 'disabled' })
  await page.keyboard.press('Escape')
  await expect(card).toBeHidden()
  await page.mouse.move(800, 20)
  await event.focus()
  await expect(card).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(card).toBeHidden()
  await expect(event).toBeFocused()
  await page.keyboard.press('Tab')
  await event.hover()
  await expect(card).toBeVisible()
  await page.locator('.calendar-scroll').evaluate(element => { element.scrollTop += 60 })
  await expect(card).toBeHidden()
  await event.click()
  await expect(page.getByRole('dialog', { name: /A very long calendar event title/ })).toBeVisible()
  await expect(card).toBeHidden()
})

test('event previews show block tokens, partial coverage and confirmed commit evidence', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  await fixture(page, true, false, false, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  await page.locator('.calendar-block').evaluate(element => { Object.assign(element.style, { position: 'fixed', top: 'auto', bottom: '14px', left: 'auto', right: '14px', width: '60px', height: '24px' }) })
  await page.locator('.calendar-block').hover()
  const card = page.locator('.calendar-event-hover')
  await expect(card).toBeVisible()
  await expect(card).toContainText('123.5K event tokens · partial')
  await expect(card).toContainText('test-model, review-model')
  await expect(card).toContainText('abc1234')
  await expect(card).toContainText('Add calendar hover previews')
  await expect(card.locator('li')).toHaveCount(2)
  await expect(card.getByLabel('120 lines added', { exact: true })).toHaveText('+120')
  await expect(card.getByLabel('35 lines deleted', { exact: true })).toHaveText('-35')
  await expect(card).toContainText('2 files changed')
  await expect(card).toContainText('Partial')
  const bounds = (await card.boundingBox())!
  expect(bounds.x + bounds.width).toBeLessThanOrEqual(1588)
  expect(bounds.y + bounds.height).toBeLessThanOrEqual(988)
})

test('WeekTrace summary includes token breakdown, daily usage, delegated calls and branch evidence', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  await fixture(page, true, false, false, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  const summary = page.locator('.calendar-summary')
  const ribbons = summary.locator('.calendar-ribbon > summary')
  await expect(summary.locator('.calendar-totals')).toContainText('Tokens Partial1.3M')
  await expect(ribbons).toHaveCount(5)
  await expect(summary.locator('.calendar-token-bars')).toBeHidden()
  await ribbons.filter({ hasText: 'Tokens' }).click()
  await expect(summary.locator('.calendar-token-bars')).toBeVisible()
  await expect(summary.locator('.calendar-repo-grid')).toBeVisible()
  await summary.locator('.calendar-token-breakdown summary').click()
  await expect(summary.locator('.calendar-token-breakdown')).toContainText('Cache read600K')
  await expect(summary.locator('.calendar-token-bars .calendar-bar')).toHaveCount(7)
  await ribbons.filter({ hasText: 'Subagents' }).click()
  await expect(summary.locator('.calendar-subagents tbody td')).toHaveText(['—', '3'])
  await ribbons.filter({ hasText: 'Branches' }).click()
  await expect(summary.locator('.calendar-tree')).toContainText('feature/calendar')
  await expect(summary).toContainText('1 linked commit has no confirmed historical branch')
  await summary.locator('.calendar-tree').scrollIntoViewIfNeeded()
  await page.screenshot({ path: 'artifacts/calendar-summary-weektrace.png', animations: 'disabled' })
  await summary.getByText('Report details', { exact: true }).click()
  await summary.getByRole('button', { name: 'Inspect calendar evidence', exact: true }).click()
  const details = page.getByRole('dialog', { name: 'Calendar integration', exact: true })
  await expect(details).toBeVisible()
  await expect(details.locator('.calendar-detail-commits').getByLabel('120 lines added')).toBeVisible()
  await expect(details.locator('.calendar-detail-commits')).toContainText('Line statistics unavailable')
})

test('repository heatmap uses WeekTrace hover formatting, diff colors and keyboard/click details', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  await fixture(page, true, false, false, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  const square = page.locator('.calendar-repo-square').first(), card = page.locator('.calendar-repository-hover')
  await square.hover()
  await expect(card).toBeVisible()
  await expect(card).toContainText('4 commits · 7 unique files')
  await expect(card.getByLabel('450 lines added')).toHaveText('+450')
  await expect(card.getByLabel('80 lines deleted')).toHaveText('-80')
  await expect(card).toContainText('1 binary')
  await expect(card).toContainText('Partial')
  await expect(card.locator('.calendar-diff-added')).toHaveCSS('color', 'rgb(87, 212, 138)')
  await expect(card.locator('.calendar-diff-deleted')).toHaveCSS('color', 'rgb(255, 128, 133)')
  await page.screenshot({ path: 'artifacts/calendar-heatmap-evidence-hover.png', animations: 'disabled' })
  await page.keyboard.press('Escape')
  await expect(card).toBeHidden()
  await square.focus()
  await expect(card).toBeVisible()
  await page.keyboard.press('Enter')
  const details = page.locator('.calendar-repository-dialog')
  await expect(details).toBeVisible()
  await expect(details).toContainText('450')
  await expect(card).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(square).toBeFocused()
  await page.locator('.calendar-repo-square').nth(2).hover()
  await expect(card).toContainText('Git evidence unavailable')
  await expect(card.locator('.calendar-diff-added')).toHaveCount(0)
  await page.getByRole('button', { name: 'Switch to light mode', exact: true }).click()
  await square.hover()
  await expect(card.locator('.calendar-diff-added')).toHaveCSS('color', 'rgb(22, 116, 58)')
  await expect(card.locator('.calendar-diff-deleted')).toHaveCSS('color', 'rgb(197, 43, 59)')
})

test('touch opens full event details without a hover card', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, viewport: { width: 430, height: 940 }, hasTouch: true, isMobile: true })
  const page = await context.newPage()
  try {
    await fixture(page, true)
    await page.goto('/')
    await page.getByRole('button', { name: 'Open workspace navigation' }).tap()
    await page.getByRole('button', { name: 'Calendar', exact: true }).tap()
    await expect(page.locator('.calendar-block')).toHaveCount(1)
    await page.keyboard.press('Escape')
    await page.locator('.calendar-block').tap()
    await expect(page.getByRole('dialog', { name: 'Calendar integration', exact: true })).toBeVisible()
    await expect(page.locator('.calendar-event-hover')).toHaveCount(0)
    await page.getByRole('button', { name: 'Close activity details', exact: true }).tap()
    await page.getByRole('button', { name: 'Open workspace navigation' }).tap()
    await page.getByRole('button', { name: 'Thread browser' }).tap()
    await page.locator('.calendar-repo-square').first().tap()
    await expect(page.locator('.calendar-repository-dialog')).toBeVisible()
    await expect(page.locator('.calendar-repository-hover')).toHaveCount(0)
  } finally { await context.close() }
})

for (const width of [430, 1600]) test(`thread-loom loader reports real collection, supports pause and keeps cached data during refresh at ${width}px`, async ({ page }) => {
  await page.setViewportSize({ width, height: 1000 })
  const collection = await fixture(page, true, false, true)
  await page.goto('/')
  if (width === 430) await page.getByRole('button', { name: 'Open workspace navigation' }).click()
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  if (width === 430) {
    await expect(page.getByRole('dialog', { name: 'Calendar summary' })).toBeVisible()
    await page.keyboard.press('Escape')
  }
  const loader = page.getByRole('region', { name: 'Calendar loading' })
  await expect(loader).toHaveAttribute('data-visible', 'true')
  await expect(loader.getByRole('heading')).toHaveText('Building calendar')
  await expect(loader).toContainText('Reading session history and Git commits for the selected dates.')
  await expect(loader).toContainText('You can keep using threads while this runs.')
  await expect(loader.locator('.calendar-loading-days span')).toHaveCount(7)
  await expect(page.locator('.calendar-pane')).toHaveAttribute('aria-busy', 'true')
  await loader.getByRole('button', { name: 'Pause loading animation' }).click()
  await expect(loader).toHaveAttribute('data-paused', 'true')
  await expect(loader.locator('.calendar-loading-footer i')).toHaveCSS('animation-play-state', 'paused')
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  await page.screenshot({ path: `artifacts/calendar-loader-production-${width}.png`, animations: 'disabled' })
  collection.finish()
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  await expect(loader).toHaveCount(0)
  const badge = page.locator('.calendar-refresh')
  await expect(badge).toHaveAttribute('data-state', 'ready')
  const filter = page.getByRole('combobox', { name: 'Filter calendar project' })
  const position = await filter.boundingBox()
  expect(position?.height).toBe(34)
  expect((await badge.boundingBox())!.x).toBeGreaterThan(position!.x + position!.width)
  collection.hold()
  await page.getByRole('button', { name: 'Refresh calendar', exact: true }).click()
  await expect.poll(() => collection.operations.filter(operation => operation === 'refresh').length).toBe(2)
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  await expect(loader).toHaveCount(0)
  await expect(page.locator('.calendar-status')).toContainText('Collecting activity')
  await expect(badge).toHaveAttribute('data-state', 'busy')
  await expect(badge.getByRole('button')).toBeDisabled()
  collection.fail('Session source unavailable')
  await expect(page.locator('.calendar-error')).toContainText('Session source unavailable')
  await expect(page.locator('.calendar-block')).toHaveCount(1)
  await expect(badge).toHaveAttribute('data-state', 'error')
  expect(await filter.boundingBox()).toEqual(position)
  await badge.getByRole('button', { name: 'Retry' }).click()
  await expect(badge).toHaveAttribute('data-state', 'ready')
  await expect(page.locator('.calendar-error')).toHaveCount(0)
})
test('shader motion freezes on pause and reduced motion, and context loss preserves the loading UI', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  // Explicitly permit SwiftShader here to exercise the actual GLSL branch in GPU-less CI.
  // The shipping renderer refuses software-only contexts and uses the same DOM fallback instead.
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, name: string, options?: object) {
      const context = original.call(this, name, name === 'webgl' ? { ...options, failIfMajorPerformanceCaveat: false } : options)
      if (name === 'webgl' && context) {
        const gl = context as WebGLRenderingContext, draw = gl.drawArrays.bind(gl)
        gl.drawArrays = (...args) => { document.documentElement.dataset.loomDraws = String(Number(document.documentElement.dataset.loomDraws || '0') + 1); draw(...args) }
        window.addEventListener('calendar-test-context-loss', () => gl.getExtension('WEBGL_lose_context')?.loseContext(), { once: true })
      }
      return context
    } as typeof original
  })
  const collection = await fixture(page, true, false, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  const loader = page.locator('.calendar-loading')
  await expect(loader).toHaveAttribute('data-engine', 'webgl')
  await expect.poll(() => page.evaluate(() => Number(document.documentElement.dataset.loomDraws || 0))).toBeGreaterThan(2)
  await page.screenshot({ path: 'artifacts/calendar-loader-production-shader.png' })
  await loader.getByRole('button', { name: 'Pause loading animation' }).click()
  const paused = await page.evaluate(() => document.documentElement.dataset.loomDraws)
  await page.waitForTimeout(150)
  expect(await page.evaluate(() => document.documentElement.dataset.loomDraws)).toBe(paused)
  await loader.getByRole('button', { name: 'Resume loading animation' }).click()
  await expect.poll(() => page.evaluate(() => Number(document.documentElement.dataset.loomDraws || 0))).toBeGreaterThan(Number(paused))
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))))
  const reduced = await page.evaluate(() => document.documentElement.dataset.loomDraws)
  await page.waitForTimeout(150)
  expect(await page.evaluate(() => document.documentElement.dataset.loomDraws)).toBe(reduced)
  await page.evaluate(() => window.dispatchEvent(new Event('calendar-test-context-loss')))
  await expect(loader).toHaveAttribute('data-engine', 'fallback')
  await expect(loader.locator('.calendar-loom-fallback')).toBeVisible()
  collection.finish()
  await expect(page.locator('.calendar-block')).toHaveCount(1)
})
test('no-GPU loading stays usable, exits on failure and stops polling after leaving Calendar', async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  await page.addInitScript(() => {
    const original = HTMLCanvasElement.prototype.getContext
    HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, name: string, options?: object) { return name === 'webgl' ? null : original.call(this, name, options) } as typeof original
  })
  const collection = await fixture(page, true, false, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Calendar', exact: true }).click()
  const loader = page.locator('.calendar-loading')
  await expect(loader).toHaveAttribute('data-visible', 'true')
  await expect(loader).toHaveAttribute('data-engine', 'fallback')
  await page.getByRole('button', { name: 'Switch to light mode', exact: true }).click()
  await expect(loader.locator('.calendar-loom-fallback')).toBeVisible()
  await page.screenshot({ path: 'artifacts/calendar-loader-production-fallback-light.png' })
  collection.fail('Cannot read retained sessions')
  await expect(page.locator('.calendar-error')).toContainText('Cannot read retained sessions')
  await expect(loader).toHaveCount(0)
  collection.hold()
  await page.getByRole('button', { name: 'Retry', exact: true }).click()
  await expect(loader.getByRole('heading')).toHaveText('Building calendar')
  await page.getByRole('button', { name: 'Threads', exact: true }).click()
  const requests = collection.operations.length
  await page.waitForTimeout(1400)
  expect(collection.operations).toHaveLength(requests)
})
