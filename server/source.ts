import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { isSessionNotFoundError, OpenCode, type SessionTransferData } from '@opencode/client'
import { Service } from '@opencode/client/service'
import { z } from 'zod'
import { sessionModelSchema } from '../shared/model.ts'
import { localChatBridge } from './chat.ts'

const exec = promisify(execFile)
export const registrationSchema = z.object({
  directory: z.string(), channelId: z.string(), guildId: z.string().nullable(),
})
export type Registration = z.infer<typeof registrationSchema>
export const rawSessionSchema = z.object({
  id: z.string(), parentID: z.string().optional(), title: z.string().optional(),
  model: sessionModelSchema.optional(),
  location: z.object({ directory: z.string() }),
  time: z.object({ updated: z.number(), idle: z.number().optional(), archived: z.number().optional() }),
  outcome: z.enum(['succeeded', 'failed', 'interrupted']).optional(),
  metadata: z.object({ kimaki: z.object({
    threadId: z.string().optional(), channelId: z.string().optional(),
  }).passthrough().optional() }).passthrough().optional(),
})
export type RawSession = z.infer<typeof rawSessionSchema>

export type SourceEvent = { type: string; data?: { sessionID?: string; [key: string]: unknown } }

const responseSchema = z.object({
  type: z.literal('assistant'), time: z.object({ completed: z.number() }),
  finish: z.enum(['stop', 'length']), error: z.unknown().optional(),
  content: z.array(z.object({ type: z.string(), text: z.string().optional() })),
})
export function completedResponseAt(message: unknown) {
  const result = responseSchema.safeParse(message)
  if (!result.success || result.data.error
    || !result.data.content.some(part => part.type === 'text' && part.text?.trim())) return null
  return result.data.time.completed
}

export interface Source {
  events(signal: AbortSignal): AsyncIterable<SourceEvent>
  projects(signal?: AbortSignal): Promise<Registration[]>
  connect(): Promise<Connection>
  guild(sessionId: string, signal?: AbortSignal): Promise<string | null>
  threads?(): Promise<{ threadId: string; sessionId: string }[]>
  pendingThreads?(): Promise<string[]>
}
export interface Connection {
  recent(): Promise<{ sessions: RawSession[]; limited: boolean }>
  active(): Promise<string[]>
  get(id: string): Promise<RawSession | null>
  attention(directory: string): Promise<{ input: string[]; permission: string[] }>
  response(id: string): Promise<number | null>
  pending?(id: string): Promise<boolean>
  children?(id: string): Promise<RawSession[]>
  exportSession?(id: string): Promise<SessionTransferData>
  removeSession?(id: string): Promise<void>
  importSession?(data: SessionTransferData): Promise<string>
}

export const source: Source = {
  async pendingThreads() {
    const result = await localChatBridge().call('pending-work', {})
    return z.object({ threadIds: z.array(z.string()) }).parse(result).threadIds
  },
  async threads() {
    const result = await localChatBridge().call('threads', {})
    return z.object({ threads: z.array(z.object({ threadId: z.string().regex(/^\d{17,20}$/), sessionId: z.string() })) }).parse(result).threads
  },
  async *events(signal) {
    const endpoint = await Service.discover({ file: process.env.KIMAKI_OPENCODE_SERVICE_FILE })
    if (!endpoint) throw new Error('OpenCode is unavailable')
    const client = OpenCode.make({ baseUrl: endpoint.url, headers: Service.headers(endpoint) })
    const controller = new AbortController()
    let timer: ReturnType<typeof setTimeout> | undefined
    const activity = () => {
      clearTimeout(timer)
      timer = setTimeout(() => controller.abort(), 45_000)
    }
    activity()
    try {
      yield* client.event.subscribe({ signal: AbortSignal.any([signal, controller.signal]), onActivity: activity })
    } finally { clearTimeout(timer) }
  },
  async guild(sessionId, signal) {
    const { stdout } = await exec('kimaki', ['session', 'url', sessionId], {
      timeout: 8_000, maxBuffer: 4096, signal,
    })
    return stdout.trim().match(/^https:\/\/discord\.com\/channels\/(\d{17,20})\/\d{17,20}$/)?.[1] ?? null
  },
  async projects(signal) {
    const { stdout } = await exec('kimaki', ['project', 'list', '--json'], {
      timeout: 8_000, maxBuffer: 2 * 1024 * 1024, signal,
    })
    return z.array(registrationSchema).parse(JSON.parse(stdout))
  },
  async connect() {
    const endpoint = await Service.discover({ file: process.env.KIMAKI_OPENCODE_SERVICE_FILE })
    if (!endpoint) throw new Error('OpenCode is unavailable')
    const client = OpenCode.make({ baseUrl: endpoint.url, headers: Service.headers(endpoint) })
    const options = () => ({ signal: AbortSignal.timeout(8_000) })
    return {
      async recent() {
        // Session metadata is the canonical Discord linkage. Walk every page so
        // older linked threads do not disappear again when a resumed run settles.
        const sessions = new Map<string, RawSession>(), cursors = new Set<string>()
        let cursor: string | undefined
        do {
          // A continuation cursor already contains its ordering.
          const page = await client.session.list(cursor ? { limit: 300, cursor } : { limit: 300, order: 'desc' }, options())
          for (const session of z.array(rawSessionSchema).parse(page.data)) sessions.set(session.id, session)
          cursor = page.cursor.next ?? undefined
          if (cursor && cursors.has(cursor)) throw new Error('Repeated session inventory cursor')
          if (cursor) cursors.add(cursor)
        } while (cursor)
        return { sessions: [...sessions.values()], limited: false }
      },
      async active() { return Object.keys(await client.session.active(options())) },
      async children(id) {
        const rows: RawSession[] = [], seen = new Set<string>()
        let cursor: string | undefined
        do {
          const page = await client.session.list(cursor ? { limit: 100, cursor } : { limit: 100, parentID: id }, options())
          rows.push(...z.array(rawSessionSchema).parse(page.data))
          cursor = page.cursor.next ?? undefined
          if (cursor && seen.has(cursor)) throw new Error('Repeated children cursor')
          if (cursor) seen.add(cursor)
        } while (cursor)
        return rows
      },
      exportSession: id => client.session.export({ sessionID: id, sanitize: false }, { signal: AbortSignal.timeout(60_000) }),
      removeSession: id => client.session.remove({ sessionID: id }, { signal: AbortSignal.timeout(60_000) }),
      async importSession(data) {
        return (await client.session.import({ ...data, location: { directory: data.info.location.directory } }, { signal: AbortSignal.timeout(60_000) })).id
      },
      async pending(id) { return (await client.session.inbox.list({ sessionID: id }, options())).length > 0 },
      async get(id) {
        try { return rawSessionSchema.parse(await client.session.get({ sessionID: id }, options())) }
        catch (error) { if (isSessionNotFoundError(error)) return null; throw error }
      },
      async response(id) {
        const page = await client.message.list({ sessionID: id, type: 'assistant', order: 'desc', limit: 1 }, options())
        return completedResponseAt(page.data[0])
      },
      async attention(directory) {
        const location = { directory }
        const [forms, permissions] = await Promise.all([
          client.form.list({ location }, options()),
          client.permission.request.list({ location }, options()),
        ])
        return { input: forms.data.map(f => f.sessionID), permission: permissions.data.map(p => p.sessionID) }
      },
    }
  },
}
