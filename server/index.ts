import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { Monitor } from './monitor.ts'
import { source } from './source.ts'
import { apiHandler } from './http.ts'
import { createSearch } from './search-worker.ts'
import { chatHandler } from './chat.ts'
import { projectHandler } from './projects.ts'
import { sessionHandler } from './sessions.ts'
import { Retention, retentionHandler } from './retention.ts'
import { scheduleHandler } from './schedules.ts'
import { ProposalStore } from './proposal-store.ts'
import { proposalHandler } from './proposals.ts'
import { UploadStore } from './upload-store.ts'
import { homedir } from 'node:os'
import { createPluginHost } from './plugins/index.ts'
import { pluginHandler } from './plugins/http.ts'

const root = fileURLToPath(new URL('..', import.meta.url))
const port = Number(process.env.PORT ?? 43127)
if (!Number.isInteger(port) || port < 1024 || port > 65535) throw new Error('Invalid PORT')
const production = process.argv.includes('--production')
const monitor = new Monitor(source)
const search = createSearch()
const api = apiHandler(monitor, port, search)
const chat = chatHandler(port)
const uploadStore = new UploadStore(process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck'))
const cleanUploads = () => { try { uploadStore.status(true) } catch (error) { console.error('Upload cleanup failed:', error instanceof Error ? error.message : 'Unknown error') } }
cleanUploads()
const uploadCleanup = setInterval(cleanUploads, 60 * 60 * 1000)
uploadCleanup.unref()
const projects = projectHandler(port)
const sessions = sessionHandler(port, monitor)
const schedules = scheduleHandler(port)
const proposalStore = new ProposalStore()
const retention = retentionHandler(port, new Retention(path.join(process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck'), 'session-exports'), source, monitor,
  () => proposalStore.references()))
const proposals = proposalHandler(port, proposalStore, monitor)
const pluginHost = createPluginHost()
const plugins = pluginHandler(port, pluginHost)
const vite = production ? null : await (await import('vite')).createServer({
  root, server: { middlewareMode: true, hmr: { port: port + 1, host: '127.0.0.1' } }, appType: 'spa',
})
const server = createServer((request, response) => {
  if (chat(request, response)) return
  if (projects(request, response)) return
  if (sessions(request, response)) return
  if (retention(request, response)) return
  if (schedules(request, response)) return
  if (proposals(request, response)) return
  if (plugins(request, response)) return
  if (api(request, response)) return
  if (vite) { vite.middlewares(request, response); return }
  void (async () => {
    try {
      const pathname = decodeURIComponent(new URL(request.url!, 'http://localhost').pathname)
      const filename = pathname.startsWith('/assets/') || pathname.startsWith('/fonts/') ? pathname.slice(1) : 'index.html'
      const file = path.resolve(root, 'dist', filename)
      if (!file.startsWith(path.join(root, 'dist') + path.sep)) { response.writeHead(404).end(); return }
      const content = await readFile(file)
      const type = file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.svg') ? 'image/svg+xml' : file.endsWith('.woff2') ? 'font/woff2' : file.endsWith('.txt') ? 'text/plain' : 'text/html'
      const image = file.endsWith('.apng') ? 'image/apng' : file.endsWith('.png') ? 'image/png' : null
      response.setHeader('Content-Type', image ?? `${type}; charset=utf-8`)
      response.setHeader('Cache-Control', filename === 'index.html' || image ? 'no-cache' : 'public, max-age=31536000, immutable')
      response.end(content)
    } catch { response.writeHead(404).end('Not found') }
  })()
})
// Loopback only: this dashboard contains private session titles and is not a public service.
server.listen(port, '127.0.0.1', () => {
  console.log(`ThreadDeck listening on http://localhost:${port}`)
  console.log(`Conversation search mode: ${process.env.THREADDECK_SEARCH_MODE ?? 'worker'}`)
})
monitor.start()
search.start()
let shuttingDown = false
for (const signal of ['SIGINT', 'SIGTERM'] as const) process.on(signal, () => {
  if (shuttingDown) return
  shuttingDown = true
  clearInterval(uploadCleanup)
  monitor.stop()
  void search.stop()
  void pluginHost.dispose()
  server.close(); server.closeAllConnections(); void vite?.close()
})
