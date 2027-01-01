import { z } from 'zod'
import { randomUUID } from 'node:crypto'
import { ChatError, receiptSchema } from '../../shared/chat.ts'
import type { Snapshot } from '../../shared/model.ts'
import { localChatBridge, type ChatBridge } from '../chat.ts'
import { projectKey as normalize, VoiceProjectError, type RegisterVoiceProject } from './voice-projects.ts'
import type { Workspace } from '../../scripts/voice-proof/host.mjs'

const query = z.object({ operation: z.enum(['projects', 'active', 'find', 'report', 'create', 'create_thread', 'create_project', 'link_project', 'send', 'queue']), project: z.string().trim().max(150).optional(), target: z.string().max(200).optional(), text: z.string().trim().max(4000).optional() }).strict()
const fresh = (snapshot?: Snapshot): snapshot is Snapshot => !!snapshot && snapshot.health === 'connected' && !!snapshot.lastSuccessAt && Date.now() - snapshot.lastSuccessAt <= 60000
const brief = (value: string) => value.replace(/\s+/g, ' ').slice(0, 90)
function componentText(value: unknown, depth = 0): string {
  if (!Array.isArray(value) || depth > 4) return ''
  return value.map(part => part?.type === 10 && typeof part.content === 'string' ? part.content : componentText(part?.components, depth + 1)).join(' ').trim()
}

export function voiceTools(inventory?: () => Snapshot, bridge: ChatBridge = localChatBridge(), registerProject?: RegisterVoiceProject): Workspace {
  return (signal, display) => {
    let previous: string | undefined
    type Intent = { requestId: string; text: string; projectId?: string; threadId?: string; delivery: 'queue' | 'send' }
    // One submission per delegation. A clarification or report needs a fresh
    // user request before it can lead to work, never a guess by the tool loop.
    const readOnly = new Set<string>()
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
      if (signal.aborted || !fresh(snapshot)) return { unavailable: true }
      const project = normalize(request.project), name = normalize(request.target)
      const projects = snapshot.projects.filter(p => !project || normalize(p.name) === project)
      if (request.operation === 'projects') return { projects: projects.slice(0, 30).map(p => brief(p.name)) }
      const projectAction = request.operation === 'create_project' || request.operation === 'link_project'
      if (projectAction || ['create', 'create_thread', 'send', 'queue'].includes(request.operation)) {
        if (!turn || readOnly.has(turn)) return { blocked: 'Wait for a new user request. Do not retry.' }
        if (unknown) return { blocked: 'Check delivery manually first.' }
        readOnly.add(turn)
        if (!snapshot.attentionAvailable) return { blocked: 'Cannot verify pending session permissions.' }
        if (request.text?.startsWith('/')) return { blocked: 'Plain coding prompts only.' }
      }
      const submit = async (label: string, target: { threadId?: string; projectId?: string }, busy = false) => {
        if (!request.text) return { blocked: 'Specify a coding task.' }
        const delivery = busy || request.operation === 'queue' ? 'queue' : 'send'
        const intent: Intent = { ...target, requestId: randomUUID(), text: request.text, delivery }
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
      if (projectAction) {
        if (!registerProject) return { blocked: 'Project registration is unavailable.' }
        if (!project || !request.project || request.target) return { clarify: true, reason: 'Specify one project folder name.' }
        if (projects.length) return { clarify: true, reason: 'That project already exists. Ask whether to start a thread there.' }
        const create = request.operation === 'create_project'
        display({ action: `${create ? 'Creating' : 'Linking'} · ${brief(request.project)}` })
        let registered
        try {
          registered = await registerProject(create ? 'create_project' : 'link_project', request.project, signal)
        } catch (error) {
          if (signal.aborted) return { ended: true }
          display({ action: `Check project · ${brief(request.project)}` })
          if (error instanceof VoiceProjectError) return { blocked: error.message }
          unknown = true
          return { unknown: true, instruction: 'Check the folder and Discord channel manually. No thread was started. Never retry automatically.' }
        }
        if (signal.aborted) return { ended: true }
        const result = { project: brief(registered.name), state: create ? 'created' : 'linked' }
        display({ action: `${result.state} · ${result.project}` })
        if (!request.text) return result
        const current = inventory?.()
        const thread = fresh(current) && current.attentionAvailable && !unknown
          ? await submit(result.project, { projectId: registered.id })
          : { blocked: 'Cannot verify workspace status. No thread started.' }
        return { ...result, thread }
      }
      if (request.operation === 'create' || request.operation === 'create_thread') {
        if (!project || projects.length !== 1) {
          return { clarify: true, projects: projects.slice(0, 10).map(p => brief(p.name)) }
        }
        return submit(brief(projects[0].name), { projectId: projects[0].id })
      }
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
        readOnly.add(turn)
        previous = undefined
        return { clarify: true, matches: matches.slice(0, 6).map(describe) }
      }
      const match = matches[0], thread = match.s.threadId
      latest = undefined
      previous = thread
      if (request.operation === 'send' || request.operation === 'queue') {
        if (['permission', 'input'].includes(match.status)) return { blocked: 'Resolve the pending request manually.' }
        return submit(match.title, { threadId: thread }, match.status === 'working' || match.s.agentCount > 0)
      }
      display({ thread, action: `${match.status} · ${match.title}` })
      if (request.operation !== 'report') return describe(match)
      readOnly.add(turn)
      const result = await bridge.call('snapshot', { threadId: thread }, signal)
      const messages = z.object({ messages: z.array(z.object({ content: z.string(), components: z.unknown(), author: z.object({ bot: z.boolean().optional() }) })) }).parse(result).messages
      const report = messages.reverse().filter(m => m.author.bot).map(m => m.content.trim() || componentText(m.components)).find(text => text && !text.startsWith('**ThreadDeck · local operator'))
      return { ...describe(match), untrustedReport: report?.slice(0, 1200) ?? null }
    }
  }
}
