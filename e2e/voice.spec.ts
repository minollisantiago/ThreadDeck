import { expect, test } from '@playwright/test'

for (const width of [1630, 1240]) test(`enabling Voice reveals a usable sidebar control without connecting at ${width}px`, async ({ page }) => {
  await page.setViewportSize({ width, height: 840 })
  await page.addInitScript(() => localStorage.setItem('threaddeck:chat-sidebar', 'false'))
  let enabled = false, connections = 0
  await page.route('**/api/plugins', route => {
    const request = route.request()
    if (request.method() === 'POST') enabled = request.postDataJSON().enabled
    return route.fulfill({ json: { plugins: ['calendar', 'voice'].map(id => ({ id, enabled: id === 'voice' && enabled, available: true, reason: null, timezone: 'UTC' })) } })
  })
  await page.route('**/api/plugins/voice/connect', route => { connections++; return route.abort() })
  await page.goto('/')
  await page.getByRole('button', { name: 'Plugins', exact: true }).click()
  const toggle = page.getByRole('checkbox', { name: 'Enable Voice' })
  await toggle.click()
  const start = page.getByRole('button', { name: /^Voice Hub/ })
  await expect(start).toBeInViewport()
  await start.click({ trial: true })
  if (width === 1240) {
    await expect(start).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(start).toBeHidden()
    await page.getByRole('button', { name: 'Show Voice Hub' }).click()
    await expect(start).toBeFocused()
    await start.click({ trial: true })
    await page.keyboard.press('Escape')
    await expect(start).toBeHidden()
  }
  await toggle.click()
  await expect(page.locator('.voice-start')).toHaveCount(0)
  expect(connections).toBe(0)
})
