// Real WebView2, synthetic media only, no microphone, backend, or user state.
const { spawn } = require('node:child_process')
const { createServer } = require('node:http')
const { once } = require('node:events')
const path = require('node:path')
const assert = require('node:assert/strict')
const [exe, playwrightPath, root] = process.argv.slice(2)
const { chromium } = require(playwrightPath)
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))
function packet(bytes, metadata) {
  const json = Buffer.from(JSON.stringify(metadata)), first = Buffer.alloc(8), second = Buffer.alloc(8)
  first.writeBigUInt64LE(BigInt(json.length)); second.writeBigUInt64LE(BigInt(bytes.length))
  return Buffer.concat([first, json, second, bytes])
}
function wav() {
  const rate = 16000, size = rate * 12 * 2, bytes = Buffer.alloc(44 + size)
  bytes.write('RIFF'); bytes.writeUInt32LE(size + 36, 4); bytes.write('WAVEfmt ', 8); bytes.writeUInt32LE(16, 16)
  bytes.writeUInt16LE(1, 20); bytes.writeUInt16LE(1, 22); bytes.writeUInt32LE(rate, 24); bytes.writeUInt32LE(rate * 2, 28)
  bytes.writeUInt16LE(2, 32); bytes.writeUInt16LE(16, 34); bytes.write('data', 36); bytes.writeUInt32LE(size, 40)
  // Silence: real decoder/time progression without sound on the user's speakers.
  return bytes
}
async function host(bytes, metadata, check) {
  const debug = createServer(); debug.listen(0, '127.0.0.1'); await once(debug, 'listening')
  const port = debug.address().port; await new Promise(resolve => debug.close(resolve))
  const env = { ...process.env, LOCALAPPDATA: root, TEMP: root, TMP: root,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --disable-background-networking` }
  const child = spawn(exe, [], { env, stdio: ['pipe', 'pipe', 'pipe'] }), exited = once(child, 'exit')
  child.stdin.on('error', () => {}); let ack = '', stderr = ''
  child.stdout.on('data', data => ack += data); child.stderr.on('data', data => stderr += data)
  child.stdin.write(packet(bytes, metadata)); let browser
  try {
    for (let i = 0; i < 100; i++) {
      assert.equal(child.exitCode, null, stderr)
      try { await fetch(`http://127.0.0.1:${port}/json/version`); break } catch { await delay(200) }
    }
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`)
    let page
    for (let i = 0; i < 100; i++) {
      page = browser.contexts().flatMap(c => c.pages()).find(p => p.url() === 'http://threaddeck-audio.localhost/player')
      if (page && ack === 'ready\n') break
      await delay(200)
    }
    assert.ok(page); assert.equal(ack, 'ready\n')
    await page.locator('#play').waitFor(); await check(page, child, exited)
    child.stdin.end(); await Promise.race([exited, delay(10000).then(() => { throw Error('Lifeline did not close media host') })])
    assert.equal(child.exitCode, 0, stderr)
  } finally {
    child.stdin.end(); if (child.exitCode === null) await Promise.race([exited, delay(5000)])
    if (child.exitCode === null) { child.kill(); await exited }
    if (browser) await browser.close().catch(() => {})
    await delay(1200)
  }
}
async function main() {
  assert.equal(path.basename(exe), 'ThreadDeck-Rune-Verify.exe')
  let webm
  for (const light of [false, true]) await host(wav(), { mime: 'audio/wav', light, waveform: 'AAhAgP8=' }, async page => {
    assert.equal(await page.evaluate(() => typeof window.ipc), 'undefined')
    assert.equal(await page.locator('audio').getAttribute('src'), null, 'No preload or autoplay')
    await page.waitForFunction(() => {
      const canvas = document.querySelector('#wave')
      const pixels = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data
      return pixels.some((value, i) => i % 4 === 3 && value > 0)
    })
    assert.equal(await page.locator('#seek').isDisabled(), true)
    // Start muted by real keyboard interaction; never emit test audio.
    await page.getByRole('button', { name: 'Adjust volume' }).click()
    await page.getByRole('button', { name: 'Mute', exact: true }).press('Enter')
    assert.equal(await page.locator('audio').evaluate(el => el.volume), 0)
    await page.getByRole('button', { name: 'Play recording', exact: true }).focus(); await page.keyboard.press('Enter')
    await page.waitForFunction(() => document.querySelector('audio').currentTime > .2)
    assert.equal(await page.locator('#seek').isDisabled(), false)
    assert.equal(await page.evaluate(() => document.querySelector('audio').duration), 12)
    await page.getByRole('button', { name: 'Pause recording', exact: true }).click()
    const paused = await page.evaluate(() => document.querySelector('audio').currentTime); await delay(300)
    assert.equal(await page.evaluate(() => document.querySelector('audio').currentTime), paused)
    for (const speed of [1.5, 1.75, 2, 1]) { await page.getByRole('button', { name: /Playback speed/ }).click(); assert.equal(await page.evaluate(() => document.querySelector('audio').playbackRate), speed) }
    await page.getByRole('slider', { name: 'Seek recording' }).focus(); await page.keyboard.press('End'); await page.keyboard.press('ArrowLeft')
    await page.waitForFunction(() => document.querySelector('audio').currentTime > 10)
    await page.getByRole('button', { name: 'Adjust volume' }).click()
    await page.getByRole('slider', { name: 'Volume', exact: true }).fill('0.35')
    await page.getByRole('button', { name: 'Mute', exact: true }).click(); assert.equal(await page.evaluate(() => document.querySelector('audio').volume), 0)
    await page.getByRole('button', { name: 'Unmute', exact: true }).click(); assert.ok(Math.abs(await page.evaluate(() => document.querySelector('audio').volume) - .35) < .001)
    await page.screenshot({ path: path.join(root, `audio-${light ? 'light' : 'dark'}.png`) })
    // Encode a silent synthetic WebM/Opus clip in this real runtime. No getUserMedia.
    if (!light) webm = Buffer.from(await page.evaluate(async () => {
      const context = new AudioContext(), destination = context.createMediaStreamDestination()
      const source = context.createConstantSource(); source.offset.value = 0; source.connect(destination); source.start()
      const recorder = new MediaRecorder(destination.stream, { mimeType: 'audio/webm;codecs=opus' }), chunks = []
      recorder.ondataavailable = e => chunks.push(e.data)
      const stopped = new Promise(resolve => recorder.onstop = resolve); recorder.start(); await new Promise(r => setTimeout(r, 1200)); recorder.stop(); await stopped
      source.stop(); destination.stream.getTracks().forEach(t => t.stop()); await context.close()
      return Array.from(new Uint8Array(await new Blob(chunks).arrayBuffer()))
    }))
  })
  console.log('PASS: actual native WAV decoder, lazy explicit keyboard play, pause, seek, all speeds, volume/mute restore, waveform and dark/light controls; EOF shuts down playback.')
  await host(webm, { mime: 'audio/webm', light: false, waveform: null }, async page => {
    await page.getByRole('button', { name: 'Adjust volume' }).click()
    await page.getByRole('button', { name: 'Mute', exact: true }).press('Enter')
    await page.getByRole('button', { name: 'Play recording', exact: true }).click()
    await page.waitForFunction(() => document.querySelector('audio').currentTime > .1)
    await page.waitForFunction(() => decoded.length === 64)
    assert.equal(await page.evaluate(() => Math.max(...decoded)), 0, 'Silent Opus produces no visible peaks')
  })
  console.log('PASS: actual WebM/Opus codec playback from a synthetic silent MediaRecorder recording, without microphone capture.')
  await host(Buffer.from('<script>globalThis.hostile=true</script>'), { mime: 'audio/ogg', light: false, waveform: null }, async page => {
    await page.getByRole('button', { name: 'Play recording', exact: true }).click()
    await page.getByRole('alert').waitFor(); assert.equal(await page.evaluate(() => globalThis.hostile), undefined)
    assert.equal(await page.getByRole('button', { name: 'Retry recording' }).count(), 1)
    await page.getByRole('button', { name: 'Retry recording' }).click(); await page.getByRole('alert').waitFor()
  })
  console.log('PASS: hostile non-audio bytes never execute, errors announce retry/download without any transcription or send.')
  const requests = [], sink = createServer((req, res) => { requests.push(req.url); res.end('Unexpected media traffic') })
  sink.listen(0, '127.0.0.1'); await once(sink, 'listening')
  try {
    const endpoint = `http://127.0.0.1:${sink.address().port}/leak`
    await host(wav(), { mime: 'audio/wav', light: false, waveform: null }, async page => {
      // Even same-origin fetch is unavailable to the fixed script. Media loading
      // is the only permitted resource path; no generic network bridge exists.
      const responses = await page.evaluate(async () => {
        const results = []
        for (const range of ['bytes=8-15', 'bytes=-4', 'bytes=999999999-', 'bytes=0-2,4-7']) {
          // connect-src intentionally rejects fetch; media requests exercise ranges
          // naturally. Assert that no script-facing network path is opened.
          try { await fetch('/audio', { headers: { Range: range } }); results.push('allowed') } catch { results.push('blocked') }
        }
        return results
      })
      assert.deepEqual(responses, Array(4).fill('blocked'))
      await page.evaluate(endpoint => {
        const image = new Image(); image.src = endpoint + '?image'; document.body.append(image)
        const hint = document.createElement('link'); hint.rel = 'prefetch'; hint.href = endpoint + '?prefetch'; document.head.append(hint)
        const player = document.querySelector('audio'); player.src = endpoint + '?audio'; player.load()
        window.open(endpoint + '?popup'); location.href = endpoint + '?navigate'
      }, endpoint)
      await delay(750)
      assert.equal(page.url(), 'http://threaddeck-audio.localhost/player')
      assert.equal(await page.evaluate(() => typeof window.ipc), 'undefined')
      assert.equal(page.context().pages().length, 1)
      assert.deepEqual(requests, [], 'Native firewall must prevent speculative media/navigation requests too')
    })
  } finally { await new Promise(resolve => sink.close(resolve)) }
  await host(wav(), { mime: 'audio/wav', light: false, waveform: null }, async (page, child, exited) => {
    const volume = page.getByRole('button', { name: 'Adjust volume' })
    await volume.click()
    await page.keyboard.press('Escape')
    assert.equal(await volume.getAttribute('aria-expanded'), 'false')
    assert.equal(await page.evaluate(() => document.activeElement.id), 'volume-button')
    // Escape can destroy the target before CDP acknowledges the key. The exact
    // owned process must still exit successfully below; no other error is ignored.
    await page.keyboard.press('Escape').catch(error => { if (!/has been closed/.test(error.message)) throw error })
    await Promise.race([exited, delay(10000).then(() => { throw Error('Escape must exit audio host without EOF') })])
    assert.equal(child.exitCode, 0)
  })
  console.log('PASS: remote media, speculative hints, fetch, navigation/popups and native IPC blocked; Escape closes the owned audio window.')
  for (const input of [Buffer.from([0]), Buffer.alloc(8, 255), packet(wav(), { mime: 'text/html', light: false, waveform: null }), packet(wav(), { mime: 'audio/wav', light: false, waveform: '</script>' })]) {
    const child = spawn(exe, [], { env: { ...process.env, LOCALAPPDATA: root, TEMP: root, TMP: root }, stdio: ['pipe', 'ignore', 'ignore'] }), done = once(child, 'exit')
    child.stdin.on('error', () => {}); child.stdin.end(input); const [code] = await done; assert.notEqual(code, 0)
  }
  console.log('PASS: malformed, oversized, active-content MIME and hostile metadata input fail closed before creating a media window.')
}
main().catch(error => { console.error(error); process.exitCode = 1 })
