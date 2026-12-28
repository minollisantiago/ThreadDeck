// Exact vector strokes from the production workspace rail; no new icon package.
import React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as lucide from 'lucide-react'
import { mkdir, writeFile } from 'node:fs/promises'

const target = new URL('../assets/rail/', import.meta.url)
await mkdir(target, { recursive: true })
for (const name of ['MessagesSquare', 'CalendarDays', 'Lightbulb', 'CalendarRange', 'AudioLines', 'Puzzle', 'Sun', 'Moon', 'Settings', 'Newspaper', 'Monitor']) {
  const svg = renderToStaticMarkup(React.createElement(lucide[name], { size: 24, strokeWidth: 2 }))
  const body = svg.replace(/^<svg[^>]*>/, '').replace(/<\/svg>$/, '')
  await writeFile(new URL(`${name}.svg`, target), `<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${body}</g>\n`)
}
// src/chat/sidebar-toggle.tsx uses this custom glyph, not Lucide PanelLeft.
await writeFile(new URL('SidebarToggle.svg', target), '<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9 4v16m4-11 3 3-3 3"/></g>\n')
