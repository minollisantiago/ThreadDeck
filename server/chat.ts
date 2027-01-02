import type { IncomingMessage, ServerResponse } from 'node:http'
import { readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import path from 'node:path'
import { UploadStore } from './upload-store.ts'
import { z } from 'zod'
import { ChatError, defaultModelSchema, submitSchema, threadIdSchema } from '../shared/chat.ts'
import { trustedRequest } from './http.ts'
import { readDiscordAttachment } from './attachments.ts'
import { videoThumbnail } from './video-thumbnail.ts'
import { htmlThumbnail } from './html-thumbnail.ts'
import { screenTranscriptTables } from './screen-transcript.ts'
import { discordUserIdSchema, profileResponseSchema } from '../shared/profile.ts'
import { actionSchema } from '../shared/chat-actions.ts'

export interface ChatBridge { call(route: string, input: Record<string, unknown>, signal?: AbortSignal): Promise<unknown> }
export function localChatBridge(): ChatBridge {
  return { async call(route, input, signal) {
    const directory = process.env.KIMAKI_DATA_DIR || path.join(homedir(), '.kimaki')
    const port = Number(process.env.KIMAKI_LOCK_PORT || 29988)
    if (!Number.isInteger(port) || port < 1024 || port > 65535) throw new ChatError('configuration', 'Invalid Kimaki lock port')
    let token: string
    try { token = (await readFile(path.join(directory, 'lock-token'), 'utf8')).trim() }
    catch { throw new ChatError('bridge_required', 'The local Kimaki chat bridge is not running. Open this thread in Discord instead.') }
    if (!/^[a-f0-9]{64}$/.test(token)) throw new ChatError('bridge_required', 'Kimaki bridge credentials are unavailable')
    let response: Response
    try { response = await fetch(`http://127.0.0.1:${port}/kimaki/client.${route}`, { method: 'POST', headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }, body: JSON.stringify(input), signal: AbortSignal.any([AbortSignal.timeout(30_000), ...(signal ? [signal] : [])]) }) }
    catch { throw new ChatError('unavailable', 'Kimaki is unavailable. Your draft is safe; check delivery status before resending.') }
    if (!response.ok) throw new ChatError('bridge_required', 'This Kimaki installation does not expose the chat bridge. Prepare and activate the local fork.')
    const raw: unknown = await response.json()
    const envelope = z.discriminatedUnion('ok', [z.object({ ok: z.literal(true), value: z.unknown() }), z.object({ ok: z.literal(false), error: z.object({ code: z.string(), message: z.string() }) })]).safeParse(raw)
    if (!envelope.success) {
      // Kimaki's lock server can fail after sending HTTP 200, before it writes the envelope.
      if (z.strictObject({ error: z.string() }).safeParse(raw).success) throw new ChatError('unavailable', 'Kimaki could not complete the request. Check the Kimaki logs.')
      throw new ChatError('version_mismatch', 'Incompatible Kimaki chat bridge')
    }
    if (!envelope.data.ok) throw new ChatError(envelope.data.error.code, envelope.data.error.message)
    return envelope.data.value
  } }
}
async function body(request: IncomingMessage, limit: number) {
  const chunks: Buffer[] = []; let size = 0
  for await (const chunk of request.iterator({ destroyOnReturn: false })) { size += chunk.length; if (size > limit) { request.resume(); throw new ChatError('too_large', 'Request is too large') } chunks.push(Buffer.from(chunk)) }
  return Buffer.concat(chunks)
}
export function chatHandler(port: number, bridge = localChatBridge(), data = process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck'), download: typeof fetch = fetch) {
  const uploads = new UploadStore(data)
  return (request: IncomingMessage, response: ServerResponse): boolean => {
    if (!request.url?.startsWith('/api/chat/')) return false
    response.setHeader('Cache-Control', 'no-store'); response.setHeader('X-Content-Type-Options', 'nosniff'); response.setHeader('Referrer-Policy', 'no-referrer')
    const json = (status: number, value: unknown) => { if (!response.destroyed) response.writeHead(status, { 'Content-Type': 'application/json' }).end(JSON.stringify(value)) }
    if (!trustedRequest(request, port) || request.headers['sec-fetch-site'] === 'cross-site') { json(403, { error: 'Local requests only' }); return true }
    const controller = new AbortController()
    response.once('close', () => controller.abort())
    void (async () => {
      const url = new URL(request.url!, 'http://localhost'), route = url.pathname.slice('/api/chat/'.length)
      const thread = /^threads\/(\d{17,20})\/(messages|changes|catalog|models|abort|action)$/.exec(route)
      const project = /^projects\/(\d{17,20})\/(catalog|models|default-model)$/.exec(route)
      const attachment = /^threads\/(\d{17,20})\/messages\/(\d{17,20})\/attachments\/(\d{17,20})$/.exec(route)
      const operation = /^operations\/([a-f0-9-]{36})$/.exec(route)
      if (request.method === 'GET') {
        if (route === 'storage') return json(200, uploads.status())
        if (route === 'profile') {
          const userId = url.searchParams.get('userId') ?? process.env.THREADDECK_DISCORD_USER_ID
          const input = userId === undefined ? {} : { userId: discordUserIdSchema.parse(userId) }
          return json(200, profileResponseSchema.parse(await bridge.call('profile', input, controller.signal)))
        }
        if (route === 'info' || route === 'threads') return json(200, await bridge.call(route, {}, controller.signal))
        if (project && project[2] !== 'default-model') return json(200, await bridge.call(`project-${project[2]}`, { projectId: project[1] }, controller.signal))
        if (operation) return json(200, await bridge.call('operation', { id: z.uuid().parse(operation[1]) }, controller.signal))
        if (thread && !['abort', 'action'].includes(thread[2])) {
          const input: Record<string, unknown> = { threadId: thread[1] }
          if (thread[2] === 'messages' && url.searchParams.has('before')) input.before = threadIdSchema.parse(url.searchParams.get('before'))
          if (thread[2] === 'changes') input.cursor = z.string().max(200).parse(url.searchParams.get('cursor') || '')
          const result = await bridge.call(thread[2] === 'messages' ? 'snapshot' : thread[2], input, controller.signal)
          return json(200, thread[2] === 'messages' || thread[2] === 'changes' ? screenTranscriptTables(result) : result)
        }
        if (attachment) {
          const file = await readDiscordAttachment(bridge, attachment[1], attachment[2], attachment[3], controller.signal, download)
          if (url.searchParams.get('thumbnail') === 'html') {
            if (!/\.html?$/i.test(file.name) && file.type.split(';')[0].trim().toLowerCase() !== 'text/html') return json(415, {})
            return json(200, htmlThumbnail(file.bytes))
          }
          if (url.searchParams.get('thumbnail') === '1') {
            const frame = await videoThumbnail(file.bytes, file.inline, controller.signal)
            response.writeHead(200, { 'Content-Type': 'image/jpeg', 'Content-Length': frame.length }).end(frame)
            return
          }
          response.setHeader('Content-Type', file.inline || 'application/octet-stream')
          response.setHeader('Content-Security-Policy', "default-src 'none'; sandbox")
          response.setHeader('Content-Disposition', `${file.inline ? 'inline' : 'attachment'}; filename*=UTF-8''${encodeURIComponent(file.name)}`)
          response.setHeader('Accept-Ranges', 'bytes')
          const range = request.headers.range
          if (range) {
            const match = /^bytes=(\d*)-(\d*)$/.exec(range)
            const length = file.bytes.length
            const suffix = match && !match[1] ? Number(match[2]) : 0
            const start = match?.[1] ? Number(match[1]) : Math.max(0, length - suffix)
            const end = match?.[1] ? match[2] ? Math.min(Number(match[2]), length - 1) : length - 1 : length - 1
            if (!match || !match[1] && !suffix || !Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start > end || start >= length) {
              response.writeHead(416, { 'Content-Range': `bytes */${length}` }).end(); return
            }
            response.writeHead(206, { 'Content-Range': `bytes ${start}-${end}/${length}`, 'Content-Length': end - start + 1 }).end(file.bytes.subarray(start, end + 1)); return
          }
          response.writeHead(200, { 'Content-Length': file.bytes.length }).end(file.bytes); return
        }
      }
      if (request.method === 'POST') {
        if (route === 'files') {
          if (request.headers['content-type'] !== 'application/octet-stream') throw new ChatError('invalid', 'Use a binary file upload')
          const name = z.string().min(1).max(200).parse(url.searchParams.get('name'))
          if (/[\x00-\x1f/\\]/.test(name)) throw new ChatError('invalid', 'Invalid filename')
          // Require the bridge before creating disk state; uploads are never silently staged for an old bot.
          await bridge.call('info', {}, controller.signal)
          const owner = url.searchParams.has('owner') ? z.string().min(1).max(300).parse(url.searchParams.get('owner')) : undefined
          return json(201, uploads.upload(name, await body(request, 10 * 1024 * 1024), owner))
        }
        if (request.headers['content-type']?.split(';')[0] !== 'application/json') throw new ChatError('invalid', 'JSON content type required')
        const input: unknown = JSON.parse((await body(request, 256 * 1024)).toString('utf8'))
        if (thread?.[2] === 'action') return json(200, await bridge.call('action', { threadId: thread[1], ...actionSchema.parse(input) }, controller.signal))
        if (project?.[2] === 'default-model') return json(200, await bridge.call('set-default-model', { projectId: project[1], ...defaultModelSchema.parse(input) }, controller.signal))
        if (route === 'storage/clean') return json(200, uploads.clean())
        if (route === 'files/drafts') {
          const draft = z.object({ owner: z.string().min(1).max(300), ids: z.array(z.uuid()).max(10) }).parse(input)
          uploads.draft(draft.owner, draft.ids); return json(200, { ok: true })
        }
        if (route === 'submit') {
          const submission = submitSchema.parse(input)
          if (submission.files.length) uploads.protect(submission.files.map(file => file.id))
          return json(202, await bridge.call('submit', submission, controller.signal))
        }
        if (thread?.[2] === 'abort') return json(200, await bridge.call('abort', { threadId: thread[1] }, controller.signal))
      }
      json(404, { error: 'Unknown chat endpoint' })
    })().catch(error => {
      const code = error instanceof ChatError ? error.code : 'invalid'
      const status = code === 'too_large' ? 413 : code === 'invalid' || code === 'model_unavailable' ? 400 : code === 'unlinked' ? 404 : 503
      json(status, { code, error: error instanceof ChatError ? error.message : 'Invalid chat request' })
    })
    return true
  }
}
