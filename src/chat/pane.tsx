import { useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { z } from 'zod'
import { ArrowDown } from 'lucide-react'
import { discordLinks, type Project, type Session } from '../../shared/model'
import { catalogSchema, chatFileSchema, chatInfoSchema, receiptSchema, modelCatalogSchema, modelChoiceSchema, type ChatCatalog, type ChatInfo, type OperationReceipt, type PublishedMessage } from '../../shared/chat'
import { modelControls, parseInvocation, withSessionControls } from '../../shared/slash'
import { ModelPicker } from './model-picker'
import { RenameSessionDialog } from '../components/rename-session-dialog'
import { ChatRequestError, chatRequest, jsonRequest } from './api'
import { draftFileSchema, useDraft } from './drafts'
import { PromptComposer } from './composer'
import { screenDraft, prepareScreen, clearScreen } from './screen-prompt'
import { PublishedMessages } from './messages'
import { HtmlPreview } from './html-preview'
import { useConversation } from './use-conversation'
import { ChatState } from './chat-state'
import { OutgoingMessage } from './outgoing-message'
import { ConversationSkeleton } from './conversation-skeleton'
import { ConversationEmpty } from './conversation-empty'
import { SidebarToggle } from './sidebar-toggle'
import { groupPublishedMessages, localOperatorPrompt } from './message-groups'
import { TooltipHint } from '../components/ui/tooltip'
import { isPublished, publicationNonce } from './publication'
import { SessionActions } from './session-actions'
import { SessionStatus } from '../components/session-status'
import { WorkspaceControls } from './navigation'

export type ChatTarget = { session: Session; project: Project } | { session?: undefined; project: Project }
const pendingSchema = z.object({ id: z.uuid(), nonce: z.string().optional(), text: z.string(), files: z.array(z.string()), attachments: z.array(draftFileSchema).optional(), optimistic: z.boolean().optional(), delivery: z.enum(['send', 'queue']).optional(), modelChange: z.boolean().optional(), initialModel: modelChoiceSchema.nullable().optional() })
type Pending = z.infer<typeof pendingSchema>
type Outgoing = Pending & { state: OperationReceipt['state']; messageIds: string[] }
type ScrollCheckpoint = { top: number; lastId?: string; replies: Map<string, string> }
const scrolls = new Map<string, ScrollCheckpoint>()
const replyContent = (message: PublishedMessage) => JSON.stringify([message.content, message.components, message.embeds, message.attachments])
function scrollCheckpoint(top: number, messages: PublishedMessage[]): ScrollCheckpoint {
  return { top, lastId: messages.at(-1)?.id, replies: new Map(messages.filter(message => message.author.bot && !localOperatorPrompt(message)).map(message => [message.id, replyContent(message)])) }
}
export function ConversationPane({ target, titleTabs, focusRequest, mobileSidebar, sidebarOpen, sidebar, created, unread, markRead, markUnread }: {
  titleTabs?: ReactNode
  target: ChatTarget; focusRequest: number; mobileSidebar: boolean; sidebarOpen: boolean; sidebar: () => void; created: (session: Session, project: Project) => void
  unread?: boolean; markRead: (session: Session) => void; markUnread?: (session: Session) => void
}) {
  const workspace = useContext(WorkspaceControls)
  const { session, project } = target, key = session?.id || `new:${project.id}`, pendingKey = `threaddeck:chat-operation:${key}`
  const [retry, setRetry] = useState(0)
  const draft = useDraft(key), conversation = useConversation(session?.threadId, retry)
  const [expanded, setExpanded] = useState(false), [info, setInfo] = useState<ChatInfo | null>(null), [bridgeError, setBridgeError] = useState('')
  const [catalog, setCatalog] = useState<ChatCatalog>({ entries: [] }), [preview, setPreview] = useState<{ name: string; url: string } | null>(null)
  const [catalogLoading, setCatalogLoading] = useState(true), [catalogError, setCatalogError] = useState(''), [catalogRetry, setCatalogRetry] = useState(0)
  const [modelPicker, setModelPicker] = useState<{ name: string; arguments: string; draft?: string } | null>(null)
  const [renamePicker, setRenamePicker] = useState<{ title: string; draft?: string } | null>(null)
  const [selectedModel, setSelectedModel] = useState<Session['model']>()
  const startingModels = !session && info?.capabilities.includes('initial-model')
  const initialModel = draft.draft.initialModel === undefined ? info?.defaultModel ?? null : draft.draft.initialModel
  useEffect(() => { setSelectedModel(undefined) }, [session?.model?.providerID, session?.model?.id, session?.model?.variant])
  const [pending, setPending] = useState<Pending | null>(() => { try { const saved = pendingSchema.parse(JSON.parse(localStorage.getItem(pendingKey) || 'null')); return { ...saved, attachments: saved.attachments?.map(file => ({ ...file, available: false })) } } catch { return null } })
  const [outgoing, setOutgoing] = useState<Outgoing[]>(() => pending?.optimistic ? [{ ...pending, state: 'accepted', messageIds: [] }] : [])
  const submissionLock = useRef(Boolean(pending))
  useEffect(() => {
    if (!pending || pending.nonce) return
    let cancelled = false
    void publicationNonce(pending.id).then(nonce => {
      if (!cancelled) setOutgoing(previous => previous.map(item => item.id === pending.id ? { ...item, nonce } : item))
    }).catch(() => {}) // Older/unsupported clients can still reconcile by receipt IDs.
    return () => { cancelled = true }
  }, [pending?.id])
  const inputBusy = useRef(false)
  const [forwarding, setForwarding] = useState(false)
  const [receipt, setReceipt] = useState<OperationReceipt | null>(null), [operationError, setOperationError] = useState('')
  const [aboveLatest, setAboveLatest] = useState(false)
  const transcript = useRef<HTMLDivElement>(null), following = useRef(true), initialized = useRef(false), savingPage = useRef(false)
  const jumpOnSubmit = useRef(false)
  // Fingerprint once per transcript update, not on every scroll event.
  const checkpoint = useMemo(() => scrollCheckpoint(0, conversation.messages), [conversation.messages])
  const visibleCheckpoint = useRef(checkpoint)
  useLayoutEffect(() => () => {
    // Capture before React removes the transcript, including programmatic scrolls
    // whose scroll event has not fired yet. Hidden previews retain their checkpoint.
    if (transcript.current && initialized.current) scrolls.set(key, { ...visibleCheckpoint.current, top: transcript.current.scrollTop })
  }, [key])
  const latest = useRef({ draft, pending, created, target }); latest.current = { draft, pending, created, target }
  const links = session ? discordLinks(session) : null
  const busy = session?.status === 'working' || Boolean(session?.agentCount)
  const publishedReply = conversation.messages.some(message => message.author.bot && !localOperatorPrompt(message))
  const deferredRead = useRef<string | null>(null)
  useEffect(() => { deferredRead.current = null }, [session?.id, focusRequest])
  useEffect(() => {
    // Keep a deliberate unread marker even while this transcript stays visible.
    // Explicitly reopening the thread (focusRequest) resumes automatic reading.
    const defer = (event: Event) => { deferredRead.current = (event as CustomEvent<string>).detail }
    window.addEventListener('threaddeck:mark-unread', defer)
    return () => window.removeEventListener('threaddeck:mark-unread', defer)
  }, [])
  function markVisibleRead() {
    // Harness response timestamps and Discord publication timestamps are not a
    // shared clock. A loaded, visible transcript is the evidence of reading.
    if (!session || deferredRead.current === session.id || !publishedReply || !following.current) return
    if (!info || bridgeError || conversation.loading || conversation.error || conversation.stale) return
    if (preview || expanded || mobileSidebar && sidebarOpen || document.querySelector('dialog[open], .profile-popup:popover-open')) return
    if (document.visibilityState !== 'visible' || !document.hasFocus()) return
    markRead(session)
  }
  useEffect(() => {
    let frame = 0
    const inspect = () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(markVisibleRead) }
    window.addEventListener('focus', inspect); document.addEventListener('visibilitychange', inspect); document.addEventListener('focusin', inspect)
    inspect()
    return () => { cancelAnimationFrame(frame); window.removeEventListener('focus', inspect); document.removeEventListener('visibilitychange', inspect); document.removeEventListener('focusin', inspect) }
  }, [session, focusRequest, publishedReply, info, bridgeError, conversation.loading, conversation.error, conversation.stale, preview, expanded, mobileSidebar, sidebarOpen])
  useEffect(() => {
    const request = (event: Event) => {
      if (transcript.current && initialized.current) scrolls.set(key, { ...visibleCheckpoint.current, top: transcript.current.scrollTop })
      setPreview(null)
      if ((event as CustomEvent).detail === 'toggle') setExpanded(value => !value)
      requestAnimationFrame(() => window.dispatchEvent(new Event('threaddeck:composer-focus')))
    }
    window.addEventListener('threaddeck:composer-request', request)
    window.dispatchEvent(new Event('threaddeck:pane-ready'))
    return () => window.removeEventListener('threaddeck:composer-request', request)
  }, [])
  useEffect(() => {
    // Run after the finder/drawer has closed and its focus-restoration cleanup
    // has finished. A request counter also handles reselecting the same thread.
    const frame = requestAnimationFrame(() => {
      if (!document.querySelector('dialog[open], .profile-popup:popover-open')) window.dispatchEvent(new CustomEvent('threaddeck:composer-request', { detail: 'focus' }))
    })
    return () => cancelAnimationFrame(frame)
  }, [focusRequest])
  useEffect(() => {
    const abort = new AbortController()
    setBridgeError(''); setInfo(null)
    void chatRequest('info', chatInfoSchema, { signal: abort.signal }).then(value => { setInfo(value); setBridgeError('') }).catch(error => { if (!abort.signal.aborted) setBridgeError(error.message) })
    return () => abort.abort()
  }, [session?.threadId, retry])
  useEffect(() => {
    if (!startingModels || modelPicker || pending) return
    const abort = new AbortController()
    const refreshDefault = () => {
      void chatRequest('info', chatInfoSchema, { signal: abort.signal }).then(value => {
        if (!abort.signal.aborted) setInfo(value)
      }).catch(() => {}) // Keep the displayed selection if the bridge is temporarily offline.
    }
    window.addEventListener('focus', refreshDefault)
    return () => { abort.abort(); window.removeEventListener('focus', refreshDefault) }
  }, [startingModels, modelPicker, pending])
  useEffect(() => {
    const abort = new AbortController()
    setCatalog({ entries: [] }); setCatalogError(''); setCatalogLoading(true)
    if (!session && !info?.capabilities.includes('project-catalog')) { setCatalogLoading(false); return }
    let running = false
    const refresh = async () => {
      if (running) return
      running = true
      try {
        const result = await chatRequest(session ? `threads/${session.threadId}/catalog` : `projects/${project.id}/catalog`, catalogSchema, { signal: abort.signal })
        if (!abort.signal.aborted) { setCatalog(session ? withSessionControls(result) : startingModels ? { entries: [...modelControls, ...result.entries] } : result); setCatalogError('') }
      } catch (error) { if (!abort.signal.aborted) setCatalogError(error instanceof Error ? error.message : 'Command catalog unavailable') }
      finally { running = false; if (!abort.signal.aborted) setCatalogLoading(false) }
    }
    void refresh()
    const timer = setInterval(() => { if (document.visibilityState === 'visible') void refresh() }, 30_000)
    window.addEventListener('focus', refresh)
    return () => { abort.abort(); clearInterval(timer); window.removeEventListener('focus', refresh) }
  }, [session?.threadId, project.id, info?.capabilities.includes('project-catalog'), startingModels, catalogRetry, retry])
  useEffect(() => {
    if (!pending) return
    const abort = new AbortController(); let timer: ReturnType<typeof setTimeout>
    const inspect = async () => {
      try {
        const result = await chatRequest(`operations/${pending.id}`, receiptSchema, { signal: abort.signal })
        if (abort.signal.aborted) return
          setReceipt(result); setOperationError('')
          setOutgoing(previous => previous.map(item => item.id === result.id ? { ...item, state: result.state, messageIds: result.messageIds } : item))
        if (result.state === 'submitted') {
          if (pending.modelChange && session && info?.capabilities.includes('model-controls')) void chatRequest(`threads/${session.threadId}/models`, modelCatalogSchema).then(value => setSelectedModel(value.current || undefined)).catch(() => {})
          const current = latest.current.draft.current.current
          if (!pending.optimistic && current.text === pending.text && current.files.map(file => file.id).join() === pending.files.join()) latest.current.draft.save({ text: '', head: 0, anchor: 0, files: [] })
          localStorage.removeItem(pendingKey); setPending(null); submissionLock.current = false
          if (!session && result.threadId && result.sessionId) created({ id: result.sessionId, threadId: result.threadId, projectId: project.id, model: pending.initialModel ?? undefined, title: pending.text.replace(/\s+/g, ' ').slice(0, 80) || 'New conversation', guildId: project.sessions[0]?.guildId || null, status: 'working', updatedAt: Date.now(), agentCount: 1 }, project)
          return
        }
        if (result.state === 'unknown' || result.state === 'failed') return
      } catch (error) { if (!abort.signal.aborted) { setOperationError(error instanceof Error ? error.message : 'Cannot reconcile this submission'); setOutgoing(previous => previous.map(item => item.id === pending.id ? { ...item, state: 'unknown' } : item)) } }
      if (!abort.signal.aborted) timer = setTimeout(inspect, 2000)
    }
    timer = setTimeout(inspect, 1200)
    return () => { abort.abort(); clearTimeout(timer) }
  }, [pending?.id])
  async function submit(delivery: 'send' | 'queue', modelText?: string, modelDraft?: string) {
    const modelChange = modelText !== undefined
    if (modelPicker && !modelChange) return
    if (inputBusy.current || forwarding || !modelChange && draft.current.current.files.some(file => file.audioPrompt) && !info?.capabilities.includes('audio-prompt')) return
    if (!info || bridgeError || conversation.error || conversation.loading || submissionLock.current || pending || preview || draft.conflict || conversation.stale) return
    const screen = !modelChange && screenDraft(draft.owner)?.result
    if (!modelChange && (draft.current.current.files.some(file => file.available === false) || !screen && !draft.current.current.text.trim() && !draft.current.current.files.length)) return
    let current = draft.current.current
    if (screen) {
      submissionLock.current = true
      try {
        const patch = await prepareScreen(draft.owner, current)
        if (draft.current.current.revision !== current.revision) throw new Error('Draft changed. Review before sending.')
        current = { ...current, ...patch }
      } catch (error) { setOperationError(error instanceof Error ? error.message : 'Screen upload failed'); return }
      finally { submissionLock.current = false }
    }
    const files = modelChange ? [] : current.files
    const invocation = modelChange ? { kind: 'control' as const, name: 'models', arguments: modelText } : parseInvocation(current.text, catalog.entries)
    if (!modelChange && current.text.trimStart().startsWith('/') && (catalogLoading || catalogError)) { setOperationError(catalogError || 'Wait for the command catalog to load.'); return }
    if (invocation?.kind === 'skill' && delivery === 'queue') { setOperationError('Skills cannot be queued. Choose Send now.'); return }
    if (invocation?.kind === 'control') {
      if (invocation.name === 'rename') {
        if (!session || delivery === 'queue' || current.files.length) { setOperationError('Rename requires an existing conversation, Send now, and no attachments.'); return }
        setRenamePicker({ title: invocation.arguments.trim() || session.title, draft: current.text }); return
      }
      if (startingModels) { setModelPicker({ name: invocation.name, arguments: invocation.arguments, draft: current.text }); return }
      if (!session || !info.capabilities.includes('model-controls') || delivery === 'queue' || files.length) { setOperationError('Model controls require an existing conversation, Send now, and no attachments.'); return }
      if (!modelChange) { setModelPicker({ name: invocation.name, arguments: invocation.arguments, draft: current.text }); return }
    }
    if (!session && current.text.trimStart().startsWith('/') && !info.capabilities.includes('initial-invocation')) { setOperationError('Update the Kimaki bridge to start a conversation with a command or skill.'); return }
    const id = crypto.randomUUID(), operation: Pending = { id, text: modelChange ? `/models ${modelText}` : current.text, files: files.map(file => file.id), attachments: files, optimistic: true, delivery, ...(modelChange && { modelChange: true }), ...(startingModels && { initialModel }) }
    try { localStorage.setItem(pendingKey, JSON.stringify(operation)) } catch { setOperationError('Cannot durably record delivery status. Enable local storage before sending.'); return }
    if (screen) clearScreen(draft.owner)
    submissionLock.current = true; setPending(operation); setReceipt(null); setOperationError('')
    setOutgoing(previous => [...previous, { ...operation, state: 'accepted', messageIds: [] }])
    if (!modelChange) {
      jumpOnSubmit.current = true
      draft.save({ text: '', head: 0, anchor: 0, files: [], initialModel: undefined })
      setExpanded(false)
    }
    try {
      const nonce = await publicationNonce(id).catch(() => undefined)
      const correlated = { ...operation, nonce }
      localStorage.setItem(pendingKey, JSON.stringify(correlated))
      setPending(correlated)
      setOutgoing(previous => previous.map(item => item.id === id ? { ...item, nonce } : item))
      const response = await chatRequest('submit', receiptSchema, jsonRequest({ requestId: id, ...(session ? { threadId: session.threadId } : { projectId: project.id, initialModel: operation.initialModel }),
        ...(invocation ? { kind: invocation.kind, name: invocation.name, text: invocation.arguments } : { text: current.text }),
        files: files.map(({ id, name, audioPrompt }) => ({ id, name, ...(audioPrompt && { audioPrompt }) })), delivery }))
      // Consume only the slash invocation that opened the picker, never a composed prompt.
      if (modelChange && modelDraft !== undefined && latest.current.draft.current.current.text === modelDraft) latest.current.draft.save({ text: '', head: 0, anchor: 0 })
      setReceipt(previous => previous?.id === response.id && previous.state === 'submitted' ? previous : response)
      setOutgoing(previous => previous.map(item => item.id === response.id && item.state !== 'submitted' ? { ...item, state: response.state, messageIds: response.messageIds } : item))
    } catch (error) {
      if (error instanceof ChatRequestError && error.code === 'model_unavailable') {
        // Project validation failed before the bridge created an operation.
        localStorage.removeItem(pendingKey); setPending(null); submissionLock.current = false
        const latestDraft = latest.current.draft
        if (!latestDraft.current.current.text && !latestDraft.current.current.files.length) {
          latestDraft.save({ text: current.text, files, anchor: current.anchor, head: current.head, initialModel: current.initialModel })
          setOutgoing(previous => previous.filter(item => item.id !== id))
        } else setOutgoing(previous => previous.map(item => item.id === id ? { ...item, state: 'failed' } : item))
        setOperationError(error.message); return
      }
      const rejected = error instanceof ChatRequestError && ['invalid', 'unlinked', 'unsupported'].includes(error.code)
      setOutgoing(previous => previous.map(item => item.id === id ? { ...item, state: rejected ? 'failed' : 'unknown' } : item))
      setOperationError(`${error instanceof Error ? error.message : 'Submission interrupted'} ${rejected ? modelChange ? 'Your draft is unchanged. Resolve the delivery guard before trying again.' : 'Your prompt is saved below. Restore it before resolving the delivery guard.' : 'Reconcile this operation; do not automatically resend.'}`)
    }
  }
  useEffect(() => {
    const handler = (event: Event) => { void submit((event as CustomEvent<'send' | 'queue'>).detail) }
    window.addEventListener('threaddeck:composer-submit', handler)
    return () => window.removeEventListener('threaddeck:composer-submit', handler)
  }, [info, bridgeError, pending, draft.conflict, conversation.stale, conversation.error, conversation.loading, preview, catalog, catalogLoading, catalogError, forwarding, modelPicker, initialModel])
  useEffect(() => {
    setOutgoing(previous => {
      const next = previous.filter(item => !isPublished(item, conversation.messages))
      return next.length === previous.length ? previous : next
    })
  }, [conversation.messages, receipt])
  useLayoutEffect(() => {
    const node = transcript.current
    if (node && initialized.current && !expanded && !preview && scrolls.has(key)) { node.scrollTop = scrolls.get(key)!.top; following.current = node.scrollHeight - node.scrollTop - node.clientHeight < 80; setAboveLatest(!following.current) }
  }, [expanded, preview])
  useLayoutEffect(() => {
    const node = transcript.current
    if (!node || !info || bridgeError || conversation.loading || conversation.error) return
    // Wait for the outgoing row and any expanded-editor restoration. Only the
    // local submission should jump; later receipts must respect manual scrolling.
    if (jumpOnSubmit.current) {
      jumpOnSubmit.current = false
      following.current = true
      node.scrollTop = node.scrollHeight
    } else if (!initialized.current && conversation.messages.length) {
      const saved = scrolls.get(key)
      // Discord streams both by editing a message and by appending continuations.
      // Re-enter at the whole response's start, not its newest chunk or the bottom.
      const unread = saved && groupPublishedMessages(conversation.messages).find(group => group.role === 'assistant' && group.messages.some(message =>
        (saved.lastId && BigInt(message.id) > BigInt(saved.lastId)) || (saved.replies.has(message.id) && saved.replies.get(message.id) !== replyContent(message))))
      const anchor = unread && node.querySelector<HTMLElement>(`[data-message-group="${unread.id}"]`)
      node.scrollTop = anchor ? Math.max(0, node.scrollTop + anchor.getBoundingClientRect().top - node.getBoundingClientRect().top - 32) : saved?.top ?? node.scrollHeight
      following.current = node.scrollHeight - node.scrollTop - node.clientHeight < 80
      initialized.current = true
    }
    else if (!savingPage.current && following.current) node.scrollTop = node.scrollHeight
    visibleCheckpoint.current = checkpoint
    setAboveLatest(!following.current)
    markVisibleRead()
  }, [conversation.messages, outgoing, expanded, preview, session?.responseAt, info, bridgeError, conversation.loading, conversation.error])
  function remember() {
    const node = transcript.current
    if (!node) return
    if (initialized.current) scrolls.set(key, { ...visibleCheckpoint.current, top: node.scrollTop })
    following.current = node.scrollHeight - node.scrollTop - node.clientHeight < 80
    setAboveLatest(!following.current)
    markVisibleRead()
  }
  function forwardAudio(name: string, url: string) {
    if (inputBusy.current || pending || draft.current.current.files.some(file => file.audioPrompt) || draft.current.current.files.length >= 10) { setOperationError('Wait for uploads and remove the current audio prompt before forwarding audio.'); return }
    setForwarding(true)
    void (async () => {
      const response = await fetch(url)
      if (!response.ok) throw new Error('Could not read this audio attachment')
      const bytes = await response.blob()
      const file = await chatRequest(`files?name=${encodeURIComponent(name)}`, chatFileSchema, { method: 'POST', headers: { 'Content-Type': 'application/octet-stream' }, body: bytes })
      if (draft.current.current.files.some(file => file.audioPrompt) || draft.current.current.files.length >= 10) throw new Error('Your draft changed while forwarding. Remove an attachment before trying again.')
      draft.save({ files: [...draft.current.current.files, { ...file, audioPrompt: true, available: true }] })
    })().catch(error => setOperationError(error.message)).finally(() => setForwarding(false))
  }
  // Stable event handlers let the transcript skip draft/selection renders while
  // still consulting the current scroll, delivery guards and attachment state.
  const transcriptActions = useRef({ remember, forwardAudio })
  transcriptActions.current = { remember, forwardAudio }
  const previewAttachment = useCallback((name: string, url: string) => { transcriptActions.current.remember(); setPreview({ name, url }) }, [])
  const forwardAttachment = useCallback((name: string, url: string) => transcriptActions.current.forwardAudio(name, url), [])
  const block = bridgeError || conversation.error
  const loading = !block && (!info || conversation.loading)
  const empty = !session && !pending && !outgoing.length && !block && !loading
  const pickerProps = modelPicker && { command: modelPicker.name, arguments: modelPicker.arguments, close: () => setModelPicker(null) }
  const selectionMenu = pickerProps && modelPicker && (session
    ? <ModelPicker {...pickerProps} threadId={session.threadId} apply={text => { setModelPicker(null); void submit('send', text, modelPicker.draft) }} />
    : <ModelPicker {...pickerProps} initial={{ projectId: project.id, current: initialModel }} apply={(model, saveDefault) => {
      if (saveDefault) setInfo(previous => previous && { ...previous, defaultModel: model })
      draft.save({ initialModel: saveDefault ? undefined : model, ...(draft.current.current.text === modelPicker.draft && { text: '', head: 0, anchor: 0 }) })
      setOperationError(''); setModelPicker(null)
    }} />)
  return <main className="chat-pane" data-chat-ready>
    <header className="chat-pane-header">
      {mobileSidebar && !workspace?.railHost && <SidebarToggle open={sidebarOpen} toggle={sidebar} />}
      <div><TooltipHint label={`# ${project.name}`}><span className="chat-channel-name"><span className="channel-hash" aria-hidden="true">#</span> {project.name}</span></TooltipHint>{!titleTabs && <strong className="chat-thread-title">{session?.title || 'New conversation'}</strong>}</div>
      {session && <>
        {(!workspace?.sessionStatusVerified || session.status !== 'idle') && <SessionStatus session={session} verified={Boolean(workspace?.sessionStatusVerified)} className="chat-thread-status" />}
        <SessionActions session={session} unread={unread} markRead={markRead} markUnread={markUnread} rename={() => setRenamePicker({ title: session.title })} />
      </>}
      {titleTabs}
    </header>
    {renamePicker && session && <RenameSessionDialog session={session} initialTitle={renamePicker.title} close={() => {
      setRenamePicker(null)
      if (renamePicker.draft !== undefined) requestAnimationFrame(() => window.dispatchEvent(new Event('threaddeck:composer-focus')))
    }} saved={() => { if (draft.current.current.text === renamePicker.draft) draft.save({ text: '', head: 0, anchor: 0 }) }} />}
    {preview ? <HtmlPreview name={preview.name} url={preview.url} close={() => setPreview(null)} /> : <>
      {(!expanded || block || loading) && <div ref={transcript} className={`chat-transcript ${block || loading ? 'chat-transcript-state' : empty ? 'chat-transcript-empty' : ''}`} tabIndex={0} aria-label="Conversation messages" aria-busy={loading} onScroll={remember}>
        {block ? <ChatState title="Can’t connect to this conversation" detail={block}><button onClick={() => setRetry(value => value + 1)}>Reconnect</button>{links && <a href={links.browser} target="_blank" rel="noreferrer">Continue in Discord ↗</a>}</ChatState> : loading ? session ? <ConversationSkeleton /> : <ChatState loading title="Preparing your workspace" detail="Connecting to Kimaki before your next thread." /> : <>
        {conversation.before && <button className="chat-load-earlier" onClick={async () => { const el = transcript.current; if (!el) return; const height = el.scrollHeight; savingPage.current = true; try { await conversation.earlier(); requestAnimationFrame(() => { el.scrollTop += el.scrollHeight - height; savingPage.current = false }) } catch { savingPage.current = false; setOperationError('Could not load earlier messages') } }}>Load earlier messages</button>}
        {empty && <ConversationEmpty projectName={project.name} disabled={draft.conflict || forwarding} hasDraft={Boolean(draft.draft.text.length)} choose={text => {
          if (draft.conflict || pending || forwarding || draft.current.current.text.length) return
          draft.save({ text, anchor: text.length, head: text.length })
          requestAnimationFrame(() => window.dispatchEvent(new Event('threaddeck:composer-focus')))
        }} />}
        {session && <PublishedMessages messages={conversation.messages} threadId={session.threadId} busy={busy} stale={conversation.stale} actionsEnabled={info?.capabilities.includes('agent-buttons')} discordUrl={links?.browser} preview={previewAttachment} forwardAudio={info?.capabilities.includes('audio-prompt') && !conversation.stale && !pending && !forwarding ? forwardAttachment : undefined} />}
        {outgoing.filter(item => !isPublished(item, conversation.messages)).map(item => <OutgoingMessage key={item.id} text={item.text} files={item.attachments || item.files.map(id => ({ id, name: 'Attached file' }))} state={item.state} queued={item.delivery === 'queue'} canRestore={!draft.conflict && !draft.draft.text && !draft.draft.files.length} restore={() => { if (!draft.conflict && !draft.current.current.text && !draft.current.current.files.length) draft.save({ text: item.text, files: item.attachments || [], anchor: item.text.length, head: item.text.length }) }} />)}
      </> }</div>}
      {draft.conflict && <div className="chat-error" role="alert">This draft changed in another window. <button onClick={draft.keep}>Keep my draft</button><button onClick={draft.reload}>Load saved draft</button></div>}
      {aboveLatest && !expanded && !block && !loading && <div className="chat-scroll-anchor"><TooltipHint label="Scroll to latest message"><button className="chat-jump-latest" aria-label="Scroll to latest message" onClick={() => { if (transcript.current) { transcript.current.scrollTop = transcript.current.scrollHeight; remember() } }}><ArrowDown size={16} /></button></TooltipHint></div>}
      <PromptComposer draftOwner={draft.owner} model={startingModels ? initialModel ?? undefined : selectedModel || session?.model}
        operationNotice={(operationError || pending && ['unknown', 'failed'].includes(receipt?.state || '')) && <div className="chat-operation" role="status">
          {pending && <strong>{receipt?.state || 'Submission needs attention'}</strong>}
          {receipt?.state === 'unknown' && <span>{receipt.error || 'Delivery uncertain. Your prompt was saved. Inspect Discord before deciding to send again.'}</span>}
          {operationError && <span>{operationError}</span>}
          {pending && <small>Operation {pending.id}</small>}
          {pending && receipt?.state !== 'transcribing' && <button onClick={() => { if (confirm('This does not undo the submission. Only clear the delivery guard after checking Discord and confirming it is safe to submit again.')) { localStorage.removeItem(pendingKey); setPending(null); setReceipt(null); submissionLock.current = false } }}>Resolve delivery guard…</button>}
        </div>}
        selectionMenu={selectionMenu} transcribing={receipt?.state === 'transcribing'}
        promptError={!block && conversation.stale ? 'Connection lost.' : draft.storageError ? 'Draft not saved.'
          : draft.conflict ? 'Draft conflict.' : draft.attachmentSyncError ? 'Attachment sync failed.' : undefined}
        selectModel={startingModels || session && info?.capabilities.includes('model-controls') ? mode => setModelPicker({ name: mode === 'model' ? 'models' : 'effort', arguments: '' }) : undefined}
        audioEnabled={Boolean(info?.capabilities.includes('audio-prompt'))} onBusyChange={value => { inputBusy.current = value }} draft={draft.draft} change={draft.save} expanded={expanded && !block && !loading} toggle={() => { remember(); setExpanded(value => !value) }} enabled={!loading && !block && !forwarding && !conversation.stale && !draft.conflict} busy={busy && !loading && !block && !conversation.stale} pending={Boolean(pending)} catalog={catalog} catalogLoading={catalogLoading} catalogError={catalogError} retryCatalog={() => setCatalogRetry(value => value + 1)} submit={submit} stop={() => { if (session && confirm('Stop the current turn and clear its queued prompts?')) void chatRequest(`threads/${session.threadId}/abort`, z.object({ stopped: z.boolean() }), jsonRequest({})).catch(error => setOperationError(error.message)) }} />
    </>}
  </main>
}
