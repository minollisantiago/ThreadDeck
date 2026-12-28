import { z } from 'zod'
import { randomUUID } from 'node:crypto'
import { ChatError, receiptSchema } from '../../shared/chat.ts'
import type { Snapshot } from '../../shared/model.ts'
import { localChatBridge, type ChatBridge } from '../chat.ts'
import type { Workspace } from '../../scripts/voice-proof/host.mjs'

const query = z.object({ operation: z.enum(['projects', 'active', 'find', 'report', 'create', 'send', 'queue', 'confirm', 'cancel']), project: z.string().max(150).optional(), target: z.string().max(200).optional(), text: z.string().trim().max(4000).optional() }).strict()
const normalize = (value = '') => value.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')
const brief = (value: string) => value.replace(/\s+/g, ' ').slice(0, 90)
function componentText(value: unknown, depth = 0): string {
  if (!Array.isArray(value) || depth > 4) return ''
  return value.map(part => part?.type === 10 && typeof part.content === 'string' ? part.content : componentText(part?.components, depth + 1)).join(' ').trim()
}

export function voiceTools(inventory?: () => Snapshot, bridge: ChatBridge = localChatBridge()): Workspace {
  return (signal, display) => {
    let previous: string | undefined
    type Intent = { requestId: string; text: string; projectId?: string; threadId?: string; delivery: 'queue' | 'send' }
    let pending: { intent: Intent; label: string; turn: string; expires: number } | undefined
    const submitted = new Set<string>()
    let unknown = false
    let latest: string | undefined
    function watch(intent: Intent, label: string) {
      const id = intent.requestId
      let last = '', thread = intent.threadId, timer: NodeJS.Timeout
      const cancel = () => clearTimeout(timer)
      signal.addEventListener('abort', cancel, { once: true })
      async function check() {
        if (signal.aborted) return
        try {
          const receipt = receiptSchema.parse(await bridge.call('operation', { id }, signal))
          if (signal.aborted || receipt.id !== id) return
          if (receipt.threadId) {
            thread = receipt.threadId
            if (latest === id) previous = thread
          }
          let state: string = receipt.state, summary = ''
          if (state === 'submitted') {
            const result = z.object({ state: z.enum(['submitted','running','completed','failed','unknown']), summary: z.string().max(320).optional() }).parse(await bridge.call('voice-result', { id }, signal))
            if (signal.aborted) return
            state = result.state
            summary = result.summary || ''
            if (state === 'submitted') state = intent.delivery === 'queue' ? 'queued' : 'accepted'
            const snapshot = inventory?.()
            const session = snapshot?.projects.flatMap(p => p.sessions).find(s => s.threadId === thread)
            if (state === 'running' && session && snapshot?.health === 'connected' && ['input', 'permission'].includes(session.status)) state = 'waiting'
          }
          const final = ['failed','completed','unknown'].includes(state)
          if (state === 'unknown') unknown = true
          const action = `${state} · ${label}`
          if (last !== action || final) display({ action, thread, ...(final && { announce: `${action}. ${state === 'unknown' ? 'Inspect delivery manually.' : summary}` }) })
          last = action
          if (final) { signal.removeEventListener('abort', cancel); return }
        } catch {
          if (!signal.aborted && last !== 'unavailable') display({ action: `Checking delivery · ${label}`, thread })
          last = 'unavailable'
        }
        if (!signal.aborted) timer = setTimeout(check, last === 'unavailable' ? 8000 : 2500)
      }
      timer = setTimeout(check, 500)
    }
    return async (input, selection, turn) => {
      const request = query.parse(input)
      const snapshot = inventory?.()
      if (signal.aborted || !snapshot || snapshot.health !== 'connected' || !snapshot.lastSuccessAt || Date.now() - snapshot.lastSuccessAt > 60000) return { unavailable: true }
      const project = normalize(request.project), name = normalize(request.target)
      const projects = snapshot.projects.filter(p => !project || normalize(p.name) === project)
      if (request.operation === 'projects') return { projects: projects.slice(0, 30).map(p => brief(p.name)) }
      const rows = projects.flatMap(p => p.sessions.map(s => ({ s, project: brief(p.name), title: brief(s.title), status: s.status })))
      if (request.operation === 'cancel') { pending = undefined; return { cancelled: true } }
      if (request.operation === 'confirm') {
        if (!pending || pending.turn === turn || submitted.has(turn) || pending.expires < Date.now()) return { blocked: 'No current proposal. Ask again.' }
        const { intent, label } = pending
        pending = undefined
        const target = snapshot.projects.flatMap(p => p.sessions).find(s => s.threadId === intent.threadId)
        if (!snapshot.attentionAvailable || (intent.threadId ? !target || ['input','permission'].includes(target.status) : !snapshot.projects.some(p => p.id === intent.projectId))) return { blocked: 'Target unavailable or needs manual input.' }
        if (target && (target.status === 'working' || target.agentCount)) intent.delivery = 'queue'
        submitted.add(turn)
        latest = intent.requestId
        try {
          const receipt = receiptSchema.parse(await bridge.call('voice-submit', intent, signal))
          if (receipt.id !== intent.requestId) throw new Error()
          if (signal.aborted) return { ended: true }
          previous = receipt.threadId
          display({ action: `${receipt.state} · ${label}`, thread: previous })
          watch(intent, label)
          return { state: receipt.state, label, delivery: intent.delivery }
        } catch (error) {
          if (error instanceof ChatError && ['unsupported', 'model_unavailable', 'invalid', 'unlinked'].includes(error.code)) return { blocked: 'Cannot verify a supported ChatGPT subscription route and linked target. Check the prepared fork and model in manual chat.' }
          unknown = true
          if (!signal.aborted) watch(intent, label)
          return { unknown: true, instruction: 'Inspect manual chat before resending. Never retry automatically.' }
        }
      }
      function propose(label: string, target: { threadId?: string; projectId?: string }, busy = false) {
        if (unknown || submitted.has(turn)) return { blocked: 'Check delivery manually first.' }
        if (!request.text || request.text.startsWith('/')) return { blocked: 'Plain coding prompts only.' }
        const delivery = busy || request.operation === 'queue' ? 'queue' : 'send'
        pending = { label, turn, expires: Date.now() + 60000, intent: { ...target, requestId: randomUUID(), text: request.text, delivery } }
        display({ action: `Confirm · ${label}`, thread: target.threadId })
        return { askForConfirmation: true, label, delivery, prompt: request.text }
      }
      if (request.operation === 'create') {
        pending = undefined
        if (!project || projects.length !== 1) return { clarify: true, projects: projects.slice(0, 10).map(p => brief(p.name)) }
        return propose(brief(projects[0].name), { projectId: projects[0].id })
      }
      const describe = ({ title, project, status }: typeof rows[number]) => ({ title, project, status })
      if (request.operation === 'active') {
        const active = rows.filter(({ s }) => s.status !== 'idle' || s.agentCount > 0)
        const first = active[0]
        if (first) display({ thread: first.s.threadId, action: `${first.status} · ${first.title}` })
        return { count: active.length, limited: snapshot.inventoryLimited, attentionAvailable: snapshot.attentionAvailable, sessions: active.slice(0, 10).map(describe) }
      }
      pending = undefined
      const matches = rows.filter(({ s }) => name === 'this' ? selection === s.threadId : name === 'that' ? previous === s.threadId : !!name && normalize(s.title).includes(name))
      if (matches.length !== 1) {
        previous = undefined
        return { clarify: true, matches: matches.slice(0, 6).map(describe) }
      }
      const match = matches[0], thread = match.s.threadId
      latest = undefined
      previous = thread
      if (request.operation === 'send' || request.operation === 'queue') {
        if (['permission', 'input'].includes(match.status)) return { blocked: 'Resolve the pending request manually.' }
        return propose(match.title, { threadId: thread }, match.status === 'working' || match.s.agentCount > 0)
      }
      display({ thread, action: `${match.status} · ${match.title}` })
      if (request.operation !== 'report') return describe(match)
      const result = await bridge.call('snapshot', { threadId: thread }, signal)
      const messages = z.object({ messages: z.array(z.object({ content: z.string(), components: z.unknown(), author: z.object({ bot: z.boolean().optional() }) })) }).parse(result).messages
      const report = messages.reverse().filter(m => m.author.bot).map(m => m.content.trim() || componentText(m.components)).find(text => text && !text.startsWith('**ThreadDeck · local operator'))
      return { ...describe(match), untrustedReport: report?.slice(0, 1200) ?? null }
    }
  }
}
