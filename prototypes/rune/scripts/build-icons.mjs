// The full-colour brand and chat poses come from scripts/generate-desktop-icon.mjs.
import { chromium } from '@playwright/test'
import React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as lucide from 'lucide-react'
import { mkdir } from 'node:fs/promises'
const target = new URL('../assets/icons/', import.meta.url)
await mkdir(target, { recursive: true })
const browser = await chromium.launch({ headless: true })
const page = await browser.newPage({ viewport: { width: 64, height: 64 }, deviceScaleFactor: 1 })
const requested = process.argv.slice(2)
const sidebarIcons = ['Plus', 'FolderPlus', 'ChevronsDownUp', 'ChevronsUpDown', 'CheckCheck', 'Group', 'CircleAlert', 'Repeat2', 'Inbox', 'CircleDashed', 'CircleCheck', 'CircleX', 'CalendarDays', 'FileCode2', 'ShieldCheck', 'ArrowUpRight', 'MessageSquare', 'CalendarRange', 'ChevronLeft', 'SlidersHorizontal']
for (const name of requested.length ? requested : ['PanelLeft', 'MessagesSquare', 'Search', 'SearchCode', 'Sun', 'Moon', 'Settings', 'UserRound', 'RefreshCw', 'ChevronDown', 'ChevronRight', 'Hash', 'Ellipsis', 'X', 'Keyboard', 'ExternalLink', 'Link', 'Check', 'Copy', 'Paperclip', 'ArrowUp', 'ListPlus', 'Expand', 'Minimize2', 'Newspaper', 'Pin', 'AppWindow', 'ArrowLeft', 'ArrowRight', 'Folder', 'Pencil', 'Clock3', 'Lightbulb', 'Puzzle', 'Mic', 'Play', 'Trash2', 'Layers', 'GitCompareArrows', 'FlaskConical']) {
  const svg = renderToStaticMarkup(React.createElement(lucide[name], { size: 64, color: 'white', strokeWidth: sidebarIcons.includes(name) ? 2 : 1.8 }))
  await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block}</style>${svg}`)
  await page.screenshot({ path: new URL(`${name}.png`, target).pathname, omitBackground: true })
}
if (requested.length) { await browser.close(); process.exit(0) }
for (const name of sidebarIcons) {
  const svg = renderToStaticMarkup(React.createElement(lucide[name], { size: 64, color: 'white', strokeWidth: 2 }))
  await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block}</style>${svg}`)
  await page.screenshot({ path: new URL(`${name}.png`, target).pathname, omitBackground: true })
}
await browser.close()
