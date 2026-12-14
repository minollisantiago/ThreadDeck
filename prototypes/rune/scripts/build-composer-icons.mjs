// Measured composer glyphs from src/chat/composer.tsx and pane.tsx.
import React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as lucide from 'lucide-react'
import { mkdir, writeFile } from 'node:fs/promises'
const target = new URL('../assets/composer/', import.meta.url)
await mkdir(target, { recursive: true })
for (const name of ['Paperclip', 'Cpu', 'ChevronDown', 'Expand', 'Mic', 'ArrowUp', 'ArrowDown', 'Square', 'ChevronRight']) {
  const svg = renderToStaticMarkup(React.createElement(lucide[name], { size: 24, strokeWidth: 2 }))
  await writeFile(new URL(`${name}.svg`, target), `<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${svg.replace(/^<svg[^>]*>/, '').replace(/<\/svg>$/, '')}</g>\n`)
}
