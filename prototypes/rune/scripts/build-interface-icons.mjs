// Keep interface popup glyphs identical to src/components/header-controls.tsx.
import React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as lucide from 'lucide-react'
import { mkdir, writeFile } from 'node:fs/promises'

const target = new URL('../assets/interface/', import.meta.url)
await mkdir(target, { recursive: true })
for (const name of ['Settings', 'X', 'Github', 'Keyboard']) {
  const svg = renderToStaticMarkup(React.createElement(lucide[name], { size: 24, strokeWidth: 2 }))
  const body = svg.replace(/^<svg[^>]*>/, '').replace(/<\/svg>$/, '')
  await writeFile(new URL(`${name}.svg`, target), `<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</g>\n`)
}
