import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Plus, Search, X } from 'lucide-react'
import { BrandLogo } from '../components/brand-logo'
import { RecoveryHush } from '../components/recovery-hush'
import { WorkspaceEmpty } from './conversation-empty'
import type { Project, Session, Snapshot } from '../../shared/model'
import { useSnapshotVerified } from '../hooks/use-snapshot-verified'
import { fuzzyScore } from '../../shared/search'
import { DesktopTitlebar } from '../components/desktop-titlebar'
import { ConversationSearch } from '../components/conversation-search'
import { useUnread } from '../hooks/use-unread'
import { LaterSessions, useLater } from '../hooks/use-later'
import { PinnedSessions, usePinned } from '../hooks/use-pinned'
import { PinLimitDialog } from '../components/pin-limit-dialog'
import { ThreadDeletionProvider } from '../components/thread-deletion'
import { ReferencedSessions, SelectedSession, SessionNavigation, WorkspaceControls } from './navigation'
import type { ChatTarget } from './pane'
import { mobileManagerStyle } from './mobile-style'
import { ConversationSkeleton } from './conversation-skeleton'
import { ProjectBrowser } from './project-browser'
import { Kbd, KbdGroup } from '../components/ui/kbd'
import { SchedulesContext, useSchedules } from '../schedules/use-schedules'
import { ScheduleDialogs, SchedulePane } from '../schedules/pane'
import { WorkspaceSectionsContext, type WorkspaceSection } from './sections'
import { ProposalsContext, useProposals } from '../proposals/use-proposals'
import { ProposalPane } from '../proposals/pane'
import { useCatchUp } from './use-catch-up'
import { CatchUpPane } from './catch-up'
import { SidebarToggle } from './sidebar-toggle'
import { ManagementHost } from './sections'
import { PluginsProvider } from '../plugins/context'
import { VoiceControls, VoiceHub } from '../plugins/voice-hub'
import { PluginManager, PluginWorkspace, requestedPluginSection } from '../plugins/views'
import { ReviewSummaryCache } from './review-summary'
import './workspace.css'
import './rounded-workspace.css'
const ConversationPane = lazy(async () => ({ default: (await import('./pane')).ConversationPane }))
const sidebarMinWidth = 430, sidebarMaxRatio = .3
const lastSessionKey = 'threaddeck:chat-last-session'
function rememberSession(session: Session) { try { localStorage.setItem(lastSessionKey, session.id) } catch { /* optional navigation preference */ } }

