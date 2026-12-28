import { z } from 'zod'
import type { Snapshot } from '../../shared/model.ts'
import { localChatBridge, type ChatBridge } from '../chat.ts'
import type { Workspace } from '../../scripts/voice-proof/host.mjs'

const query = z.object({ operation: z.enum(['projects', 'active', 'find', 'report']), project: z.string().max(150).optional(), target: z.string().max(200).optional() }).strict()
const normalize = (value = '') => value.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')
const brief = (value: string) => value.replace(/\s+/g, ' ').slice(0, 90)

export function voiceTools(inventory?: () => Snapshot, bridge: ChatBridge = localChatBridge()): Workspace {
  return (signal, display) => {
    let previous: string | undefined
    return async (input, selection, turn) => {
      const request = query.parse(input)
      const snapshot = inventory?.()
      if (signal.aborted || !snapshot || snapshot.health !== 'connected' || !snapshot.lastSuccessAt || Date.now() - snapshot.lastSuccessAt > 60000) return { unavailable: true }
      const project = normalize(request.project), name = normalize(request.target)
      const projects = snapshot.projects.filter(p => !project || normalize(p.name) === project)
      if (request.operation === 'projects') return { projects: projects.slice(0, 30).map(p => brief(p.name)) }
      const rows = projects.flatMap(p => p.sessions.map(s => ({ s, project: brief(p.name), title: brief(s.title), status: s.status })))
      const describe = ({ title, project, status }: typeof rows[number]) => ({ title, project, status })
      if (request.operation === 'active') {
        const active = rows.filter(({ s }) => s.status !== 'idle' || s.agentCount > 0)
        const first = active[0]
        if (first) display({ thread: first.s.threadId, action: `${first.status} · ${first.title}` })
        return { count: active.length, limited: snapshot.inventoryLimited, attentionAvailable: snapshot.attentionAvailable, sessions: active.slice(0, 10).map(describe) }
      }
      const matches = rows.filter(({ s }) => name === 'this' ? selection === s.threadId : name === 'that' ? previous === s.threadId : !!name && normalize(s.title).includes(name))
      if (matches.length !== 1) {
        previous = undefined
        return { clarify: true, matches: matches.slice(0, 6).map(describe) }
      }
      const match = matches[0], thread = match.s.threadId
      previous = thread
      display({ thread, action: `${match.status} · ${match.title}` })
      if (request.operation !== 'report') return describe(match)
      const result = await bridge.call('snapshot', { threadId: thread }, signal)
      const messages = z.object({ messages: z.array(z.object({ content: z.string(), author: z.object({ bot: z.boolean().optional() }) })) }).parse(result).messages
      const report = messages.reverse().find(m => m.author.bot && m.content.trim() && !m.content.startsWith('**ThreadDeck · local operator'))
      return { ...describe(match), untrustedReport: report?.content.slice(0, 1200) ?? null }
    }
  }
}
