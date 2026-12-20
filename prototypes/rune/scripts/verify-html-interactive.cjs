// Windows-only disposable helper test. Public responses are synthetic CDP fixtures;
// the only real HTTP server is a loopback sink which must receive ZERO requests.
const { spawn } = require('node:child_process')
const { createServer } = require('node:http')
const { once } = require('node:events')
const path = require('node:path')
const assert = require('node:assert/strict')
const [exe, playwrightPath, root] = process.argv.slice(2)
const { chromium } = require(playwrightPath)
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))

async function main() {
  assert.equal(path.basename(exe), 'ThreadDeck-Rune-Verify.exe')
  const requests = []
  const sink = createServer((req, res) => { requests.push(req.url); res.setHeader('Access-Control-Allow-Origin', '*'); res.end('MUST NOT REACH LOCAL SERVICES') })
  sink.listen(0, '127.0.0.1'); await once(sink, 'listening')
  const localPort = sink.address().port, local = `http://127.0.0.1:${localPort}/private`
  const reserve = createServer(); reserve.listen(0, '127.0.0.1'); await once(reserve, 'listening')
  const debugPort = reserve.address().port; await new Promise(resolve => reserve.close(resolve))
  const html = `<!doctype html><style>body{background:#16243a;color:#eef4ff;font:20px sans-serif;padding:32px}button{padding:12px}h1{color:#78d2b4}</style>
    <h1>Interactive HTML attachment</h1><p>Scripts run only after explicit Unsafe preview consent.</p>
    <button id="counter" onclick="this.textContent='Count: '+(++window.count)">Count: 0</button>
    <script>window.__executed=true;window.count=0;window.secret=undefined;</script>
    <p><a id="fragment" href="#section">Internal section</a></p><h2 id="section">Section</h2>
    <p><a id="external" href="https://example.org/leave">External navigation</a></p>
    <p><a id="popup" target="_blank" href="https://example.org/popup">Popup</a></p>
    <p><a id="download" download="unsafe.txt" href="data:text/plain,unsafe">Download</a></p>
    <p><a id="file" href="file:///C:/Windows/win.ini">Local file</a></p>
    <form action="${local}"><input name="secret" value="synthetic"><button id="form">Submit</button></form>`
  const env = { ...process.env, LOCALAPPDATA: root, TEMP: root, TMP: root,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debugPort} --disable-background-networking` }
  const child = spawn(exe, ['--mode', 'interactive', '--dashboard-port', String(localPort), '--title', 'Consent-scoped interactive fixture'], { env, stdio: ['pipe', 'pipe', 'pipe'] })
  const exited = once(child, 'exit'); let stderr = '', acknowledgement = ''
  child.stderr.on('data', bytes => stderr += bytes); child.stdout.on('data', bytes => acknowledgement += bytes)
  child.stdin.on('error', () => {})
  const bytes = Buffer.from(html), header = Buffer.alloc(8); header.writeBigUInt64LE(BigInt(bytes.length))
  child.stdin.write(header); child.stdin.write(bytes)
  let browser
  try {
    for (let i = 0; i < 80; i++) {
      if (child.exitCode !== null) throw new Error(`Helper exited ${child.exitCode}: ${stderr}`)
      try { await fetch(`http://127.0.0.1:${debugPort}/json/version`); break } catch { await delay(250) }
    }
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${debugPort}`)
    let page
    for (let i = 0; i < 60; i++) {
      page = browser.contexts().flatMap(c => c.pages()).find(p => p.url() === 'http://threaddeck-preview.localhost/document')
      if (page) break
      await delay(250)
    }
    assert.ok(page)
    await page.locator('h1').waitFor({ state: 'visible' })
    assert.equal(await page.evaluate(() => window.__executed), true, 'The attachment inline script actually executes')
    assert.equal(await page.evaluate(() => window.origin), 'null', 'Interactive does NOT grant same-origin')
    assert.equal(await page.evaluate(() => typeof window.ipc), 'undefined')
    // WebView2 retains its JS proxy object even with AreHostObjectsAllowed=false;
    // exercising a proxy access, not checking its presence, tests the boundary.
    assert.equal(await page.evaluate(async () => { try { await window.chrome.webview.hostObjects.threaddeck; return false } catch { return true } }), true)
    assert.equal(acknowledgement, 'interactive-ready\n', 'Mode-specific acknowledgement must match consent')
    await page.locator('#counter').click(); await page.locator('#counter').click()
    assert.equal(await page.locator('#counter').textContent(), 'Count: 2', 'Real attachment event handlers execute')

    const external = []
    await page.route('https://example.org/**', async route => {
      external.push(route.request().url())
      if (route.request().url().endsWith('/redirect')) { await route.fulfill({ status: 302, headers: { Location: local, 'Access-Control-Allow-Origin': '*' } }); return }
      await route.fulfill({ contentType: route.request().url().endsWith('.js') ? 'text/javascript' : 'text/plain', headers: { 'Access-Control-Allow-Origin': '*' }, body: route.request().url().endsWith('.js') ? 'window.externalScriptExecuted=true' : 'Synthetic external response' })
    })
    assert.equal(await page.evaluate(() => fetch('https://example.org/data').then(r => r.text())), 'Synthetic external response')
    await page.evaluate(() => new Promise((resolve, reject) => { const s = document.createElement('script'); s.src = 'https://example.org/fixture.js'; s.onload = resolve; s.onerror = reject; document.head.append(s) }))
    assert.equal(await page.evaluate(() => window.externalScriptExecuted), true)
    assert.ok(external.some(url => url.endsWith('/data')) && external.some(url => url.endsWith('/fixture.js')))

    await page.evaluate(async local => {
      for (const target of [local, 'file:///C:/Windows/win.ini', 'https://example.org/redirect']) {
        try { await fetch(target, { mode: 'no-cors' }) } catch {}
      }
      try { await fetch(local, { method: 'POST', mode: 'no-cors', body: 'do not dispatch' }) } catch {}
    }, local)
    await page.locator('#fragment').click(); assert.ok(page.url().endsWith('#section'))
    const downloads = []
    page.on('download', download => { downloads.push(download.suggestedFilename()); void download.cancel() })
    for (const id of ['external', 'popup', 'download', 'file', 'form']) {
      await page.locator(`#${id}`).click({ noWaitAfter: true }); await delay(150)
      assert.ok(page.url().startsWith('http://threaddeck-preview.localhost/document'), id)
    }
    await delay(500)
    assert.deepEqual(requests, [], 'Neither direct requests nor redirects can reach the dashboard/local sink')
    assert.deepEqual(downloads, []); assert.equal(browser.contexts().flatMap(c => c.pages()).length, 1)
    await page.screenshot({ path: path.join(root, 'interactive-html.png') })
    child.stdin.end()
    await Promise.race([exited, delay(10000).then(() => { throw new Error('Revoking preview lifetime must close the interactive helper') })])
    assert.equal(child.exitCode, 0, stderr)
    console.log('PASS: interactive inline/event/external scripts and external fetch; opaque origin, no host bridge, dashboard/local/file/redirect denial, no popups/downloads/forms, input closure revokes renderer.')
  } finally {
    child.stdin.end()
    if (child.exitCode === null) await Promise.race([exited, delay(10000)])
    if (child.exitCode === null) { child.kill(); await exited }
    if (browser) await browser.close().catch(() => {})
    await delay(1500)
    await new Promise(resolve => sink.close(resolve))
  }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
