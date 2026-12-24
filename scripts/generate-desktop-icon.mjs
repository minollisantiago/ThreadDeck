import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { chromium } from '@playwright/test'

// Reuse the actual app favicon, with PNG-backed ICO entries for modern Windows.
const source = await readFile(new URL('../src/assets/favicon.svg', import.meta.url), 'utf8')
const sizes = [16, 24, 32, 48, 64, 128, 256]
const browser = await chromium.launch(process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH
  ? { executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH } : {})
try {
  const images = []
  const page = await browser.newPage({ deviceScaleFactor: 1 })
  for (const size of sizes) {
    await page.setViewportSize({ width: size, height: size })
    await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block;width:100vw;height:100vh}</style>${source}`)
    images.push(await page.screenshot({ omitBackground: true }))
  }
  const header = Buffer.alloc(6 + sizes.length * 16)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(sizes.length, 4)
  let offset = header.length
  for (const [index, size] of sizes.entries()) {
    const entry = 6 + index * 16
    header[entry] = header[entry + 1] = size === 256 ? 0 : size
    header.writeUInt16LE(1, entry + 4)
    header.writeUInt16LE(32, entry + 6)
    header.writeUInt32LE(images[index].length, entry + 8)
    header.writeUInt32LE(offset, entry + 12)
    offset += images[index].length
  }
  await writeFile(new URL('../electron/ThreadDeck.ico', import.meta.url), Buffer.concat([header, ...images]))
  // Native windows, the splash and chat use the same full-colour, transparent artwork.
  await writeFile(new URL('../electron/brand.png', import.meta.url), images[sizes.indexOf(128)])
  const avatars = new URL('../src/assets/hush/', import.meta.url)
  await mkdir(avatars, { recursive: true })
  await page.setViewportSize({ width: 128, height: 128 })
  // The launcher has a 3-unit transparent margin; chat fills the whole profile circle.
  const portrait = source.replace('viewBox="0 0 128 128"', 'viewBox="3 3 122 122"')
  const poses = {
    ready: '',
    thinking: '<g fill="#fff8d2"><circle cx="86" cy="33" r="2"/><circle cx="93" cy="28" r="3"/><circle cx="101" cy="23" r="4"/></g>',
    reading: '<path fill="#fff8d2" d="M25 98L64 106 103 98V117L64 125 25 117Z"/><path fill="#ff5d76" d="M25 102L64 110 103 102V121L64 128 25 121Z"/><path stroke="#180f2b" stroke-width="2" d="M64 110V128"/>',
    asleep: '<style>.lid{display:none}</style><path d="M25 73Q41 93 58 73M70 73Q87 93 103 73" fill="none" stroke="#fff8d2" stroke-width="6" stroke-linecap="round"/>',
  }
  for (const [pose, art] of Object.entries(poses)) {
    const svg = portrait.replace('</svg>', `<g clip-path="url(#edge)">${art}</g></svg>`)
    await page.setContent(`<style>body{margin:0}svg{display:block}</style>${svg}`)
    await writeFile(new URL(`${pose}.png`, avatars), await page.screenshot({ omitBackground: true }))
  }
  console.log('Generated electron/ThreadDeck.ico from the app favicon (16–256px).')
} finally { await browser.close() }