export function SessionFinder({ sessions, projects, select, create, close, history, initialNewThread: newThread = false, currentProject, newSession }: { sessions: Session[]; projects: Project[]; select: (session: Session) => void; create: (project: Project) => void; close: () => void; history: () => void; initialNewThread?: boolean; currentProject?: Project; newSession?: () => void }) {
  const [query, setQuery] = useState(''), [index, setIndex] = useState(0)
  const dialog = useRef<HTMLDialogElement>(null), input = useRef<HTMLInputElement>(null), results = useRef<HTMLDivElement>(null)
  useEffect(() => { input.current?.focus() }, [])
  useLayoutEffect(() => { const previous = document.activeElement, panel = dialog.current; panel?.showModal(); input.current?.focus(); return () => { panel?.close(); if (previous instanceof HTMLElement && previous.isConnected) previous.focus() } }, [])
  const hits = sessions.map(session => ({ session, score: query ? Math.max(fuzzyScore(query, session.title), fuzzyScore(query, projects.find(p => p.id === session.projectId)?.name || '')) : session.updatedAt })).filter(hit => hit.score > 0).sort((a, b) => b.score - a.score).slice(0, 100)
  const projectHits = projects.map(project => ({ project, score: query ? fuzzyScore(query, project.name) : 1 })).filter(hit => hit.score > 0).sort((a, b) => b.score - a.score)
  const count = newThread ? projectHits.length : hits.length
  useEffect(() => { results.current?.querySelectorAll('button')[index]?.scrollIntoView?.({ block: 'nearest' }) }, [index, query, newThread])
  return <dialog ref={dialog} className={`chat-session-finder${newThread ? '' : ' conversation-finder-frame'}`} aria-label={newThread ? 'New thread / OpenCode session' : 'Find a session'} onKeyDown={e => {
    if (e.nativeEvent.isComposing || e.repeat || ['Control', 'Meta', 'Alt', 'Shift'].includes(e.key)) return
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k' && !newThread) {
      e.preventDefault(); e.stopPropagation(); history(); return
    }
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'n') {
      e.preventDefault(); e.stopPropagation()
      if (e.shiftKey && currentProject) create(currentProject)
      else if (!e.shiftKey && !newThread) newSession?.()
    }
  }} onCancel={event => { event.preventDefault(); close() }} onClick={event => { if (event.target === dialog.current) close() }}>
    <header><Search size={18} /><input ref={input} aria-label={newThread ? 'Find a project' : 'Find a session'} placeholder={newThread ? 'Find a project…' : 'Find a conversation…'} value={query} onChange={e => { setQuery(e.target.value); setIndex(0) }} onKeyDown={e => { if (e.nativeEvent.isComposing) return; if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setIndex(i => Math.max(0, Math.min(count - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))) } if (e.key === 'Enter') { e.preventDefault(); if (newThread) { if (projectHits[index]) create(projectHits[index].project) } else if (hits[index]) select(hits[index].session) } }} /><button aria-label="Close session finder" onClick={close}><X size={18} /></button></header>
    {newThread && currentProject && <button className="chat-new-thread" aria-keyshortcuts="Control+Shift+N Meta+Shift+N" onClick={() => create(currentProject)}><Plus size={14} /><span>New session in {currentProject.name}</span><KbdGroup><Kbd>Ctrl / ⌘</Kbd>+<Kbd>Shift</Kbd>+<Kbd>N</Kbd></KbdGroup></button>}
    {!newThread && <button className="chat-new-thread" aria-keyshortcuts="Control+K Meta+K" onClick={history}><Search size={14} /><span>Search conversation history…</span><KbdGroup><Kbd>Ctrl / ⌘</Kbd>+<Kbd>K</Kbd></KbdGroup></button>}
    <div ref={results} className="chat-finder-results">{newThread ? projectHits.map(({ project }, i) => <button key={project.id} className={index === i ? 'selected' : ''} onMouseMove={() => setIndex(i)} onClick={() => create(project)}><strong>{project.name}</strong><small>Create an OpenCode session and Discord thread</small></button>) : hits.map(({ session }, i) => <button key={session.id} className={index === i ? 'selected' : ''} onClick={() => select(session)} onMouseMove={() => setIndex(i)}><strong>{session.title}</strong><small>{projects.find(p => p.id === session.projectId)?.name} · {session.status}</small></button>)}
      {!count && !newThread && <RecoveryHush scene="lost-thread" />}
      {!count && <p className="chat-muted">{newThread ? 'No matching projects.' : 'No matching sessions.'}</p>}
    </div>
    <footer className="chat-finder-keybindings"><span><Kbd>↑ ↓</Kbd> navigate</span><span><Kbd>Enter</Kbd> {newThread ? 'create' : 'open'}</span><span><Kbd>Esc</Kbd> exit</span></footer>
  </dialog>
}
function ProjectDiscovery({ close, create }: { close: () => void; create: (project: Project) => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => { const previous = document.activeElement, panel = dialog.current; panel?.showModal(); return () => { panel?.close(); if (previous instanceof HTMLElement && previous.isConnected) previous.focus() } }, [])
  return <dialog ref={dialog} className="chat-session-finder conversation-finder-frame" aria-label="Discover / add project" onCancel={event => { event.preventDefault(); close() }} onClick={event => { if (event.target === dialog.current) close() }}><ProjectBrowser close={close} create={create} /></dialog>
}
export function ChatWorkspace({ snapshot, children, detachedSession, transportError = false }: { snapshot: Snapshot | null; children?: ReactNode; detachedSession?: string; transportError?: boolean }) {
  const pins = usePinned(snapshot?.projects || [])
  const later = useLater(snapshot?.projects || [])
  const referenced = useMemo(() => snapshot?.projects.flatMap(project => project.sessions) || [], [snapshot?.projects])
  return <PluginsProvider><PinnedSessions.Provider value={pins}><LaterSessions.Provider value={later}><ReferencedSessions.Provider value={referenced}>
    <Workspace snapshot={snapshot} detachedSession={detachedSession} transportError={transportError}>{children}</Workspace>
    {pins.pinLimitReached && <PinLimitDialog close={pins.dismissPinLimit} />}
  </ReferencedSessions.Provider></LaterSessions.Provider></PinnedSessions.Provider></PluginsProvider>
}

