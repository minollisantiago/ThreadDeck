// Production DOM/CSS measurement, synthetic desktop preferences, no real writes.
import { chromium } from '@playwright/test'
import { readFile, writeFile } from 'node:fs/promises'

const fixture = JSON.parse(await readFile('/tmp/opencode/rail-reference-fixture.json', 'utf8'))
const browser = await chromium.launch()
const measurements = {}
for (const [name, mode, paused, size] of [
  ['dark', 'dark', false, [1440, 940]], ['light', 'light', false, [1440, 940]],
  ['paused', 'dark', true, [1440, 940]], ['short', 'dark', false, [1120, 680]],
]) {
  const page = await browser.newPage({ viewport: { width: size[0], height: size[1] } })
  await page.addInitScript(({ mode, paused }) => {
    localStorage.setItem('threaddeck:appearance', JSON.stringify(mode))
    localStorage.setItem('threaddeck:dark-theme', '"graphite"')
    const preferences = { paused, completionAlerts: true, attentionAlerts: true, sounds: true, closeToTray: false }
    window.threaddeckDesktop = { control() {}, onMaximized() { return () => {} }, openAppPreview() {},
      preferences: async patch => Object.assign(preferences, patch), onPreferences() { return () => {} } }
  }, { mode, paused })
  await page.route('**/api/**', route => {
    if (route.request().method() !== 'GET') throw new Error('No backend mutations in reference capture')
    const path = new URL(route.request().url()).pathname
    return route.fulfill({ json: path === '/api/snapshot' ? { ...fixture, checkedAt: Date.now(), lastSuccessAt: Date.now() }
      : path === '/api/plugins' ? { plugins: [{ id: 'calendar', enabled: true, available: true, reason: null, timezone: 'UTC' }] } : {} })
  })
  await page.goto(process.env.INTERFACE_REFERENCE_URL || 'http://127.0.0.1:5190')
  await page.getByRole('button', { name: 'Calendar', exact: true }).waitFor()
  await page.getByRole('button', { name: 'App controls', exact: true }).click()
  await page.locator('.interface-popup:popover-open').waitFor()
  await page.evaluate(() => document.fonts.ready)
  await page.mouse.move(1000, 700)
  const selectors = ['.interface-popup', '.profile-popup-heading', '.profile-popup-heading h2', '.profile-icon-button', '.profile-popup-body', '.profile-section', '.profile-section h3', '.interface-field-label', '.palette-swatch', '.theme-swatch', '.profile-setting-row', '.profile-setting-row input', '.interface-links', '.interface-links a', '.interface-links button', '.interface-links svg']
  measurements[name] = await page.evaluate(selectors => {
    const read = element => {
      const rect = element.getBoundingClientRect(), style = getComputedStyle(element)
      const keys = ['font', 'letterSpacing', 'padding', 'margin', 'gap', 'color', 'background', 'border', 'outline', 'outlineOffset', 'boxShadow', 'borderRadius', 'transition', 'animation']
      return { label: element.getAttribute('aria-label'), text: element.textContent, rect: [rect.x, rect.y, rect.width, rect.height], ...Object.fromEntries(keys.map(key => [key, style[key]])), before: element.matches('input') ? { background: getComputedStyle(element, '::before').background, transform: getComputedStyle(element, '::before').transform } : undefined }
    }
    return { elements: Object.fromEntries(selectors.map(selector => [selector, [...document.querySelectorAll(selector)].filter(element => element.closest('.interface-popup')).map(read)])), animations: document.querySelector('.interface-popup').getAnimations({ subtree: true }).map(animation => ({ timing: animation.effect.getTiming(), frames: animation.effect.getKeyframes() })) }
  }, selectors)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('DOM.enable'); await cdp.send('CSS.enable')
  const { root } = await cdp.send('DOM.getDocument')
  const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: '.profile-popup-heading h2' })
  measurements[name].fonts = await cdp.send('CSS.getPlatformFontsForNode', { nodeId })
  await page.screenshot({ path: `/tmp/opencode/interface-electron-${name}.png` })
  await page.close()
}
await browser.close()
await writeFile('/tmp/opencode/interface-reference-measurements.json', JSON.stringify(measurements, null, 2))
console.log('Captured production interface popup in dark, light, paused and constrained states; no real preferences or backend changed.')
