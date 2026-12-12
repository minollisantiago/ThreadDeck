// Run with Windows Node, a temporary ThreadDeck-Rune-Verify.exe and an absolute
// playwright-core module path. No backend, installed app, services or user state.
const { spawn } = require('node:child_process')
const { createServer } = require('node:http')
const { once } = require('node:events')
const fs = require('node:fs/promises')
const path = require('node:path')
const assert = require('node:assert/strict')
const [exe, playwrightPath, root] = process.argv.slice(2)
const { chromium } = require(playwrightPath)
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))

async function main() {
  assert.equal(path.basename(exe), 'ThreadDeck-Rune-Verify.exe')
  const requests = []
  const sink = createServer((req, res) => { requests.push(req.url); res.end('unexpected attachment request') })
  sink.listen(0, '127.0.0.1'); await once(sink, 'listening')
  const endpoint = `http://127.0.0.1:${sink.address().port}/leak`
  const debug = createServer(); debug.listen(0, '127.0.0.1'); await once(debug, 'listening')
  const port = debug.address().port; await new Promise(resolve => debug.close(resolve))
  const html = `<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src * 'unsafe-inline' 'unsafe-eval'; img-src * data:">
    <meta http-equiv="refresh" content="0;url=${endpoint}?refresh">
    <base href="${endpoint}"><style>@import url('${endpoint}?css');
    @property --progress { syntax: '<percentage>'; inherits: false; initial-value: 0%; }
    body { background:#16243a; color:#eef4ff; font:20px sans-serif; padding:32px }
    h1 { color:rgb(120, 210, 180) } .leak { background:url('${endpoint}?background') }</style>
    <h1>Isolated HTML café</h1><p>Static styles and embedded images remain visible.</p>
    <script>window.__executed=true; fetch('${endpoint}?script'); window.open('${endpoint}?popup')</script>
    <img src="${endpoint}?image" onerror="window.__executed=true">
    <iframe src="${endpoint}?frame"></iframe><object data="${endpoint}?object"></object>
    <svg onload="window.__executed=true"></svg><div class="leak">Network denial evidence</div>
    <form action="${endpoint}?form"><input name="secret" value="synthetic"><button>Submit form</button></form>
    <p><a id="external" href="${endpoint}?navigation">External navigation</a></p>
    <p><a id="popup" target="_blank" href="${endpoint}?popup">Popup navigation</a></p>
    <p><a id="script" href="javascript:window.__executed=true">Script navigation</a></p>
    <p><a id="download" download="unsafe.txt" href="data:text/plain,unsafe">Download</a></p>
    <p><a id="file" href="file:///C:/Windows/win.ini">Local file</a></p>
    <img id="embedded" alt="Embedded red pixel" src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='50' height='50'%3E%3Cpath fill='red' d='M0 0h50v50H0z'/%3E%3C/svg%3E">`
  const env = { ...process.env, LOCALAPPDATA: root, TEMP: root, TMP: root,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --disable-background-networking` }
  const child = spawn(exe, ['--isolated-html-preview'], { env, stdio: ['pipe', 'pipe', 'pipe'] })
  const exited = once(child, 'exit')
  let stderr = ''; child.stderr.on('data', bytes => stderr += bytes)
  child.stdin.on('error', () => {})
  const bytes = Buffer.from(html), header = Buffer.alloc(8); header.writeBigUInt64LE(BigInt(bytes.length))
  child.stdin.write(header); child.stdin.write(bytes)
  let browser
  try {
    for (let i = 0; i < 80; i++) {
      if (child.exitCode !== null) throw new Error(`Helper exited ${child.exitCode}: ${stderr}`)
      try { await fetch(`http://127.0.0.1:${port}/json/version`); break } catch { await delay(250) }
    }
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
    let page
    for (let i = 0; i < 60; i++) {
      page = browser.contexts().flatMap(c => c.pages()).find(p => p.url() === 'http://threaddeck-preview.localhost/document')
      if (page) break
      await delay(250)
    }
    assert.ok(page, 'Dedicated document must actually navigate and render')
    await page.locator('h1').waitFor({ state: 'visible' })
    assert.equal(await page.locator('h1').textContent(), 'Isolated HTML café')
    assert.equal(await page.locator('h1').evaluate(el => getComputedStyle(el).color), 'rgb(120, 210, 180)')
    assert.equal(await page.evaluate(() => window.origin), 'null', 'Header sandbox must produce an opaque origin')
    assert.equal(await page.evaluate(() => window.__executed), undefined, 'Attachment scripts must not run')
    assert.equal(await page.evaluate(() => typeof window.ipc), 'undefined', 'No native IPC bridge')
    await page.waitForFunction(() => document.querySelector('#embedded')?.naturalWidth === 50)
    const dialogs = [], downloads = []
    page.on('dialog', dialog => { dialogs.push(dialog.type()); void dialog.dismiss() })
    page.on('download', download => { downloads.push(download.suggestedFilename()); void download.cancel() })
    for (const id of ['external', 'popup', 'script', 'download', 'file']) {
      await page.locator(`#${id}`).click({ noWaitAfter: true }); await delay(150)
      assert.equal(page.url(), 'http://threaddeck-preview.localhost/document', id)
    }
    await page.locator('button').click({ noWaitAfter: true })
    await delay(750)
    assert.equal(await page.evaluate(() => window.__executed), undefined)
    assert.deepEqual(requests, [], `No attachment-requested network traffic or navigation: ${JSON.stringify(requests)}`)
    assert.deepEqual(dialogs, []); assert.deepEqual(downloads, [])
    assert.equal(browser.contexts().flatMap(c => c.pages()).length, 1, 'No popups')
    await page.screenshot({ path: path.join(root, 'isolated-html.png') })
    child.stdin.end()
    await Promise.race([exited, delay(10000).then(() => { throw new Error('Closing input must close isolated renderer') })])
    assert.equal(child.exitCode, 0, stderr)
    console.log('PASS: native WebView2 renders styles/data images in opaque sandbox; attachment script, CSP relaxation, network, refresh, forms, downloads, popups, local-file/navigation and IPC denied; input closure exits helper.')
  } finally {
    child.stdin.end()
    if (child.exitCode === null) await Promise.race([exited, delay(10000)])
    if (child.exitCode === null) { child.kill(); await exited }
    if (browser) await browser.close().catch(() => {})
    await delay(1500) // WebView2 browser-process release of the temporary profile
    await new Promise(resolve => sink.close(resolve))
  }
  // Invalid/truncated input cannot become a renderer or access normal app state.
  for (const input of [Buffer.from([0]), Buffer.alloc(8, 255), Buffer.concat([Buffer.from([1,0,0,0,0,0,0,0]), Buffer.from([255])])]) {
    const invalid = spawn(exe, ['--isolated-html-preview'], { env: { ...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '' }, stdio: ['pipe', 'ignore', 'ignore'] })
    const done = once(invalid, 'exit'); invalid.stdin.on('error', () => {}); invalid.stdin.end(input)
    const [code] = await done; assert.notEqual(code, 0)
  }
  console.log('PASS: malformed, oversized and non-UTF-8 helper input fails closed without starting the application.')
}
main().catch(error => { console.error(error); process.exitCode = 1 })
