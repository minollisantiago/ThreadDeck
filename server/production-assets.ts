import { readdir, readFile } from 'node:fs/promises'
import type { RequestListener } from 'node:http'
import path from 'node:path'

const contentTypes: Record<string, string> = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8', '.txt': 'text/plain; charset=utf-8',
  '.woff2': 'font/woff2', '.svg': 'image/svg+xml', '.png': 'image/png', '.apng': 'image/apng',
}

export async function productionAssets(directory: string): Promise<RequestListener> {
  // Vite clears dist on rebuild. Keep the entry point and its lazy chunks
  // together for the lifetime of this server, including long-lived windows.
  const files = new Map<string, Buffer>()
  files.set('/index.html', await readFile(path.join(directory, 'index.html')))
  const entries = await readdir(directory, { recursive: true, withFileTypes: true })
  await Promise.all(entries.filter(entry => entry.isFile()).map(async entry => {
    const file = path.join(entry.parentPath, entry.name)
    const url = '/' + path.relative(directory, file).split(path.sep).join('/')
    if (url.startsWith('/assets/') || url.startsWith('/fonts/')) files.set(url, await readFile(file))
  }))

  return (request, response) => {
    let pathname: string
    try {
      pathname = decodeURIComponent(new URL(request.url!, 'http://localhost').pathname)
    } catch { response.writeHead(404).end('Not found'); return }
    const url = pathname.startsWith('/assets/') || pathname.startsWith('/fonts/') ? pathname : '/index.html'
    const content = files.get(url)
    if (!content) { response.writeHead(404).end('Not found'); return }
    const extension = path.extname(url)
    const revalidate = url === '/index.html' || extension === '.png' || extension === '.apng'
    response.setHeader('Content-Type', contentTypes[extension] ?? 'application/octet-stream')
    response.setHeader('Cache-Control', revalidate ? 'no-cache' : 'public, max-age=31536000, immutable')
    response.end(content)
  }
}
