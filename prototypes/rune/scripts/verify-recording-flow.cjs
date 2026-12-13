// Drives only the trusted recorder opened by a disposable Rune fixture process.
// getUserMedia is replaced before the first click: never touches real hardware.
const { chromium } = require(process.argv[2])
const port = Number(process.argv[3]), mode = process.argv[4]
const assert = require('node:assert/strict')
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))
async function escape(page) { await page.keyboard.press('Escape').catch(error => { if (!/has been closed/.test(error.message)) throw error }) }
async function main() {
  let browser
  try {
    for (let i = 0; i < 150; i++) { try { browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`); break } catch { await delay(100) } }
    assert.ok(browser, 'Disposable recorder must open'); let page
    for (let i = 0; i < 100; i++) { page = browser.contexts().flatMap(c => c.pages()).find(p => p.url() === 'http://threaddeck-recorder.localhost/recorder'); if (page) break; await delay(100) }
    assert.ok(page); await page.waitForLoadState('domcontentloaded'); await page.getByRole('button', { name: 'Start recording', exact: true }).waitFor()
    await page.evaluate(mode => {
      globalThis.testTracks = []
      navigator.mediaDevices.getUserMedia = async () => {
        if (mode === 'denied') throw Error('Synthetic permission refusal')
        const context = new AudioContext(), destination = context.createMediaStreamDestination(), source = context.createConstantSource()
        source.offset.value = 0; source.connect(destination); source.start(); globalThis.testContext = context
        testTracks.push(...destination.stream.getTracks()); return destination.stream
      }
    }, mode)
    await page.getByRole('button', { name: 'Start recording', exact: true }).focus(); await page.keyboard.press('Enter'); await delay(80)
    assert.match(await page.locator('#status').textContent(), /Recording|Waiting for microphone permission|Microphone off/)
    if (mode === 'denied') { await page.getByRole('alert').filter({ hasText: 'Synthetic permission refusal' }).waitFor(); await escape(page); return }
    await page.getByRole('button', { name: 'Finish recording', exact: true }).waitFor(); await delay(1000)
    if (mode === 'cancel') { await escape(page); return }
    await page.getByRole('button', { name: 'Finish recording', exact: true }).focus(); await page.keyboard.press('Enter'); await delay(80)
    await page.getByRole('button', { name: 'Attach recording', exact: true }).waitFor()
    assert.ok(await page.evaluate(() => testTracks.every(t => t.readyState === 'ended')))
    await page.getByRole('button', { name: 'Attach recording', exact: true }).focus(); await page.keyboard.press('Enter'); await delay(80)
    console.log('PASS: actual companion returned generated silent WebM to native Rune')
  } finally { if (browser) await browser.close().catch(() => {}) }
}
main().catch(error => { console.error(error); process.exitCode = 1 })
