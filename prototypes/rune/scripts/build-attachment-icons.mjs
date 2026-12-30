// Production attachment-row/audio glyphs, from the existing Lucide dependency.
import React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as lucide from 'lucide-react'
import { mkdir, writeFile } from 'node:fs/promises'
const target = new URL('../assets/attachments/', import.meta.url)
await mkdir(target, { recursive: true })
for (const name of ['File', 'FileArchive', 'FileCode2', 'FileSpreadsheet', 'FileText', 'Check', 'CircleAlert', 'Download', 'Eye', 'X', 'Image', 'Play', 'CornerUpRight', 'Pause', 'Mic', 'Trash2', 'RotateCcw', 'ArrowUp', 'Volume2', 'VolumeX', 'ArrowLeft', 'Copy']) {
  const svg = renderToStaticMarkup(React.createElement(lucide[name], { size: 24, strokeWidth: 2 }))
  await writeFile(new URL(`${name}.svg`, target), `<g fill="${name === 'Play' ? 'currentColor' : 'none'}" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${svg.replace(/^<svg[^>]*>/, '').replace(/<\/svg>$/, '')}</g>\n`)
}
