import { expect, test } from '@playwright/test'

for (const width of [1630, 1240]) test(`Voice appears only on the action rail until called at ${width}px`, async ({ page }) => {
  await page.setViewportSize({ width, height: 840 })
  await page.addInitScript(() => localStorage.setItem('threaddeck:chat-sidebar', 'false'))
  let enabled = false, connections = 0
  await page.route('**/api/plugins', route => {
    const request = route.request()
    if (request.method() === 'POST') enabled = request.postDataJSON().enabled
    return route.fulfill({ json: { plugins: ['calendar', 'voice'].map(id => ({ id, enabled: id === 'voice' && enabled, available: true, reason: null, timezone: 'UTC' })) } })
  })
  let finish!: () => void
  const pending = new Promise<void>(resolve => { finish = resolve })
  await page.route('**/api/plugins/voice/connect', async route => { connections++; await pending; await route.abort() })
  await page.goto('/')
  await page.getByRole('button', { name: 'Plugins', exact: true }).click()
  const assistant = page.getByRole('region', { name: 'Voice Assistant' })
  await expect(assistant).toContainText('Discord channel')
  await expect(assistant).toContainText('permission requests')
  const toggle = page.getByRole('checkbox', { name: 'Enable Voice Assistant' })
  await toggle.click()
  const start = page.locator('.workspace-rail-sections').getByRole('button', { name: 'Voice Assistant' })
  await expect(start).toBeInViewport()
  await expect(page.locator('#session-manager')).not.toContainText('Voice Assistant')
  expect(connections).toBe(0)
  await start.click()
  await expect(page.locator('.voice-hub canvas')).toBeInViewport()
  await expect(page.locator('.voice-hub')).toHaveCSS('margin-top', '30px')
  await expect.poll(() => connections).toBe(1)
  await page.getByRole('button', { name: 'End call', exact: true }).click()
  finish()
  await expect(page.locator('.voice-hub')).toHaveCount(0)
  await expect(page.locator('#session-manager')).not.toContainText('Voice Assistant')
  if (width === 1240) await page.keyboard.press('Escape')
  await toggle.click()
  await expect(start).toHaveCount(0)
  expect(connections).toBe(1)
})
