import { z } from 'zod'
import { randomUUID } from 'node:crypto'
import { ChatError, receiptSchema } from '../../shared/chat.ts'
import { publishedMarkdown } from '../../shared/published-markdown.ts'
import type { Snapshot } from '../../shared/model.ts'
import { localChatBridge, type ChatBridge } from '../chat.ts'
import { projectKey as normalize, VoiceProjectError, type RegisterVoiceProject } from './voice-projects.ts'
import type { Workspace } from '../../scripts/voice-proof/host.mjs'

const query = z.object({
  operation: z.enum(['projects', 'active', 'find', 'report', 'read_messages', 'continue_reading', 'create', 'create_thread', 'create_project', 'link_project', 'send', 'queue']),
  project: z.string().trim().max(150).optional(), target: z.string().max(200).optional(), text: z.string().trim().max(50_000).optional(),
  count: z.number().int().min(1).max(5).optional(), speaker: z.enum(['all', 'assistant', 'user']).optional(),
}).strict()
const fresh = (snapshot?: Snapshot): snapshot is Snapshot => !!snapshot && snapshot.health === 'connected' && !!snapshot.lastSuccessAt && Date.now() - snapshot.lastSuccessAt <= 60000
const brief = (value: string) => value.replace(/\s+/g, ' ').slice(0, 90)
const history = z.object({ stale: z.boolean().optional(), messages: z.array(z.object({
  content: z.string(), components: z.array(z.unknown()).default([]), embeds: z.array(z.unknown()).default([]),
  author: z.object({ bot: z.boolean().optional() }),
})) })
function readableMessages(messages: z.infer<typeof history>['messages']) {
  return messages.flatMap(message => {
    const raw = publishedMarkdown([message]).trim()
    // Kimaki sends model and timing footers as separate Discord messages.
    if (message.author.bot && /^-# \*[^\n]*⋅[^\n]*\*$/.test(raw)) return []
    const operator = message.author.bot && /^\*\*ThreadDeck · local operator(?: · queued)?\*\*(?:\r?\n|$)/.exec(raw)
    const text = operator ? raw.slice(operator[0].length).trim() : raw
    const speaker = message.author.bot && !operator ? 'assistant' : 'user'
    return text && text !== '---' ? [{ speaker, text }] : []
  })
}

export function voiceTools(inventory?: () => Snapshot, bridge: ChatBridge = localChatBridge(), registerProject?: RegisterVoiceProject): Workspace {
  return (signal, display) => {
    let previous: string | undefined
    let reading: { thread: string; text: string } | undefined
    function nextPassage() {
      if (!reading) return { blocked: 'There is no more text to read.' }
      const { text } = reading
      let end = Math.min(text.length, 1200)
      if (text.length > end) {
        const boundary = Math.max(text.lastIndexOf(' ', end), text.lastIndexOf('\n', end))
        if (boundary > 600) end = boundary
        if (/[\uD800-\uDBFF]/.test(text[end - 1])) end--
      }
      const passage = text.slice(0, end)
      reading.text = text.slice(end).trimStart()
      if (!reading.text) reading = undefined
      return { readAloud: passage, more: Boolean(reading) }
    }
    type Intent = { requestId: string; text: string; projectId?: string; threadId?: string; delivery: 'queue' | 'send' }
    // One prompt per delegation. Registration can precede that prompt, but
    // only in the confirmed channel. Reports and clarifications end the turn.
    const readOnly = new Set<string>()
    let firstTask: { turn: string; id: string; name: string } | undefined
    const uncertain = new Map<string, string>()
    const uncertainRegistrations = new Set<string>()
    let latest: string | undefined
    function watch(intent: Intent, label: string) {
      const id = intent.requestId
      const destination = intent.threadId ?? intent.projectId!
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
          // A later prompt can make the reply ambiguous even though Kimaki
          // confirmed delivery. Only the receipt can lock out further sends.
          if (receipt.state === 'unknown') uncertain.set(destination, id)
          else if ((receipt.state === 'submitted' || receipt.state === 'failed') && uncertain.get(destination) === id) uncertain.delete(destination)
          if (state === 'submitted') {
            const result = z.object({ state: z.enum(['submitted','running','completed','failed','unknown']), summary: z.string().max(320).optional() }).parse(await bridge.call('voice-result', { id }, signal))
            if (signal.aborted) return
            state = result.state === 'unknown' ? 'reply unmatched' : result.state
            summary = result.summary || ''
            if (state === 'submitted') state = intent.delivery === 'queue' ? 'queued' : 'accepted'
            const snapshot = inventory?.()
            const session = snapshot?.projects.flatMap(p => p.sessions).find(s => s.threadId === thread)
            if (state === 'running' && session && snapshot?.health === 'connected' && ['input', 'permission'].includes(session.status)) state = 'waiting'
          }
          const final = ['failed','completed','unknown','reply unmatched'].includes(state)
          const action = `${state} · ${label}`
          if (last !== action || final) display({ action, thread, ...(final && state !== 'reply unmatched' && { announce: `${action}. ${state === 'unknown' ? 'Inspect delivery manually.' : summary}` }) })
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
      const parsed = query.safeParse(input)
      if (!parsed.success) return { blocked: parsed.error.issues.some(i => i.path[0] === 'text' && i.code === 'too_big')
        ? 'The prompt exceeds 50,000 characters. Ask how to shorten it. Nothing was sent.'
        : 'Invalid workspace arguments. Use a project name, thread target and plain text as appropriate.' }
      const request = parsed.data
      const snapshot = inventory?.()
      if (signal.aborted || !fresh(snapshot)) return { unavailable: true }
      if (request.operation === 'continue_reading') {
        readOnly.add(turn)
        if (reading && !snapshot.projects.some(p => p.sessions.some(s => s.threadId === reading?.thread))) reading = undefined
        return nextPassage()
      }
      const read = request.operation === 'read_messages'
      if (read) { readOnly.add(turn); reading = undefined }
      const project = normalize(request.project), name = normalize(request.target || (read ? 'this' : ''))
      const projects = snapshot.projects.filter(p => !project || normalize(p.name) === project)
      if (request.operation === 'projects') return { projects: projects.slice(0, 30).map(p => brief(p.name)) }
      const projectAction = request.operation === 'create_project' || request.operation === 'link_project'
      const start = request.operation === 'create' || request.operation === 'create_thread'
      const registeredHere = firstTask?.turn === turn ? firstTask : undefined
      if (projectAction || start || request.operation === 'send' || request.operation === 'queue') {
        if (!turn || readOnly.has(turn) || (registeredHere && !(start && normalize(registeredHere.name) === project))) return { blocked: 'Wait for a new user request. Do not retry.' }
        readOnly.add(turn)
        if (request.text?.startsWith('/')) return { blocked: 'Plain coding prompts only.' }
      }
      const submit = async (label: string, target: { threadId?: string; projectId?: string }) => {
        if (!request.text) return { blocked: 'Specify a coding task.' }
        const destination = target.threadId ?? target.projectId!
        if (uncertain.has(destination)) return { blocked: 'Check the previous delivery to this destination before resending. Other destinations are available.' }
        const delivery = request.operation === 'queue' ? 'queue' : 'send'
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
          if (error instanceof ChatError && ['unsupported', 'model_unavailable', 'invalid', 'unlinked', 'bridge_required', 'busy', 'configuration'].includes(error.code)) {
            display({ action: `Blocked · ${error.code}` })
            return { blocked: error.message, code: error.code }
          }
          uncertain.set(destination, intent.requestId)
          if (!signal.aborted) watch(intent, label)
          return { unknown: true, instruction: 'Inspect this destination before resending. Do not retry automatically. Other threads are still available.' }
        }
      }
      if (projectAction) {
        if (!registerProject) return { blocked: 'Project registration is unavailable.' }
        if (!project || !request.project || request.target) return { clarify: true, reason: 'Specify one project folder name.' }
        if (uncertainRegistrations.has(project)) return { blocked: 'Check the previous registration of this project in Discord.' }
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
          uncertainRegistrations.add(project)
          return { unknown: true, instruction: 'Check the folder and Discord channel manually. No thread was started. Never retry automatically.' }
        }
        if (signal.aborted) return { ended: true }
        const result = { project: brief(registered.name), state: create ? 'created' : 'linked' }
        display({ action: `${result.state} · ${result.project}` })
        if (!request.text) {
          firstTask = { turn, id: registered.id, name: registered.name }
          readOnly.delete(turn)
          return result
        }
        const current = inventory?.()
        const thread = fresh(current)
          ? await submit(result.project, { projectId: registered.id })
          : { blocked: 'Cannot verify workspace status. No thread started.' }
        return { ...result, thread }
      }
      if (start) {
        if (registeredHere) return submit(brief(registeredHere.name), { projectId: registeredHere.id })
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
      const exact = name && name !== 'this' && name !== 'that' ? rows.filter(({ s }) => normalize(s.title) === name) : []
      const matches = exact.length ? exact : rows.filter(({ s }) => name === 'this' ? selection === s.threadId : name === 'that' ? previous === s.threadId : !!name && normalize(s.title).includes(name))
      if (matches.length !== 1) {
        readOnly.add(turn)
        previous = undefined
        return { clarify: true, matches: matches.slice(0, 6).map(describe) }
      }
      const match = matches[0], thread = match.s.threadId
      latest = undefined
      previous = thread
      if (request.operation === 'send' || request.operation === 'queue') {
        if (!snapshot.attentionAvailable) return { blocked: 'Cannot verify pending session permissions.' }
        if (['permission', 'input'].includes(match.status)) return { blocked: 'Resolve the pending request manually.' }
        return submit(match.title, { threadId: thread })
      }
      display({ thread, action: `${read ? 'Reading' : match.status} · ${match.title}` })
      if (!read && request.operation !== 'report') return describe(match)
      readOnly.add(turn)
      const result = await bridge.call('snapshot', { threadId: thread }, signal)
      const page = history.safeParse(result)
      if (signal.aborted || !page.success || page.data.stale) return { unavailable: true }
      const messages = readableMessages(page.data.messages)
      if (!read) {
        const report = messages.reverse().find(m => m.speaker === 'assistant')
        return { ...describe(match), untrustedReport: report?.text.slice(0, 1200) ?? null }
      }
      const selected = messages.filter(m => !request.speaker || request.speaker === 'all' || m.speaker === request.speaker).slice(-(request.count ?? 1))
      if (!selected.length) return { blocked: 'No matching readable text in the latest 50 messages.' }
      const text = selected.map(m => selected.length === 1 ? m.text : `${m.speaker === 'assistant' ? 'Assistant' : 'User'}: ${m.text}`).join('\n\n')
      reading = { thread, text }
      return nextPassage()
    }
  }
}