function Workspace({ snapshot, children, detachedSession, transportError }: { snapshot: Snapshot | null; children?: ReactNode; detachedSession?: string; transportError: boolean }) {
  const detached = Boolean(detachedSession)
  const [section, setSection] = useState<WorkspaceSection>(() => !detached && requestedPluginSection(window.location.search) || 'threads')
  const [railHost, setRailHost] = useState<HTMLDivElement | null>(null)
  const voiceToggle = useRef<(() => void) | null>(null)
  const [calling, setCalling] = useState(false)
  const [pluginSidebarHost, setPluginSidebarHost] = useState<HTMLDivElement | null>(null)
  const [managementHost, setManagementHost] = useState<HTMLDivElement | null>(null)
  const calendarSection = section === 'plugin:calendar'
  const schedules = useSchedules({ section, setSection })
  const proposals = useProposals(section === 'proposals')
  const scheduleSection = section === 'schedules'
  const [target, setTarget] = useState<ChatTarget | null>(null), [finder, setFinder] = useState(false), [drawer, setDrawer] = useState(false)
  const [historyOpen, setHistoryOpen] = useState(false)
  const [newThread, setNewThread] = useState(false)
  const [discovering, setDiscovering] = useState(false)
  const [focusRequest, setFocusRequest] = useState(0)
  const restored = useRef(false), [missingSession, setMissingSession] = useState(false)
  const [desktopSession, setDesktopSession] = useState<string | null>(detachedSession ?? null)
  const [viewportWidth, setViewportWidth] = useState(innerWidth), [sidebar, setSidebar] = useState(() => Boolean(requestedPluginSection(window.location.search)) || localStorage.getItem('threaddeck:chat-sidebar') !== 'false')
  const narrow = viewportWidth < Math.ceil(sidebarMinWidth / sidebarMaxRatio)
  const [width, setWidth] = useState(() => Number(localStorage.getItem('threaddeck:chat-sidebar-width')) || 430)
  const projects = snapshot?.projects || [], sessions = projects.flatMap(project => project.sessions), manager = useRef<HTMLElement>(null)
  const { markRead, markUnread, unread } = useUnread(projects)
  const catchUp = useCatchUp(projects, unread)
  const [summaryCache] = useState(() => new ReviewSummaryCache())
  const [summaryPreparing, setSummaryPreparing] = useState(false)
  const navigationVersion = useRef(0), mounted = useRef(true)
  useEffect(() => { mounted.current = true; return () => { mounted.current = false } }, [])
  const cancelSummaryPreparation = useCallback(() => { navigationVersion.current++; setSummaryPreparing(false) }, [])
  const summaryVisible = catchUp.visible && section === 'threads'
  const documentSection = section !== 'threads' || summaryVisible
  const leaveCatchUp = useRef(catchUp.leave); leaveCatchUp.current = catchUp.leave
  const showCatchUp = () => { cancelSummaryPreparation(); restored.current = true; setSection('threads'); catchUp.open(); setFinder(false); setNewThread(false); setHistoryOpen(false); setDiscovering(false); setDrawer(false) }
  const current = useRef({ target, sessions, projects, documentSection }); current.current = { target, sessions, projects, documentSection }
  const chord = useRef(0), spaces = useRef(0)
  const pendingFocus = useRef<'focus' | 'toggle' | null>(null)
  const open = useCallback((session: Session) => {
    const project = current.current.projects.find(p => p.id === session.projectId)
    if (project) { cancelSummaryPreparation(); restored.current = true; leaveCatchUp.current(); setSection('threads'); if (!detached) rememberSession(session); setTarget({ session, project }); setFocusRequest(value => value + 1); setFinder(false); setNewThread(false); setHistoryOpen(false); setDiscovering(false); setDrawer(false) }
  }, [cancelSummaryPreparation, detached])
  const find = useCallback(() => { cancelSummaryPreparation(); setNewThread(false); setDiscovering(false); setHistoryOpen(false); setFinder(true) }, [cancelSummaryPreparation])
  const newSession = useCallback(() => { cancelSummaryPreparation(); setFinder(false); setHistoryOpen(false); setDiscovering(false); setNewThread(true) }, [cancelSummaryPreparation])
  const discover = useCallback(() => { cancelSummaryPreparation(); setFinder(false); setNewThread(false); setHistoryOpen(false); setDiscovering(true) }, [cancelSummaryPreparation])
  useEffect(() => window.threaddeckDesktop?.onOpenSession?.(setDesktopSession), [])
  useEffect(() => {
    if (!desktopSession) return
    const session = sessions.find(item => item.id === desktopSession)
    if (session) { restored.current = true; open(session); setDesktopSession(null) }
    else if (detached && snapshot?.health === 'connected') setMissingSession(true)
  }, [desktopSession, sessions, open])
  useEffect(() => {
    window.threaddeckDesktop?.viewing?.(documentSection ? null : target?.session?.id ?? null)
    return () => window.threaddeckDesktop?.viewing?.(null)
  }, [target?.session?.id, documentSection])
  const start = useCallback((project: Project) => {
    const original = current.current.projects.find(item => item.id === project.id) || project
    cancelSummaryPreparation(); restored.current = true; leaveCatchUp.current(); setSection('threads')
    setTarget({ project: original }); setFocusRequest(value => value + 1); setFinder(false); setNewThread(false); setDiscovering(false); setHistoryOpen(false); setDrawer(false)
  }, [cancelSummaryPreparation])
  useEffect(() => {
    if (detached) return
    if (documentSection) { restored.current = true; return }
    if (restored.current || desktopSession || !snapshot || snapshot.health !== 'connected' || finder || historyOpen || newThread || discovering) return
    if (target) { restored.current = true; return } // Never replace explicit navigation.
    if (!sessions.length) return // A connected source can still be loading its startup inventory.
    if (catchUp.unseenCount > 0) {
      restored.current = true; setSummaryPreparing(true)
      const version = navigationVersion.current
      void summaryCache.prepare(sessions.filter(session => unread.has(session.id))).finally(() => {
        if (mounted.current && version === navigationVersion.current) { setSummaryPreparing(false); catchUp.open() }
      })
      return
    }
    let saved: string | null = null
    try { saved = localStorage.getItem(lastSessionKey) } catch { /* optional navigation preference */ }
    if (!saved) { restored.current = true; return }
    const session = snapshot.projects.flatMap(project => project.sessions).find(session => session.id === saved)
    if (session) { restored.current = true; open(session) }
    // A connected backend can still have an incomplete startup inventory. Keep
    // watching subsequent snapshots rather than consuming the restore attempt.
    else setMissingSession(true)
  }, [snapshot, open, target, finder, historyOpen, newThread, discovering, desktopSession, documentSection, catchUp.unseenCount])
  useEffect(() => { if (section !== 'threads') { cancelSummaryPreparation(); leaveCatchUp.current() } }, [section, cancelSummaryPreparation])
  useEffect(() => { pendingFocus.current = null; chord.current = 0; spaces.current = 0; if ((section === 'schedules' || section === 'proposals') && narrow) setDrawer(true) }, [section])
  useEffect(() => {
    if (!target) return
    restored.current = true; setMissingSession(false)
  }, [target])
  useEffect(() => {
    const resize = () => setViewportWidth(innerWidth)
    window.addEventListener('resize', resize); return () => window.removeEventListener('resize', resize)
  }, [])
  useEffect(() => setDrawer(false), [narrow])
  useEffect(() => { if (detached) return; try { localStorage.setItem('threaddeck:chat-sidebar', String(sidebar)); localStorage.setItem('threaddeck:chat-sidebar-width', String(width)) } catch { /* optional layout preference */ } }, [sidebar, width, detached])
  useEffect(() => {
    const flushFocus = () => {
      if (!pendingFocus.current || !document.querySelector('[data-chat-ready]')) return
      const detail = pendingFocus.current; pendingFocus.current = null
      window.dispatchEvent(new CustomEvent('threaddeck:composer-request', { detail }))
    }
    const focus = (toggle = false) => {
      if (current.current.documentSection) return
      for (const panel of document.querySelectorAll<HTMLElement>('[popover]:popover-open')) panel.hidePopover()
      if (!current.current.target && current.current.sessions[0]) open(current.current.sessions[0])
      else if (!current.current.target) { setFinder(true); return }
      setDrawer(false)
      pendingFocus.current = toggle ? 'toggle' : 'focus'
      requestAnimationFrame(flushFocus)
    }
    const key = (event: KeyboardEvent) => {
      if (event.isComposing || event.repeat || ['Control', 'Meta', 'Alt', 'Shift'].includes(event.key)) return
      if (document.querySelector('dialog[open], .profile-popup:popover-open')) return
      const ctrl = event.ctrlKey || event.metaKey, p = event.key.toLowerCase() === 'p'
      if (p && !event.altKey && !event.shiftKey && chord.current && performance.now() - chord.current < 550) { event.preventDefault(); event.stopPropagation(); chord.current = 0; focus(true); return }
      if (ctrl && p && !event.altKey && !event.shiftKey) { event.preventDefault(); event.stopPropagation(); chord.current = performance.now(); focus(); return }
      chord.current = 0
      if (ctrl && event.key.toLowerCase() === 'j' && !event.altKey && !event.shiftKey) { event.preventDefault(); event.stopPropagation(); discover(); return }
      if (ctrl && event.key.toLowerCase() === 'n' && !event.altKey) {
        event.preventDefault(); event.stopPropagation()
        if (event.shiftKey && current.current.target) start(current.current.target.project)
        else newSession()
        return
      }
      if (ctrl && (event.key.toLowerCase() === 'k' || event.key === 'Tab' && Boolean(window.threaddeckDesktop))) { event.preventDefault(); event.stopPropagation(); setNewThread(false); setFinder(true); return }
      const el = event.target as HTMLElement
      if (ctrl && event.key === 'Enter' && !current.current.documentSection && current.current.target) {
        // Ctrl+R can start capture with focus still on the transcript.
        const capture = document.querySelector('.chat-composer .chat-capture')
        if (capture) {
          if (event.defaultPrevented || event.altKey || event.shiftKey || document.querySelector('[popover]:popover-open, [role="menu"], .chat-manager.drawer[data-open="true"]')) return
          if (!el.closest('.chat-composer') && el.closest('input,textarea,select,[contenteditable]')) return
          event.preventDefault(); event.stopPropagation()
          capture.querySelector<HTMLButtonElement>('.chat-capture-submit')?.click()
          return
        }
        if (el.closest('.chat-composer')) {
          event.preventDefault(); event.stopPropagation()
          window.dispatchEvent(new CustomEvent('threaddeck:composer-submit', { detail: event.shiftKey ? 'queue' : 'send' }))
          return
        }
      }
      if (event.code === 'Space' && !ctrl && !event.altKey && !el.closest('input,textarea,select,[contenteditable],button,a,[role="button"],dialog')) {
        event.preventDefault(); event.stopPropagation(); const now = performance.now()
        if (spaces.current && now - spaces.current < 350) { setNewThread(false); setFinder(true); spaces.current = 0 } else spaces.current = now
      } else spaces.current = 0
    }
    const typing = () => { chord.current = 0 }
    window.addEventListener('input', typing, true); window.addEventListener('pointerdown', typing, true); window.addEventListener('threaddeck:pane-ready', flushFocus)
    window.addEventListener('keydown', key, true)
    return () => { window.removeEventListener('keydown', key, true); window.removeEventListener('input', typing, true); window.removeEventListener('pointerdown', typing, true); window.removeEventListener('threaddeck:pane-ready', flushFocus) }
  }, [open, start, newSession, discover])
  useEffect(() => {
    if (!drawer || !narrow) return
    const previous = document.activeElement
    const voice = manager.current?.querySelector<HTMLElement>('.voice-error button,.voice-end')
    const focusFrame = voice ? requestAnimationFrame(() => voice.focus({ preventScroll: true })) : 0
    if (!voice) manager.current?.querySelector<HTMLElement>('button,input,a')?.focus()
    const key = (event: KeyboardEvent) => {
      if (event.defaultPrevented || (event.target instanceof HTMLElement && event.target.closest('[role="menu"]'))) return
      if (document.querySelector('dialog[open], .profile-popup:popover-open')) return
      if (event.key === 'Escape' && !document.querySelector('[popover]:popover-open')) { event.preventDefault(); setDrawer(false) }
      if (event.key === 'Tab' && manager.current) {
        const controls = [...manager.current.querySelectorAll<HTMLElement>('button,input,a,select')].filter(el => !el.hasAttribute('disabled') && el.getBoundingClientRect().width > 0)
        const first = controls[0], last = controls.at(-1)
        if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus() }
        else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus() }
      }
    }
    window.addEventListener('keydown', key)
    return () => { cancelAnimationFrame(focusFrame); window.removeEventListener('keydown', key); if (previous instanceof HTMLElement && previous.isConnected) previous.focus() }
  }, [drawer, narrow])
  const active = target?.session ? sessions.find(s => s.id === target.session!.id) || target.session : undefined
  const selected = target ? { ...target, ...(active && { session: active }) } : null
  useEffect(() => {
    if (!detached) return
    document.title = `${active?.title || 'Thread'} — ThreadDeck`
    return () => { document.title = 'ThreadDeck' }
  }, [detached, active?.title])
  const maxWidth = Math.max(sidebarMinWidth, Math.floor((viewportWidth - (detached ? 0 : 88)) * sidebarMaxRatio)), sidebarWidth = Math.max(sidebarMinWidth, Math.min(width, maxWidth))
  const hasPane = Boolean(target) || documentSection || summaryPreparing
  const sidebarOpen = !detached && (!hasPane || (narrow ? drawer : sidebar))
  const revealSidebar = () => narrow ? setDrawer(true) : setSidebar(true)
  const toggleSidebar = () => { if (hasPane) { if (narrow) setDrawer(value => !value); else setSidebar(value => !value) } }
  const closeCatchUp = () => {
    catchUp.close()
    if (!target) {
      let saved: string | null = null
      try { saved = localStorage.getItem(lastSessionKey) } catch { /* optional navigation preference */ }
      const previous = sessions.find(session => session.id === saved)
      if (previous) open(previous)
    }
  }
  const selectTask = useCallback((id: number) => { schedules.select(id); setDrawer(false) }, [schedules.select])
  const selectProposal = useCallback((id: string) => { proposals.select(id); setDrawer(false) }, [proposals.select])
  const sessionStatusVerified = useSnapshotVerified(snapshot, transportError)
  const navigateSection = (value: WorkspaceSection) => {
    setSection(value)
    if (value === 'management' || section === 'management' && value === 'threads') { setDrawer(false); return }
    // Settings must be reachable behind the narrow drawer. Never persist a
    // collapsed desktop sidebar just because the user opened Plugins.
    if (value === 'plugins' && narrow) setDrawer(false)
    else revealSidebar()
  }
  const selectedId = documentSection && section !== 'management' ? null : active?.id || null
  const threadTitle = selected?.session?.title || 'New conversation'
  const titleTabs = catchUp.tabOpen && <nav className="catch-up-tabs" aria-label="Workspace tabs">
    {selected && <button className="catch-up-session-tab" onClick={catchUp.leave} aria-pressed={!summaryVisible} title={threadTitle}>
      <strong className="chat-thread-title">{threadTitle}</strong>
    </button>}
    <div className="catch-up-tab" data-active={summaryVisible}>
      <button onClick={showCatchUp} aria-pressed={summaryVisible}>Review summary</button>
      <button onClick={closeCatchUp} aria-label="Close review summary tab" title="Close review summary tab"><X size={14} /></button>
    </div>
  </nav>
  function deleted(id: string) {
    try { if (localStorage.getItem(lastSessionKey) === id) localStorage.removeItem(lastSessionKey) } catch { /* optional navigation preference */ }
    if (current.current.target?.session?.id !== id) return
    setTarget(null)
    setDrawer(false)
    setMissingSession(detached)
  }
  return <WorkspaceSectionsContext.Provider value={{ section, setSection: navigateSection }}><ProposalsContext.Provider value={{ ...proposals, selectProposal }}><SchedulesContext.Provider value={{ ...schedules, selectTask }}><SelectedSession.Provider value={selectedId}><SessionNavigation.Provider value={open}><WorkspaceControls.Provider value={{ compact: true, railHost, sessionStatusVerified, find, discover, catchUp: { open: showCatchUp, active: summaryVisible, unseenCount: catchUp.unseenCount }, create: project => { if (project) start(project); else newSession() }, threadId: documentSection ? undefined : active?.threadId, ...(hasPane && { toggleSidebar }), sidebarOpen }}>
    <ThreadDeletionProvider available={snapshot?.retentionAvailable} deleted={deleted}>
    <DesktopTitlebar hideAppPreview />
    <div ref={setManagementHost} className={`chat-workspace rounded-workspace ${detached ? 'detached-workspace' : ''} ${!hasPane ? 'manager-only' : ''}`} style={{ height: window.threaddeckDesktop ? 'calc(100dvh - 38px)' : '100dvh', '--chat-sidebar-width': `${sidebarWidth}px` } as React.CSSProperties}>
    <style>{mobileManagerStyle}</style>
    {!detached && <div className="workspace-rail-host" ref={setRailHost} />}
    {!detached && hasPane && narrow && <button className="chat-drawer-backdrop" data-open={drawer} aria-hidden={!drawer} tabIndex={drawer ? 0 : -1} aria-label="Close sidebar" onClick={() => setDrawer(false)} />}
    {!detached && <div className={`chat-sidebar-slot ${hasPane && narrow ? 'mobile' : ''}`} data-open={sidebarOpen}>
      <aside id="session-manager" ref={manager} inert={!sidebarOpen} aria-hidden={!sidebarOpen} data-open={sidebarOpen} className={`chat-manager ${hasPane && narrow ? 'drawer' : ''}`} aria-label={calendarSection ? 'Calendar summary' : 'Session manager'} {...(hasPane && narrow && drawer ? { role: 'dialog', 'aria-modal': true } : {})}>
        <div style={{ display: calendarSection ? 'none' : 'block', height: '100%' }}><VoiceControls.Provider value={{ calling, toggle: () => voiceToggle.current?.() }}><ManagementHost.Provider value={managementHost}>{children}</ManagementHost.Provider></VoiceControls.Provider></div>
        {calendarSection && <div ref={setPluginSidebarHost} style={{ height: '100%', minHeight: 0 }} />}
        <VoiceHub toggleRef={voiceToggle} calling={calling} setCalling={setCalling} thread={documentSection ? undefined : active?.threadId} open={id => { const session = sessions.find(s => s.threadId === id); if (session) open(session) }} reveal={revealSidebar} />
      </aside>
    </div>}
    {!detached && hasPane && !narrow && sidebar && <div className="chat-resizer" role="separator" tabIndex={0} aria-label="Resize sidebar" aria-orientation="vertical" aria-valuemin={sidebarMinWidth} aria-valuemax={maxWidth} aria-valuenow={sidebarWidth} onPointerDown={event => {
      const element = event.currentTarget; element.setPointerCapture(event.pointerId)
      const move = (e: PointerEvent) => setWidth(Math.max(sidebarMinWidth, Math.min(maxWidth, e.clientX - (manager.current?.getBoundingClientRect().left || 0))))
      const stop = () => { element.removeEventListener('pointermove', move); element.removeEventListener('pointerup', stop); element.removeEventListener('pointercancel', stop) }
      element.addEventListener('pointermove', move); element.addEventListener('pointerup', stop); element.addEventListener('pointercancel', stop)
    }} onKeyDown={e => { if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') { e.preventDefault(); setWidth(Math.max(sidebarMinWidth, Math.min(maxWidth, sidebarWidth + (e.key === 'ArrowRight' ? 20 : -20)))) } }} />}
    {scheduleSection && <SchedulePane projects={projects} sidebar={toggleSidebar} sidebarOpen={sidebarOpen} />}
    {section === 'proposals' && <ProposalPane projects={projects} open={open} sidebar={toggleSidebar} sidebarOpen={sidebarOpen} narrow={narrow} />}
    {section === 'plugins' && <Suspense fallback={<main className="chat-pane"><p role="status">Loading Plugins…</p></main>}><PluginManager /></Suspense>}
    {section.startsWith('plugin:') && <PluginWorkspace section={section} projects={projects} open={open} sidebarHost={pluginSidebarHost} />}
    {section === 'threads' && hasPane && <div className="catch-up-workspace">
    {summaryVisible && <header className="chat-pane-header">
      {selected && <div><span className="chat-channel-name" title={selected.project.name}><span className="channel-hash" aria-hidden="true">#</span> {selected.project.name}</span></div>}
      {titleTabs}
    </header>}
    {summaryPreparing && <main className="chat-pane review-preparing"><SidebarToggle open={sidebarOpen} toggle={toggleSidebar} /><p role="status">Preparing review summary…</p></main>}
    {summaryVisible && <CatchUpPane entries={catchUp.entries} open={open} connected={snapshot?.health === 'connected'} cache={summaryCache} />}
    {!documentSection && selected && <Suspense fallback={<main className="chat-pane"><div className="chat-transcript"><ConversationSkeleton /></div></main>}><ConversationPane key={selected.session?.id || `new:${selected.project.id}`} target={selected} titleTabs={titleTabs} focusRequest={focusRequest} mobileSidebar={!detached && narrow} sidebarOpen={sidebarOpen} sidebar={toggleSidebar} created={(session, project) => { if (!detached) rememberSession(session); setTarget({ session, project }); setFocusRequest(value => value + 1) }} unread={Boolean(selected.session && unread.has(selected.session.id))} markRead={markRead} markUnread={markUnread} /></Suspense>}
    </div>}
    {!hasPane && detached && <main className="chat-pane chat-empty-workspace detached-thread-empty"><div>
      {missingSession ? <RecoveryHush scene="lost-thread" /> : <BrandLogo size={36} aria-hidden="true" />}
      <h2>{missingSession ? 'This thread is unavailable' : 'Loading thread…'}</h2><p>{missingSession ? 'It isn’t in the available sessions. Choose another thread or start a new one.' : 'Waiting for the dashboard connection and session inventory.'}</p><button onClick={find}>Find a thread <kbd>Ctrl K</kbd></button></div></main>}
    {!hasPane && !detached && <main className="chat-pane chat-workspace-start"><WorkspaceEmpty missing={missingSession} find={find} create={newSession} connect={discover} /></main>}
    {!detached && !hasPane && <button className="chat-manager-new" onClick={find}><Search size={15} />Find conversation <kbd>Ctrl K</kbd></button>}
    <ScheduleDialogs projects={projects} />
    {finder && <SessionFinder currentProject={target?.project} sessions={sessions} projects={projects} select={open} create={start} close={() => setFinder(false)} newSession={newSession} history={() => { setFinder(false); setHistoryOpen(true) }} />}
    {newThread && <SessionFinder initialNewThread currentProject={target?.project} sessions={sessions} projects={projects} select={open} create={start} close={() => setNewThread(false)} history={() => {}} />}
    {discovering && <ProjectDiscovery close={() => setDiscovering(false)} create={start} />}
    {historyOpen && <ConversationSearch close={() => setHistoryOpen(false)} titleSearch={find} onSelect={hit => {
      const known = sessions.find(session => session.id === hit.id || session.threadId === hit.threadId)
      if (known) { open(known); return true }
      const candidates = projects.filter(project => project.name === hit.project)
      if (candidates.length !== 1) return false // Keep unavailable or ambiguous results inside the app too.
      open({ id: hit.id, threadId: hit.threadId, guildId: hit.guildId, title: hit.title, projectId: candidates[0].id, updatedAt: hit.updatedAt, status: 'idle', agentCount: 0 }); return true
    }} />}
  </div></ThreadDeletionProvider></WorkspaceControls.Provider></SessionNavigation.Provider></SelectedSession.Provider></SchedulesContext.Provider></ProposalsContext.Provider></WorkspaceSectionsContext.Provider>
}
