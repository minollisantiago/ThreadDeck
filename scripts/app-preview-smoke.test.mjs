import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtemp, writeFile, readFile, rm } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { tmpdir } from 'node:os'
import { createServer } from 'vite'
import { _electron as electron, expect } from '@playwright/test'

test('real Electron preview: connect, HMR, isolation, viewport, failures and lifecycle', { timeout: 60000 }, async () => {
  const root = await mkdtemp(path.join(tmpdir(), 'threaddeck-preview-'))
  let server, desktop
  let releaseNavigation
  const navigationGate = new Promise(resolve => { releaseNavigation = resolve })
  try {
    await writeFile(path.join(root, 'index.html'), '<title>Test app frontend</title><div id="app"></div><input id="preserved" value="keep"><script type="module" src="/main.js"></script>')
    const source = text => `document.querySelector('#app').textContent = '${text}'; if (import.meta.hot) import.meta.hot.accept();`
    await writeFile(path.join(root, 'main.js'), source('before'))
    server = await createServer({ configFile: false, root, server: { host: '127.0.0.1', port: 0 }, logLevel: 'error',
      plugins: [{ name: 'preview-loading-gate', configureServer(server) {
        server.middlewares.use((request, _response, next) => {
          if (request.url === '/') void navigationGate.then(() => next())
          else next()
        })
      } }],
    })
    await server.listen()
    const port = server.httpServer.address().port
    const historyFile = path.join(root, 'history.json')
    desktop = await electron.launch({ args: [fileURLToPath(new URL('./app-preview-smoke.fixture.cjs', import.meta.url))],
      env: { ...process.env, THREADDECK_PREVIEW_HISTORY_FILE: historyFile },
    })
    await expect.poll(() => desktop.windows().some(page => page.url().endsWith('app-preview.html'))).toBe(true)
    let toolbar = desktop.windows().find(page => page.url().endsWith('app-preview.html'))
    await expect(toolbar.locator('#empty-state')).toBeVisible()
    const hush = toolbar.locator('.preview-hush img')
    await expect(hush).toHaveAttribute('src', /^hush\/(sleep|watch|lofi|fishing)\.apng$/)
    await hush.evaluate(image => image.decode())
    const scene = await hush.getAttribute('src')
    await toolbar.emulateMedia({ reducedMotion: 'reduce' })
    await expect.poll(() => hush.evaluate(image => image.currentSrc)).toContain(scene.replace('.apng', '.png'))
    await toolbar.emulateMedia({ reducedMotion: 'no-preference' })
    await desktop.evaluate(() => globalThis.preview.open())
    await expect(hush).toHaveAttribute('src', scene)
    await expect(toolbar.locator('#empty-state')).not.toContainText('Your app, right here.')
    await expect(toolbar.locator('#empty-state')).not.toContainText('Web preview, not Android/iOS emulation.')
    await expect(toolbar.locator('#empty-state')).not.toContainText('No server is started or stopped.')
    await expect(toolbar.locator('#reload')).toBeDisabled()
    await expect(toolbar.locator('#loading-state')).toBeHidden()
    await toolbar.evaluate(() => document.fonts.ready)
    await expect.poll(() => toolbar.evaluate(() => [...document.fonts].some(font => font.family.replaceAll('"', '') === 'JetBrains Mono' && font.status === 'loaded'))).toBe(true)
    const centered = await toolbar.locator('.empty-copy').evaluate(node => {
      const copy = node.getBoundingClientRect(), area = node.parentElement.getBoundingClientRect()
      return Math.abs(copy.x + copy.width / 2 - (area.x + area.width / 2)) < 1
        && Math.abs(copy.y + copy.height / 2 - (area.y + area.height / 2)) < 1
    })
    assert.equal(centered, true)
    if (process.env.THREADDECK_PREVIEW_SCREENSHOT) await toolbar.screenshot({ path: process.env.THREADDECK_PREVIEW_SCREENSHOT })
    await desktop.evaluate(() => globalThis.preview.setTheme({ appearance: 'light', colors: { ground: '#f4f3f6', surface: '#fff', text: '#25212e', muted: '#625d70', subtle: '#797183', row: '#f0edf4', hover: '#e9e5ee', rule: '#211b3012', accent: '#f77c9d' }, searchBorder: 'rgb(189, 198, 208)' }))
    await expect.poll(() => toolbar.locator('body').evaluate(node => getComputedStyle(node).backgroundColor)).toBe('rgb(244, 243, 246)')
    assert.equal(await toolbar.locator('#url').evaluate(node => getComputedStyle(node).borderColor), 'rgb(189, 198, 208)')
    await desktop.evaluate(() => globalThis.preview.setTheme({ appearance: 'dark', colors: { ground: '#101014', surface: '#17171e', text: '#eeeeef', muted: '#a4a2b2', subtle: '#797786', row: '#24232b', hover: '#2c2b35', rule: '#ffffff0d', accent: '#f77c9d' }, searchBorder: 'transparent' }))
    await toolbar.locator('#url').fill(String(port))
    await toolbar.getByRole('button', { name: 'Connect', exact: true }).click()
    await expect(toolbar.locator('#loading-state')).toBeVisible()
    await expect(toolbar.locator('.empty-copy')).toBeHidden()
    await expect(toolbar.locator('#loading-target')).toHaveText(`127.0.0.1:${port}`)
    await expect(toolbar.locator('.loading-arrows svg')).toHaveCount(5)
    const arrowDelays = await toolbar.locator('.loading-arrows svg').evaluateAll(nodes => nodes.map(node => getComputedStyle(node).animationDelay))
    assert.deepEqual(arrowDelays, ['0s', '0.16s', '0.32s', '0.48s', '0.64s'])
    await toolbar.emulateMedia({ reducedMotion: 'reduce' })
    assert.equal(await toolbar.locator('.loading-arrows svg').first().evaluate(node => getComputedStyle(node).animationName), 'none')
    await toolbar.emulateMedia({ reducedMotion: 'no-preference' })
    if (process.env.THREADDECK_LOADING_SCREENSHOT) await toolbar.screenshot({ path: process.env.THREADDECK_LOADING_SCREENSHOT })
    releaseNavigation()
    await expect(toolbar.locator('#status')).toContainText('Connected')
    await expect(toolbar.locator('#loading-state')).toBeHidden()
    await expect(toolbar.locator('#empty-state')).toBeHidden()
    const savedHistory = JSON.parse(await readFile(historyFile, 'utf8')).entries
    assert.equal(savedHistory.length, 1)
    assert.equal(savedHistory[0].name, 'Test app frontend')
    assert.equal(savedHistory[0].url, `http://127.0.0.1:${port}/`)
    await toolbar.locator('#url').focus()
    await expect(toolbar.locator('#preview-history')).toBeVisible()
    await expect(toolbar.locator('.history-name')).toHaveText('Test app frontend')
    await expect(toolbar.locator('.history-port')).toHaveText(`:${port}`)
    await toolbar.locator('#url').press('Tab')
    await expect(toolbar.locator('#clear-history')).toBeFocused()
    await toolbar.locator('#clear-history').press('Shift+Tab')
    await expect(toolbar.locator('#url')).toBeFocused()
    await desktop.evaluate(async ({ webContents }) => {
      await webContents.getAllWebContents().find(content => content.getURL().startsWith('http://127.0.0.1:')).executeJavaScript('document.title = "<b>Renamed app</b>"')
    })
    await expect(toolbar.locator('.history-name')).toHaveText('<b>Renamed app</b>')
    await expect(toolbar.locator('#preview-history-list b')).toHaveCount(0)
    await desktop.evaluate(async ({ webContents }) => {
      await webContents.getAllWebContents().find(content => content.getURL().startsWith('http://127.0.0.1:')).executeJavaScript('document.title = "Test app frontend"')
    })
    await expect(toolbar.locator('.history-name')).toHaveText('Test app frontend')
    if (process.env.THREADDECK_HISTORY_SCREENSHOT) await toolbar.screenshot({ path: process.env.THREADDECK_HISTORY_SCREENSHOT })
    const expandedChrome = await toolbar.locator('#chrome').evaluate(node => Math.ceil(node.getBoundingClientRect().height))
    await expect.poll(() => desktop.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().find(w => w.getTitle().includes('Local app preview')).contentView.children[0].getBounds().y)).toBe(expandedChrome)
    await toolbar.locator('#url').fill('frontend')
    await expect(toolbar.locator('[role=option]')).toHaveCount(1)
    await toolbar.locator('#url').press('ArrowDown')
    await toolbar.locator('#url').press('Enter')
    await expect(toolbar.locator('#url')).toHaveValue(`http://127.0.0.1:${port}/`)
    await expect(toolbar.locator('#preview-history')).toBeHidden()
    await expect(toolbar.locator('#loading-state')).toBeHidden()
    const chromeHeight = await toolbar.locator('#chrome').evaluate(node => Math.ceil(node.getBoundingClientRect().height))
    await expect.poll(() => desktop.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().find(w => w.getTitle().includes('Local app preview')).contentView.children[0].getBounds().y)).toBe(chromeHeight)
    const appContents = () => desktop.evaluate(async ({ webContents }) => {
      const content = webContents.getAllWebContents().find(c => c.getURL().startsWith('http://127.0.0.1:'))
      return content.executeJavaScript(`({ text: document.querySelector('#app')?.textContent, bridge: typeof window.threaddeckDesktop, toolbarBridge: typeof window.appPreview, node: typeof require, preserved: document.querySelector('#preserved')?.value })`)
    })
    assert.deepEqual(await appContents(), { text: 'before', bridge: 'undefined', toolbarBridge: 'undefined', node: 'undefined', preserved: 'keep' })
    await desktop.evaluate(({ webContents, ipcMain }) => {
      const content = webContents.getAllWebContents().find(c => c.getURL().startsWith('http://127.0.0.1:'))
      ipcMain.emit('app-preview-action', { sender: content, senderFrame: content.mainFrame }, 'connect', 'http://localhost:1')
      ipcMain.emit('app-preview-action', { sender: content, senderFrame: content.mainFrame }, 'clear-history')
    })
    assert.equal((await appContents()).text, 'before')
    assert.equal(JSON.parse(await readFile(historyFile, 'utf8')).entries.length, 1)
    assert.equal(await desktop.evaluate(async ({ webContents }) => {
      const content = webContents.getAllWebContents().find(c => c.getURL().startsWith('http://127.0.0.1:'))
      return content.executeJavaScript(`navigator.permissions.query({ name: 'geolocation' }).then(result => result.state)`)
    }), 'denied')
    await desktop.evaluate(async ({ webContents }) => {
      await webContents.getAllWebContents().find(c => c.getURL().startsWith('http://127.0.0.1:')).executeJavaScript(`document.querySelector('#preserved').value = 'edited'`)
    })
    await writeFile(path.join(root, 'main.js'), source('after'))
    await expect.poll(async () => (await appContents()).text).toBe('after')
    assert.equal((await appContents()).preserved, 'edited')
    await toolbar.locator('#phone').check()
    await expect.poll(() => desktop.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().find(w => w.getTitle().includes('Local app preview')).contentView.children[0].getBounds().width)).toBe(390)
    await desktop.evaluate(async ({ webContents }) => {
      await webContents.getAllWebContents().find(c => c.getURL().startsWith('http://127.0.0.1:')).executeJavaScript(`location.href = 'https://example.com'`)
    })
    await expect(toolbar.locator('#status')).toContainText('blocked')
    await toolbar.locator('#url').fill('https://example.com')
    await toolbar.getByRole('button', { name: 'Connect', exact: true }).click()
    await expect(toolbar.locator('#status')).toContainText('Only loopback')
    await server.close(); server = null
    await toolbar.getByRole('button', { name: 'Reload', exact: true }).click()
    await expect(toolbar.locator('#status')).toContainText('Could not connect')
    assert.equal(JSON.parse(await readFile(historyFile, 'utf8')).entries.length, 1)
    await expect(toolbar.locator('#loading-state')).toBeHidden()
    await expect(toolbar.locator('.empty-copy')).toBeVisible()
    await expect(hush).toHaveAttribute('src', scene)
    await Promise.all([toolbar.waitForEvent('close'), toolbar.locator('#close').click()])
    await expect.poll(() => desktop.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().length)).toBe(1)
    await desktop.evaluate(() => globalThis.preview.open())
    await expect.poll(() => desktop.windows().some(page => page.url().endsWith('app-preview.html'))).toBe(true)
    toolbar = desktop.windows().find(page => page.url().endsWith('app-preview.html'))
    await expect(toolbar.locator('.preview-hush img')).toHaveAttribute('src', /\.apng$/)
    assert.notEqual(await toolbar.locator('.preview-hush img').getAttribute('src'), scene)
    await desktop.close()
    desktop = await electron.launch({ args: [fileURLToPath(new URL('./app-preview-smoke.fixture.cjs', import.meta.url))],
      env: { ...process.env, THREADDECK_PREVIEW_HISTORY_FILE: historyFile },
    })
    await expect.poll(() => desktop.windows().some(page => page.url().endsWith('app-preview.html'))).toBe(true)
    toolbar = desktop.windows().find(page => page.url().endsWith('app-preview.html'))
    await toolbar.locator('#url').focus()
    await expect(toolbar.locator('#preview-history')).toBeVisible()
    await expect(toolbar.locator('.history-name')).toHaveText('Test app frontend')
    await expect(toolbar.locator('.history-port')).toHaveText(`:${port}`)
    await toolbar.getByRole('button', { name: 'Forget all', exact: true }).click()
    await expect.poll(async () => JSON.parse(await readFile(historyFile, 'utf8')).entries.length).toBe(0)
    // Closing the owning dashboard must dispose the independent view too.
    await desktop.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().find(w => !w.getTitle().includes('Local app preview')).destroy())
    await expect.poll(() => desktop.evaluate(({ webContents }) => webContents.getAllWebContents().filter(c => c.getURL().startsWith('http:')).length)).toBe(0)
  } finally {
    releaseNavigation()
    await desktop?.close()
    await server?.close()
    await rm(root, { recursive: true, force: true })
  }
})
