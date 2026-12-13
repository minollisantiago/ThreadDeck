// Actual native WebView2, synthetic streams only. Never call real getUserMedia.
const { spawn } = require('node:child_process')
const { createServer } = require('node:http')
const { once } = require('node:events')
const path = require('node:path')
const assert = require('node:assert/strict')
const [exe, playwrightPath, root] = process.argv.slice(2)
const { chromium } = require(playwrightPath)
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))
async function host(light, check) {
  const debug = createServer(); debug.listen(0, '127.0.0.1'); await once(debug, 'listening')
  const port = debug.address().port; await new Promise(resolve => debug.close(resolve))
  const child = spawn(exe, [], { env: { ...process.env, LOCALAPPDATA: root, TEMP: root, TMP: root,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --disable-background-networking` }, stdio: ['pipe', 'pipe', 'pipe'] })
  const exited = once(child, 'exit'); let output = Buffer.alloc(0), stderr = '', browser
  child.stdin.on('error', () => {}); child.stdout.on('data', data => output = Buffer.concat([output, data])); child.stderr.on('data', data => stderr += data)
  child.stdin.write(Buffer.from([Number(light)]))
  try {
    for (let i = 0; i < 100; i++) { assert.equal(child.exitCode, null, stderr); try { await fetch(`http://127.0.0.1:${port}/json/version`); break } catch { await delay(200) } }
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
    let page
    for (let i = 0; i < 100; i++) { page = browser.contexts().flatMap(c => c.pages()).find(p => p.url() === 'http://threaddeck-recorder.localhost/recorder'); if (page) break; await delay(200) }
    assert.ok(page); await page.getByRole('button', { name: 'Start recording', exact: true }).waitFor()
    // Replace before any click. Recording audio exists only in a disconnected
    // WebAudio destination. It is never connected to the speakers or microphone.
    await page.evaluate(() => {
      globalThis.testCalls = 0; globalThis.testTracks = []
      navigator.mediaDevices.getUserMedia = async constraints => {
        testCalls++; if (JSON.stringify(constraints) !== '{"audio":true,"video":false}') throw Error('Unexpected constraints')
        const context = new AudioContext(), destination = context.createMediaStreamDestination(), source = context.createOscillator()
        source.connect(destination); source.start(); globalThis.testContext = context; globalThis.testSource = source
        testTracks.push(...destination.stream.getTracks()); return destination.stream
      }
    })
    assert.equal(await page.evaluate(() => testCalls), 0)
    await check(page, child, exited)
    child.stdin.end(); await Promise.race([exited, delay(10000).then(() => { throw Error('Recorder lifeline did not close') })])
    assert.equal(child.exitCode, 0, stderr); return output
  } finally {
    child.stdin.end(); if (child.exitCode === null) await Promise.race([exited, delay(5000)])
    if (child.exitCode === null) { child.kill(); await exited }
    if (browser) await browser.close().catch(() => {}); await delay(1000)
  }
}
async function keyboard(page, name) { await page.getByRole('button', { name, exact: true }).focus(); await page.keyboard.press('Enter'); await delay(80) }
async function main() {
  assert.equal(path.basename(exe), 'ThreadDeck-Rune-Verify.exe')
  for (const light of [false, true]) {
    const output = await host(light, async (page, child, exited) => {
      await keyboard(page, 'Start recording'); await page.waitForFunction(() => document.querySelector('#meter').value > .1)
      assert.equal(await page.evaluate(() => testCalls), 1)
      await delay(1200); await keyboard(page, 'Pause recording')
      const before = await page.locator('#clock').textContent(); await delay(1200); assert.equal(await page.locator('#clock').textContent(), before)
      await keyboard(page, 'Resume recording'); await delay(1200); await keyboard(page, 'Finish recording')
      await page.getByRole('button', { name: 'Attach recording', exact: true }).waitFor()
      assert.ok(await page.evaluate(() => testTracks.every(t => t.readyState === 'ended')))
      assert.equal(await page.locator('#meter').evaluate(element => element.value), 0)
      assert.match(await page.locator('#preview').getAttribute('src'), /^blob:/)
      await page.screenshot({ path: path.join(root, `recorder-${light ? 'light' : 'dark'}.png`) })
      await keyboard(page, 'Attach recording'); await exited
    })
    const metaSize = Number(output.readBigUInt64LE()), meta = JSON.parse(output.subarray(8, 8 + metaSize))
    assert.deepEqual(meta, { mime: 'audio/webm' }); const size = Number(output.readBigUInt64LE(8 + metaSize))
    assert.ok(size > 0 && size <= 10 * 1024 * 1024); assert.equal(output.length, 16 + metaSize + size)
    assert.equal(output.subarray(16 + metaSize, 20 + metaSize).toString('hex'), '1a45dfa3')
  }
  console.log('PASS: generated native WebM recording, genuine signal meter, keyboard start/pause/resume/finalize, paused duration excluded, tracks released, preview and one bounded explicit attach; dark/light.')
  await host(false, async page => {
    await page.evaluate(() => navigator.mediaDevices.getUserMedia = async () => { throw Error('Synthetic permission denied') })
    await keyboard(page, 'Start recording'); await page.getByRole('alert').filter({ hasText: 'Synthetic permission denied' }).waitFor()
    assert.equal(await page.getByRole('button', { name: 'Start recording', exact: true }).count(), 1)
  })
  console.log('PASS: denied microphone announces an error and returns to explicit retry, never attaches or sends.')
  const cancelled = await host(false, async (page, child, exited) => {
    await keyboard(page, 'Start recording'); await page.waitForFunction(() => document.querySelector('#meter').value > .1)
    await page.keyboard.press('Escape').catch(error => { if (!/has been closed/.test(error.message)) throw error }); await exited
  }); assert.equal(cancelled.length, 0)
  await host(false, async page => {
    await keyboard(page, 'Start recording'); await page.waitForFunction(() => document.querySelector('#meter').value > .1)
    // Advance the real production clock, not the limit or the stop implementation.
    await page.evaluate(() => { const now = performance.now.bind(performance); performance.now = () => now() + 300100 })
    await page.getByRole('button', { name: 'Attach recording', exact: true }).waitFor()
    assert.ok(await page.evaluate(() => testTracks.every(t => t.readyState === 'ended')))
  })
  console.log('PASS: Escape discards without bytes; five-active-minute limit finalizes and releases generated devices; stdin EOF closes owned host.')
  const requests = [], sink = createServer((req, res) => { requests.push(req.url); res.end('unexpected') })
  sink.listen(0, '127.0.0.1'); await once(sink, 'listening')
  try {
    await host(false, async page => {
      const endpoint = `http://127.0.0.1:${sink.address().port}/leak`
      await page.evaluate(endpoint => {
        const image = new Image(); image.src = endpoint; document.body.append(image)
        const hint = document.createElement('link'); hint.rel = 'prefetch'; hint.href = endpoint; document.head.append(hint)
        fetch(endpoint).catch(() => {}); window.open(endpoint); location.href = endpoint
      }, endpoint)
      await delay(750); assert.equal(page.url(), 'http://threaddeck-recorder.localhost/recorder'); assert.equal(page.context().pages().length, 1); assert.deepEqual(requests, [])
    })
  } finally { await new Promise(resolve => sink.close(resolve)) }
  console.log('PASS: trusted recorder exact-document firewall denies fetch, speculative traffic, navigation and popups; no backend or app privileges.')
}
main().catch(error => { console.error(error); process.exitCode = 1 })
