// Capture the actual production renderer and its hover timing, never a mock rail.
import { chromium } from '@playwright/test'
import { readFile, writeFile } from 'node:fs/promises'

const fixture = JSON.parse(await readFile('/tmp/opencode/rail-reference-fixture.json', 'utf8'))
const browser = await chromium.launch()
const evidence = {}
for (const mode of ['dark', 'light']) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 940 } })
  await page.addInitScript(mode => {
    localStorage.setItem('threaddeck:appearance', JSON.stringify(mode))
    localStorage.setItem('threaddeck:dark-theme', '"charcoal"')
    // electron/preload.cjs always exposes this experimental desktop affordance.
    window.threaddeckDesktop = { control() {}, onMaximized() { return () => {} }, openAppPreview() { throw new Error('Reference capture must not open a preview') } }
  }, mode)
  await page.route('**/api/**', route => {
    if (route.request().method() !== 'GET') throw new Error(`No mutations in reference capture: ${route.request().url()}`)
    const path = new URL(route.request().url()).pathname
    const snapshot = { ...fixture, checkedAt: Date.now(), lastSuccessAt: Date.now() }
    return route.fulfill({ json: path === '/api/snapshot' ? snapshot : path === '/api/plugins' ? { plugins: [{ id: 'calendar', enabled: true, available: true, reason: null, timezone: 'UTC' }] } : path === '/api/chat/info' ? { protocol: 1, actor: 'local-operator', kimakiVersion: 'fixture', capabilities: ['history'] } : {} })
  })
  await page.goto(process.env.RAIL_REFERENCE_URL || 'http://127.0.0.1:5190')
  await page.locator('.workspace-rail').waitFor()
  await page.getByRole('button', { name: 'Calendar', exact: true }).waitFor()
  await page.evaluate(() => document.fonts.ready)
  await page.mouse.move(1000, 700)
  await page.screenshot({ path: `/tmp/opencode/rail-electron-${mode}-screen.png` })
  await page.evaluate(() => {
    window.railFrames = []
    const trigger = document.querySelector('.workspace-rail-section[aria-label="Schedules"]')
    trigger.addEventListener('pointerenter', () => {
      const began = performance.now()
      function sample() {
        const tooltip = document.querySelector('[data-slot="tooltip-content"]')
        if (tooltip) {
          const style = getComputedStyle(tooltip)
          window.railFrames.push({ ms: performance.now() - began, opacity: style.opacity, transform: style.transform, animations: tooltip.getAnimations({ subtree: true }).map(animation => ({ timing: animation.effect.getTiming(), keyframes: animation.effect.getKeyframes() })) })
        }
        if (performance.now() - began < 700) requestAnimationFrame(sample)
      }
      requestAnimationFrame(sample)
    }, { once: true })
  })
  await page.getByRole('button', { name: 'Schedules', exact: true }).hover()
  await page.waitForTimeout(750) // settle a measured hover, not backend polling
  await page.screenshot({ path: `/tmp/opencode/rail-electron-hover-${mode}-screen.png` })
  evidence[mode] = await page.evaluate(() => {
    const tooltip = document.querySelector('[data-slot="tooltip-content"]'), style = getComputedStyle(tooltip), rect = tooltip.getBoundingClientRect()
    return { frames: window.railFrames, tooltip: { rect: [rect.x, rect.y, rect.width, rect.height], font: style.font, padding: style.padding, radius: style.borderRadius, border: style.border, shadow: style.boxShadow, animation: style.animation, transitionDuration: style.transitionDuration }, buttons: [...document.querySelectorAll('.workspace-rail button')].map(button => ({ name: button.getAttribute('aria-label'), rect: [...['x', 'y', 'width', 'height'].map(key => button.getBoundingClientRect()[key])], transition: getComputedStyle(button).transition })).filter(button => button.rect[2] > 0) }
  })
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('DOM.enable'); await cdp.send('CSS.enable')
  const { root } = await cdp.send('DOM.getDocument')
  const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: '[data-slot="tooltip-content"]' })
  evidence[mode].fonts = await cdp.send('CSS.getPlatformFontsForNode', { nodeId })
  const old = await page.locator('[data-slot="tooltip-content"]').elementHandle()
  await page.mouse.move(1000, 700)
  evidence[mode].closed = await page.evaluate(async old => { await new Promise(requestAnimationFrame); return { removed: !old.isConnected, animationCount: old.getAnimations().length } }, old)
  await page.getByRole('button', { name: 'Proposals', exact: true }).hover()
  await page.waitForTimeout(50)
  evidence[mode].warm = await page.locator('[data-slot="tooltip-content"]').evaluateAll(nodes => nodes.map(node => ({ state: node.getAttribute('data-state'), text: node.textContent })))
  await page.close()
}
await browser.close()
await writeFile('/tmp/opencode/rail-reference-measurements.json', JSON.stringify(evidence, null, 2))
console.log('Captured source rail, right-side hover styling, real opening/closing motion and warm traversal.')
