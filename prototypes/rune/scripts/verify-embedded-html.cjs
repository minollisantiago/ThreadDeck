// Real native Rune window + owner-only inspect pipe. Never touches an installed app.
const { spawn, execFile } = require('node:child_process')
const { once } = require('node:events')
const net = require('node:net')
const { createServer } = require('node:http')
const fs = require('node:fs/promises')
const path = require('node:path')
const assert = require('node:assert/strict')
const [exe, playwrightPath, root, port, mode = 'interactive'] = process.argv.slice(2)
const { chromium } = require(playwrightPath)
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))

async function main() {
  assert.equal(path.basename(exe), 'Embedded-Verify.exe')
  const reserve = createServer(); reserve.listen(0, '127.0.0.1'); await once(reserve, 'listening')
  const debugPort = reserve.address().port; await new Promise(resolve => reserve.close(resolve))
  const pipe = `\\\\.\\pipe\\threaddeck-embedded-verify-${process.pid}`
  const child = spawn(exe, ['--require-hardware', '--inspect-socket', pipe], { env: { ...process.env, LOCALAPPDATA: path.join(root, `state-${mode}`), THREADDECK_RUNE_PORT: port, THREADDECK_RUNE_GPU_REPORT: path.join(root, 'gpu.json'), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debugPort} --disable-background-networking` }, stdio: ['ignore', 'pipe', 'pipe'] })
  const exited = once(child, 'exit'); let stderr = '', socket, browser
  child.stderr.on('data', bytes => stderr += bytes)
  const pending = new Map(); let id = 0, buffer = ''
  try {
    for (let i = 0; i < 60; i++) {
      if (child.exitCode !== null) throw new Error(`Native app exited ${child.exitCode}: ${stderr}`)
      try { socket = await new Promise((resolve, reject) => { const s = net.connect(pipe, () => resolve(s)); s.once('error', reject) }); break } catch { await delay(100) }
    }
    assert.ok(socket, 'Native inspect pipe is available')
    socket.on('error', () => {})
    socket.on('data', bytes => {
      buffer += bytes
      for (let n; (n = buffer.indexOf('\n')) >= 0;) {
        const message = JSON.parse(buffer.slice(0, n)); buffer = buffer.slice(n + 1)
        const done = pending.get(message.id)
        if (done) { pending.delete(message.id); message.error ? done.reject(new Error(JSON.stringify(message.error))) : done.resolve(message.result) }
      }
    })
    async function rpc(method, params = {}) {
      const requestId = ++id
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => { pending.delete(requestId); reject(new Error(`RPC timeout: ${method}`)) }, 25000)
        pending.set(requestId, { resolve: value => { clearTimeout(timer); resolve(value) }, reject: error => { clearTimeout(timer); reject(new Error(`${method} ${JSON.stringify(params)}: ${error.message}`)) } })
        socket.write(JSON.stringify({ jsonrpc: '2.0', id: requestId, method, params }) + '\n')
      })
    }
    const wait = key => rpc('wait', { key, timeout: 15 })
    const click = key => rpc('input', { events: [{ t: 0, type: 'tap', key }] })
    async function status(text) {
      try { await rpc('wait', { text, timeout: 15 }) }
      catch (error) { await fs.writeFile(path.join(root, 'live-tree.json'), JSON.stringify(await rpc('tree'), null, 2)); throw error }
    }
    async function nativeKey(key) {
      assert.ok(['{ESC}', '{TAB}'].includes(key))
      await new Promise((resolve, reject) => execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', `(New-Object -ComObject WScript.Shell).SendKeys('${key}')`], error => error ? reject(error) : resolve()))
      await delay(400)
    }
    async function connectRenderer() {
      let last
      for (let i = 0; i < 40; i++) {
        try { return await chromium.connectOverCDP(`http://127.0.0.1:${debugPort}`, { timeout: 1500 }) }
        catch (error) { last = error; await delay(100) }
      }
      throw last
    }
    await rpc('hello')
    await wait('thread-0'); await click('thread-0')
    if (mode === 'video') {
      const play = 'play-video-100000000000000501', host = 'video-host-100000000000000501'
      await wait(play)
      await wait('inline-image-100000000000000501')
      assert.equal((await rpc('find', { key: host })).total, 0)
      await click(play); await wait(host)
      await wait('composer-1580548865910898688')
      browser = await connectRenderer()
      const page = browser.contexts().flatMap(c => c.pages())[0]
      await page.waitForFunction(() => {
        const video = document.querySelector('video')
        return video?.videoWidth === 320 && video.currentTime > 0
      }, null, { timeout: 10000 })
      const control = page.locator('button')
      if (await page.locator('video').evaluate(video => video.paused)) await page.getByRole('button', { name: 'Play' }).click()
      await control.hover({ timeout: 5000 })
      await page.getByRole('button', { name: 'Pause' }).click({ timeout: 5000 })
      assert.equal(await page.locator('video').evaluate(video => video.paused), true)
      await page.locator('video').evaluate(video => { video.currentTime = 3 })
      await page.waitForFunction(() => Math.abs(document.querySelector('video').currentTime - 3) < .1)
      await page.getByRole('button', { name: 'Play' }).click()
      await page.waitForFunction(() => document.querySelector('video').currentTime > 3)
      await click(play)
      await delay(500)
      assert.equal((await rpc('find', { key: host })).total, 0)
      await rpc('quit', { confirm: true }); await exited
      console.log('PASS: real inline MP4 playback, seek and close in the Windows Rune conversation.')
      return
    }
    await wait('preview-100000000000000501'); await click('preview-100000000000000501')
    await rpc('window.resize', { width: 1280, height: 780 })
    await wait('render-html-preview'); await click('render-html-preview')
    await wait('html-preview-safe'); await click(mode === 'safe' ? 'html-preview-safe' : 'html-preview-unsafe')
    try { await rpc('wait', { text: `Embedded ${mode === 'safe' ? 'static' : 'interactive'} HTML loaded`, timeout: 15 }) }
    finally { await fs.writeFile(path.join(root, 'live-tree.json'), JSON.stringify(await rpc('tree'), null, 2)) }
    browser = await connectRenderer()
    const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url() === 'http://threaddeck-preview.localhost/document')
    assert.ok(page)
    if (mode === 'safe') {
      assert.equal(await page.evaluate(() => window.__executed), undefined)
      await rpc('window.foreground')
      await page.locator('#counter').click()
      assert.equal(await page.locator('#counter').textContent(), 'Count: 0')
      await nativeKey('{ESC}')
      await wait('composer-1580548865910898688')
      assert.equal((await rpc('find', { key: 'attachment-preview-document' })).total, 0)
      await rpc('quit', { confirm: true }); await exited
      console.log('PASS: live embedded Safe blocks scripts; native Escape closes the attachment.')
      return
    }
    assert.equal(await page.evaluate(() => window.__executed), true)
    await page.locator('#counter').click(); await page.locator('#counter').click()
    assert.equal(await page.locator('#counter').textContent(), 'Count: 2')
    await rpc('window.foreground')
    await delay(300)
    await new Promise((resolve, reject) => execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', `
Add-Type -AssemblyName System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices; public class CaptureRect { [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out R rect); public struct R { public int L,T,Ri,B; } }'
$h=(Get-Process -Id ${child.pid}).MainWindowHandle
if($h -eq 0){throw 'Owned verification window unavailable'}
$r=New-Object CaptureRect+R
if(-not [CaptureRect]::GetWindowRect($h,[ref]$r)){throw 'Cannot read owned window bounds'}
$b=New-Object System.Drawing.Bitmap(($r.Ri-$r.L),($r.B-$r.T))
$g=[System.Drawing.Graphics]::FromImage($b)
try{$g.CopyFromScreen($r.L,$r.T,0,0,$b.Size);$b.Save('${path.join(root, 'embedded-html-window.png').replaceAll("'", "''")}')}finally{$g.Dispose();$b.Dispose()}
`], error => error ? reject(error) : resolve()))
    await rpc('window.foreground')
    await page.locator('#counter').click()
    await nativeKey('{TAB}')
    await delay(300)
    assert.equal((await rpc('find', { key: 'preview-change-mode' })).match.focused, true)
    await page.screenshot({ path: path.join(root, 'embedded-html.png') })
    const before = await page.evaluate(() => [innerWidth, innerHeight])
    await rpc('window.resize', { width: 1100, height: 760 })
    await page.waitForFunction(([w, h]) => innerWidth !== w || innerHeight !== h, before)
    assert.equal(await page.locator('#counter').textContent(), 'Count: 3', 'Resize preserves the document')
    await click('preview-change-mode')
    await status('Embedded static HTML loaded')
    assert.ok(page.isClosed(), 'Switching Safe destroys the interactive renderer')
    await browser.close(); browser = undefined
    await click('preview-source'); await wait('preview-source-scroll')
    await delay(2000)
    await fs.rename(path.join(root, 'threaddeck-html-preview.exe'), path.join(root, 'unavailable-helper.exe'))
    try {
      await click('render-html-preview')
      await status('Could not start isolated HTML companion')
      await click('preview-source'); await wait('preview-source-scroll')
    } finally {
      await fs.rename(path.join(root, 'unavailable-helper.exe'), path.join(root, 'threaddeck-html-preview.exe'))
    }
    await rpc('quit', { confirm: true })
    await Promise.race([exited, delay(10000).then(() => { throw new Error('Native app did not close') })])
    assert.equal(child.exitCode, 0, stderr)
    console.log('PASS: live native embedded interactive counter, resize without reload, Safe replacement with scripts blocked, Source teardown and missing companion recovery; no offscreen/standalone substitution.')
  } finally {
    if (socket) socket.destroy()
    if (child.exitCode === null) { child.kill(); await exited }
    if (browser) await browser.close().catch(() => {})
    await fs.writeFile(path.join(root, 'main-stderr.log'), stderr)
    await delay(1500)
  }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
