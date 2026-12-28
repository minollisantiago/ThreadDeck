import type { IncomingMessage, ServerResponse } from 'node:http'
import { z } from 'zod'
import { pluginIdSchema, pluginMutationSchema } from '../../shared/plugins.ts'
import { trustedRequest } from '../http.ts'
import { PluginError, type PluginHost } from './host.ts'

export function pluginHandler(port: number, host: PluginHost) {
  return (request: IncomingMessage, response: ServerResponse) => {
    const pathname = request.url?.split('?')[0]
    if (pathname !== '/api/plugins' && !pathname?.startsWith('/api/plugins/')) return false
    const json = (status: number, value: unknown) => { if (!response.destroyed) response.writeHead(status, { 'Content-Type': 'application/json' }).end(JSON.stringify(value)) }
    response.setHeader('Cache-Control', 'no-store'); response.setHeader('X-Content-Type-Options', 'nosniff'); response.setHeader('Referrer-Policy', 'no-referrer')
    if (!trustedRequest(request, port) || request.headers['sec-fetch-site'] === 'cross-site') { json(403, { error: 'Local requests only' }); return true }
    void (async () => {
      // Older Rune builds reject an inventory containing a second plugin.
      const v2 = request.headers['x-threaddeck-plugins'] === '2' || request.url === '/api/plugins?v=2'
      const inventory = (value: Awaited<ReturnType<PluginHost['list']>>) => json(200, v2 ? value : { plugins: value.plugins.filter(p => p.id === 'calendar') })
      if (pathname === '/api/plugins' && request.method === 'GET') return inventory(await host.list())
      if (request.method !== 'POST') return json(405, { error: 'Method not allowed' })
      if (request.headers['content-type']?.split(';')[0] !== 'application/json') return json(415, { error: 'JSON content type required' })
      const chunks: Buffer[] = []; let size = 0
      for await (const chunk of request.iterator({ destroyOnReturn: false })) {
        size += chunk.length
        if (size > 64 * 1024) { request.resume(); return json(413, { error: 'Plugin request is too large' }) }
        chunks.push(Buffer.from(chunk))
      }
      const input = JSON.parse(Buffer.concat(chunks).toString('utf8'))
      if (pathname === '/api/plugins') {
        const mutation = pluginMutationSchema.parse(input)
        return inventory(await host.setEnabled(mutation.id, mutation.enabled))
      }
      const match = /^\/api\/plugins\/([^/]+)\/([a-z-]+)$/.exec(pathname!)
      if (!match) return json(404, { error: 'Unknown plugin operation' })
      const id = pluginIdSchema.parse(match[1])
      json(200, await host.execute(id, match[2], id === 'voice' ? { origin: request.headers.origin } : input))
    })().catch(error => json(error instanceof PluginError ? error.status : error instanceof z.ZodError || error instanceof SyntaxError ? 400 : 503,
      { error: error instanceof PluginError ? error.message : error instanceof z.ZodError ? error.issues.map(issue => issue.message).join('; ') : error instanceof SyntaxError ? 'Invalid JSON' : 'Plugin operation unavailable. Check the backend logs and try again.' }))
    return true
  }
}
