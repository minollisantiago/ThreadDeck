// node scripts/brand-sheet.prototype.mjs [--serve] · isolated, self-contained brand study
import { chromium } from '@playwright/test'
import { build } from 'esbuild'
import { createServer } from 'node:http'
import { mkdir, readFile, writeFile } from 'node:fs/promises'

const root = 'src/assets/brand.prototype'
const out = 'artifacts/branding/ThreadDeck.html'
const browser = await chromium.launch()
let marks
try {
  const page = await browser.newPage()
  await page.goto(new URL('../src/assets/app-icon.prototype.html', import.meta.url).href)
  marks = await page.evaluate(() => [3,10].map(i => decodeURIComponent(designs[i].src.split(',')[1])))
} finally { await browser.close() }
marks.push(await readFile(`${root}/evenstar.svg`, 'utf8'))
const bundle = await build({ entryPoints: [`${root}/sheet.jsx`], bundle: true, write: false, jsx: 'automatic',
  minify: true, loader: { '.png': 'dataurl', '.svg': 'dataurl' }, define: { ORIGINALS: JSON.stringify(marks) } })
const css = await readFile(`${root}/sheet.css`, 'utf8')
const font = await readFile('public/fonts/JetBrainsMono-Regular.woff2', 'base64')
const html = `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex"><meta name="referrer" content="no-referrer"><title>ThreadDeck · Hush identity studies</title>
<style>@font-face{font-family:Jet;src:url(data:font/woff2;base64,${font})}${css}</style>
<div id="root"></div><script>${bundle.outputFiles[0].text.replaceAll('</script', '<\\/script')}</script></html>`
await mkdir('artifacts/branding', { recursive: true })
await writeFile(out, html)
if (process.argv.includes('--serve')) {
  createServer(async (req,res) => {
    if (!['GET','HEAD'].includes(req.method) || req.url.split('?')[0] !== '/') return res.writeHead(404).end()
    res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store',
      'Content-Security-Policy': "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; font-src data:; base-uri 'none'; frame-ancestors 'none'; form-action 'none'" })
    res.end(await readFile(out))
  }).listen(4287, '127.0.0.1', () => console.log('Local: http://127.0.0.1:4287'))
}
