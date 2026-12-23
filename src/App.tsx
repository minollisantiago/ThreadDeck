import { useContext, useEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { Archive, ChevronDown, CircleAlert, FolderPlus, Hash, Newspaper, Plus, SearchCode } from 'lucide-react'
import { BrandLogo } from './components/brand-logo'
import { TooltipHint } from './components/ui/tooltip'
import { Kbd, KbdGroup } from './components/ui/kbd'
import { Button } from './components/ui/button'
import { SidebarSearch } from './components/sidebar-search'
import { HeaderControls } from './components/header-controls'
import { ConnectionIndicator } from './components/connection-indicator'
import { ProfileControls } from './components/profile-controls'
import { ProfileProvider } from './components/profile-provider'
import { ConnectionNotice } from './components/connection-notice'
import { ThreadOptions } from './components/thread-options'
import { FilterTabs } from './components/filter-tabs'
import { ProjectUnreadPill } from './components/project-unread-pill'
import { ProjectCreateButton } from './components/project-create-button'
import { ProjectActivity } from './components/project-activity'
import { SessionRow } from './components/session-row'
import { ProjectCollapse } from './components/project-collapse'
import { StatePanels } from './components/state-panels'
import { useAppearance } from './hooks/use-appearance'
import { useSnapshot } from './hooks/use-snapshot'
import { useThreadListMotion } from './hooks/use-thread-list-motion'
import { useUnread } from './hooks/use-unread'
import { PinnedSessions, usePinned } from './hooks/use-pinned'
import { LaterSessions, useLater } from './hooks/use-later'
import { DesktopTitlebar } from './components/desktop-titlebar'
import { ConversationSearch } from './components/conversation-search'
import { isActive, isAttention, type Project, type Session, type Snapshot } from '../shared/model'
import { snapshotStaleAfterMs } from '../shared/update-timing'
import { SelectedSession, SessionNavigation, WorkspaceControls } from './chat/navigation'
import { ChatWorkspace } from './chat/workspace'
import { WorkspaceRail } from './chat/workspace-rail'
import { ScheduleSidebar } from './schedules/sidebar'
import { ManagementHost, WorkspaceSectionsContext, WorkspaceTabs } from './chat/sections'
import { ProposalSidebar } from './proposals/sidebar'
import { isGrouping, projectOrder, sessionOrder, stateGroups, visibleProjects, workingCount, type Filter, type Grouping } from './lib/view'
import { allThreadWindow } from './lib/thread-window'
import { PinLimitDialog } from './components/pin-limit-dialog'
import { SessionManagement } from './components/session-management'
import { useSessionCleanup } from './hooks/use-session-cleanup'
import { useRetention } from './hooks/use-retention'

const emptyProjects: Project[] = []

function saved<T>(key: string, fallback: T, validate: (value: unknown) => value is T): T {
  try { const value: unknown = JSON.parse(localStorage.getItem(key) ?? 'null'); return validate(value) ? value : fallback } catch { return fallback }
}
function persist(key: string, value: unknown) { try { localStorage.setItem(key, JSON.stringify(value)) } catch { /* preferences are optional */ } }

function ProjectPanel({ project, rows, collapsed, toggle, verified, now, unread, markRead, markUnread, markProjectRead }: {
  project: Project; rows: Session[]; collapsed: boolean; toggle: () => void; verified: boolean; now: number; unread: ReadonlySet<string>; markRead: (session: Session) => void; markUnread: (session: Session) => void; markProjectRead: (projectId: string) => void
}) {
  const working = workingCount(project.sessions)
  const attention = project.sessions.filter(s => isAttention(s.status)).length
  const unreadCount = project.sessions.filter(s => unread.has(s.id)).length
  const pins = useContext(PinnedSessions)
  const selectedSession = useContext(SelectedSession)
  const ordered = useMemo(() => collapsed ? [] : sessionOrder(rows, verified, unread, pins?.pinned), [collapsed, rows, verified, unread, pins?.pinned])
  const active = unreadCount > 0 || verified && project.sessions.some(isActive) || project.sessions.some(session => pins?.pinned.has(session.id) || session.id === selectedSession)
  return <section className={`project-panel ${active ? 'project-active' : ''}`} aria-labelledby={`heading-${project.id}`}>
    <div className="project-heading" data-connected={!collapsed && project.sessions.length > 0}>
      <TooltipHint label={project.name}><button className="project-toggle" type="button" onClick={toggle} aria-expanded={!collapsed} aria-controls={`sessions-${project.id}`}>
        <span className="sr-only">{project.name} {project.sessions.length} {project.sessions.length === 1 ? 'session' : 'sessions'}{verified && attention > 0 ? ` ${attention} ${attention === 1 ? 'needs' : 'need'} attention` : ''}{unreadCount > 0 ? ` ${unreadCount} unread` : ''}{verified && working > 0 ? ` ${working} working` : ''}{!verified ? ' Status unavailable' : !active ? ' No working threads' : ''}</span>
      </button></TooltipHint>
      <ChevronDown className={`chevron ${collapsed ? 'is-closed' : ''}`} aria-hidden="true" />
      <Hash className="project-channel-icon" aria-hidden="true" />
      <TooltipHint label={project.name}><span className="project-name" id={`heading-${project.id}`} aria-hidden="true">{project.name}</span></TooltipHint>
      <span className="project-pills">
        <ProjectActivity count={working} verified={verified} projectName={project.name} />
        <span className="project-total" aria-hidden="true">{project.sessions.length} {project.sessions.length === 1 ? 'session' : 'sessions'}</span>
        {verified && attention > 0 && <span className="project-attention" aria-hidden="true"><CircleAlert aria-hidden="true" />{attention}<span className="project-attention-label">{attention === 1 ? 'needs' : 'need'} attention</span></span>}
        <ProjectUnreadPill count={unreadCount} projectName={project.name} describedBy={`heading-${project.id}`} className="project-unread" markRead={() => markProjectRead(project.id)} />
        <ProjectCreateButton project={project} />
      </span>
    </div>
    <ProjectCollapse id={`sessions-${project.id}`} collapsed={collapsed}>
      <div className="project-sessions">
        {project.sessions.length ? ordered.map(session => <SessionRow key={session.id} session={session} verified={verified} now={now} unread={unread.has(session.id)} markRead={markRead} markUnread={markUnread} />)
          : <p className="project-empty">No recent Discord sessions.</p>}
      </div>
    </ProjectCollapse>
  </section>
}

export function Dashboard({ snapshot, transportError = false, now = Date.now() }: { snapshot: Snapshot | null; transportError?: boolean; now?: number }) {
  const workspace = useContext(WorkspaceControls)
  const sections = useContext(WorkspaceSectionsContext)
  const selectedSession = useContext(SelectedSession)
  const openFinder = () => workspace ? workspace.find() : setHistoryOpen(true)
  const [query, setQuery] = useState('')
  const [historyOpen, setHistoryOpen] = useState(false)
  const [standaloneManager, setStandaloneManager] = useState(false)
  const managementHost = useContext(ManagementHost)
  const managementOpen = sections ? sections.section === 'management' : standaloneManager
  const setManagementOpen = (show: boolean) => sections ? sections.setSection(show ? 'management' : 'threads') : setStandaloneManager(show)
  const openSession = useContext(SessionNavigation)
  const [filter, setFilter] = useState<Filter>('active')
  const [grouping, setGrouping] = useState<Grouping>(() => saved('threaddeck:grouping', 'project', isGrouping))
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>(() => saved('threaddeck:collapsed', {},
    (v): v is Record<string, boolean> => v !== null && typeof v === 'object' && !Array.isArray(v) && Object.values(v).every(x => typeof x === 'boolean')))
  const { appearance, setAppearance, palette, setPalette, lightTheme, setLightTheme, darkTheme, setDarkTheme } = useAppearance()
  const search = useRef<HTMLInputElement>(null)
  const results = useRef<HTMLDivElement>(null)
  useEffect(() => { persist('threaddeck:collapsed', collapsed) }, [collapsed])
  useEffect(() => { persist('threaddeck:grouping', grouping) }, [grouping])
  useEffect(() => {
    let lastSpace = 0
    function keydown(event: KeyboardEvent) {
      const target = event.target
      const editable = target instanceof HTMLElement && (target.matches('input,textarea,select') || target.isContentEditable || Boolean(target.closest('[contenteditable="true"],dialog,.profile-popup')))
      if (event.repeat || event.isComposing || event.ctrlKey || event.metaKey || event.altKey || editable) { lastSpace = 0; return }
      if (event.code === 'Space' || event.key === ' ') {
        // Preserve native Space activation on controls; only the page background owns this shortcut.
        if (target instanceof HTMLElement && target.closest('button,a,[role="button"],[role="menuitem"]')) { lastSpace = 0; return }
        event.preventDefault()
        const time = Date.now()
        if (lastSpace && time - lastSpace <= 350) { lastSpace = 0; openFinder() }
        else lastSpace = time
        return
      }
      lastSpace = 0
      if (event.key === '/' && !event.ctrlKey && !event.metaKey && !event.altKey && !event.isComposing && !(target instanceof HTMLElement && (target.matches('input,textarea,select') || target.isContentEditable))) {
        event.preventDefault(); search.current?.focus()
      }
    }
    // Capture the shortcut before focused controls or page handlers swallow it.
    window.addEventListener('keydown', keydown, true)
    return () => window.removeEventListener('keydown', keydown, true)
  }, [])
  const old = snapshot?.lastSuccessAt != null && now - snapshot.lastSuccessAt > snapshotStaleAfterMs
  const verified = !transportError && snapshot?.health === 'connected' && !old
  const loading = !transportError && (!snapshot || snapshot.lastSuccessAt === null && snapshot.checkedAt === 0)
  const projects = snapshot?.projects ?? emptyProjects
  const { unread, markRead, markUnread, markAllRead, markProjectRead } = useUnread(projects)
  const pins = usePinned(projects)
  const later = useLater(projects)
  const shared = useRetention(snapshot, selectedSession, pins.pinned, later.later, unread, transportError)
  const legacy = useSessionCleanup(snapshot?.retentionAvailable ? null : snapshot, now, pins.pinned, later.later, selectedSession, transportError)
  const cleanup = snapshot?.retentionAvailable ? { ...legacy, hidden: shared.hidden, error: shared.error } : legacy
  const listedProjects = useMemo(() => projects.map(project => ({ ...project, sessions: project.sessions.filter(session => !cleanup.hidden.has(session.id)) })), [projects, cleanup.hidden])
  const selectedProject = useMemo(() => selectedSession ? projects.find(project => project.sessions.some(session => session.id === selectedSession))?.id : undefined, [projects, selectedSession])
  useEffect(() => {
    if (!selectedProject) return
    setCollapsed(previous => previous[selectedProject] === false ? previous : { ...previous, [selectedProject]: false })
  }, [selectedSession, selectedProject])
  useEffect(() => {
    if (!snapshot || snapshot.lastSuccessAt === null) return
    setCollapsed(previous => {
      const next = { ...previous }
      let changed = false
      for (const project of snapshot.projects) if (!(project.id in next)) {
        next[project.id] = !project.sessions.some(s => isActive(s) || unread.has(s.id) || pins.pinned.has(s.id) || s.id === selectedSession); changed = true
      }
      return changed ? next : previous
    })
  }, [snapshot])
  const sessions = useMemo(() => projects.flatMap(p => p.sessions), [projects])
  const working = useMemo(() => verified ? workingCount(sessions) : 0, [verified, sessions])
  const attention = useMemo(() => verified ? sessions.filter(s => isAttention(s.status) || unread.has(s.id)).length : 0, [verified, sessions, unread])
  const activeProjects = useMemo(() => verified ? visibleProjects(projects, '', 'active', 0, verified, unread, pins.pinned, selectedSession, later.later).length : 0, [verified, projects, unread, pins.pinned, selectedSession, later.later])
  // Only Recent depends on the clock; other tabs should not re-sort on each tick.
  const recentNow = filter === 'recent' ? now : 0
  const shown = useMemo(() => projectOrder(visibleProjects(listedProjects, query, filter, recentNow, verified, unread, pins.pinned, selectedSession, later.later), verified, unread), [listedProjects, query, filter, recentNow, verified, unread, pins.pinned, selectedSession, later.later])
  const windows = useMemo(() => new Map(shown.map(project => [project.id, filter === 'all' ? allThreadWindow(project.sessions, pins.pinned, later.later) : project.sessions])), [shown, filter, pins.pinned, later.later])
  const groups = useMemo(() => grouping === 'state' ? stateGroups(shown.map(project => ({ ...project, sessions: windows.get(project.id)! })), verified, unread, pins.pinned) : [], [grouping, shown, windows, verified, unread, pins.pinned])
  const listOrder = useMemo(() => grouping === 'state' ? groups.flatMap(group => [group.id, ...group.threads.map(({ session }) => session.id)]).join(',') : shown.flatMap(project => [project.id, ...(collapsed[project.id] ? [] : sessionOrder(windows.get(project.id)!, verified, unread, pins.pinned).map(session => session.id))]).join(','), [grouping, groups, shown, windows, collapsed, verified, unread, pins.pinned])
  useThreadListMotion(results, `${grouping}:${filter}:${query}:${listOrder}`)
  const narrowed = query.trim().length > 0 || filter !== 'all' && filter !== 'active'
  const isProjectCollapsed = (project: Project) => collapsed[project.id] ?? (narrowed ? false : !project.sessions.some(s => unread.has(s.id) || pins.pinned.has(s.id) || s.id === selectedSession || verified && isActive(s)))
  const allProjectsCollapsed = shown.length > 0 && shown.every(isProjectCollapsed)
  function toggleProjects() {
    setCollapsed(previous => ({ ...previous, ...Object.fromEntries(shown.map(project => [project.id, !allProjectsCollapsed])) }))
  }
  const healthLabel = loading ? 'Connecting' : verified ? 'Connected' : snapshot?.lastSuccessAt ? 'Connection stale' : 'Disconnected'
  const profile = <ProfileControls showIdentity={!workspace} healthLabel={healthLabel} verified={verified} loading={loading} connectionDetails={transportError ? 'Cannot reach the dashboard server.' : snapshot?.message || (snapshot?.lastSuccessAt != null ? `Last updated ${new Date(snapshot.lastSuccessAt).toLocaleTimeString()}` : 'Waiting for the first successful update.')} />
  const interfaceControls = <HeaderControls appearance={appearance} palette={palette} setAppearance={setAppearance} setPalette={setPalette} lightTheme={lightTheme} setLightTheme={setLightTheme} darkTheme={darkTheme} setDarkTheme={setDarkTheme} />
  const userPanel = <div className="user-panel" aria-label="User panel">
    {profile}
    <ConnectionIndicator snapshot={snapshot} verified={verified} loading={loading} healthLabel={healthLabel} transportError={transportError} />
    {interfaceControls}
  </div>
  const reviewLabel = workspace?.catchUp?.unseenCount ? `Review summary (${workspace.catchUp.unseenCount} unseen ${workspace.catchUp.unseenCount === 1 ? 'thread' : 'threads'})` : 'Review summary'
  const catchUpAction = workspace?.catchUp && <TooltipHint label={reviewLabel}><Button variant="outline" size="icon" className="catch-up-trigger" data-active={workspace.catchUp.active} aria-label={reviewLabel} aria-pressed={workspace.catchUp.active} onClick={workspace.catchUp.open}><Newspaper aria-hidden="true" />{workspace.catchUp.unseenCount > 0 && <span className="catch-up-badge" aria-hidden="true">{workspace.catchUp.unseenCount > 99 ? '99+' : workspace.catchUp.unseenCount}</span>}</Button></TooltipHint>
  const rail = workspace?.railHost && createPortal(<WorkspaceRail navigation={sections} sidebarOpen={Boolean(workspace.sidebarOpen)} toggleSidebar={workspace.toggleSidebar} review={catchUpAction} controls={interfaceControls} profile={profile} />, workspace.railHost)
  const searchAction = <TooltipHint label={<>Advanced search — {workspace ? 'fuzzy session finder' : 'search chat logs'} {workspace && <><KbdGroup><Kbd>Ctrl</Kbd>+<Kbd>K</Kbd></KbdGroup> / </>}<Kbd>Double Space</Kbd></>}><Button variant="outline" size="icon" className="advanced-search" aria-label="Advanced search" aria-haspopup="dialog" onClick={openFinder}><SearchCode aria-hidden="true" /></Button></TooltipHint>
  const management = managementOpen && <SessionManagement shared={snapshot?.retentionAvailable ? shared : undefined} projects={projects} hidden={cleanup.hidden} settings={cleanup.settings} setSettings={cleanup.setSettings} restore={cleanup.restore} open={openSession ?? undefined} error={cleanup.error || (snapshot?.cleanupAvailable === false ? 'Automatic hiding is paused: pending-work checks are unavailable. Update the local Kimaki bridge to enable them.' : '')} close={() => setManagementOpen(false)} />
  return <LaterSessions.Provider value={later}><PinnedSessions.Provider value={pins}>{rail}{!workspace && <DesktopTitlebar />}<div className="app-shell" data-design="classic">
    <header className="page-header">
      <div className="identity">{!workspace && <div className="brand-icon"><BrandLogo aria-hidden="true" /></div>}<h1>{workspace ? sections?.section === 'schedules' ? 'Schedules' : sections?.section === 'proposals' ? 'Proposals' : 'Threads' : 'ThreadDeck'}</h1></div>
    </header>

    {sections && !workspace && <WorkspaceTabs />}
    {sections?.section === 'proposals' ? <ProposalSidebar projects={projects} /> : sections?.section === 'schedules' ? <ScheduleSidebar projects={projects} /> : <><div className="overview">
      <div className="overview-counts">{[
        { kind: 'working', count: working, label: 'working', shortLabel: 'working' },
        { kind: 'attention', count: attention, label: 'need attention', shortLabel: 'attention' },
        { kind: 'projects', count: activeProjects, label: 'active projects', shortLabel: 'active' },
      ].map(({ kind, count, label, shortLabel }) => <span key={kind} className={`overview-pill overview-pill-${kind}`} data-count-state={!verified ? 'unknown' : count > 0 ? 'positive' : 'zero'}><strong>{verified ? count : '—'}</strong><span className="overview-label-full">{label}</span><span className="overview-label-short">{shortLabel}</span></span>)}</div>
      <div className="sidebar-actions">
        <TooltipHint label="Manage conversations and automatic cleanup"><Button variant="outline" size="icon" aria-label="Manage conversations and automatic cleanup" aria-pressed={managementOpen} onClick={() => setManagementOpen(!managementOpen)}><Archive aria-hidden="true" /></Button></TooltipHint>
        {workspace && <>{searchAction}
        {workspace.create && <TooltipHint label={<>Start a new thread / OpenCode session <KbdGroup><Kbd>Ctrl</Kbd>+<Kbd>N</Kbd></KbdGroup> / <KbdGroup><Kbd>⌘</Kbd><Kbd>N</Kbd></KbdGroup></>}><Button variant="outline" size="icon" className="chat-create-thread" aria-label="New thread / OpenCode session" aria-keyshortcuts="Control+N Meta+N" onClick={() => workspace.create?.()}><Plus aria-hidden="true" /></Button></TooltipHint>}
        {workspace.discover && <TooltipHint label={<>New channel / discover projects <KbdGroup><Kbd>Ctrl / ⌘</Kbd>+<Kbd>J</Kbd></KbdGroup></>}><Button variant="outline" size="icon" className="chat-discover-project" aria-label="New channel / discover projects" aria-keyshortcuts="Control+J Meta+J" onClick={workspace.discover}><FolderPlus aria-hidden="true" /></Button></TooltipHint>}
        </>}
      </div>
    </div>

    <main>
      <div className="toolbar">
        <SidebarSearch inputRef={search} query={query} setQuery={setQuery} placeholder="Search projects or sessions…" label="Search projects or sessions" hint="Filter projects or sessions" />
        {!workspace && searchAction}
        <div className="filter-toolbar">
        <FilterTabs filter={filter} setFilter={setFilter} />
        </div>
      </div>

      <ConnectionNotice visible={!verified && !loading} hasSnapshot={Boolean(snapshot?.lastSuccessAt)} />
      {cleanup.hidden.size > 0 && <button className="cleanup-summary" onClick={() => setManagementOpen(true)}>{cleanup.hidden.size} older {cleanup.hidden.size === 1 ? 'conversation hidden' : 'conversations hidden'} · Manage / Restore</button>}
      <div className="section-caption"><span>{grouping === 'project' ? 'PROJECTS' : 'STATES'} <span className="caption-count">{(grouping === 'project' ? shown.length : groups.length).toString().padStart(2, '0')}</span></span><ThreadOptions grouping={grouping} setGrouping={setGrouping} unreadCount={unread.size} markAllRead={markAllRead} allProjectsCollapsed={allProjectsCollapsed} toggleProjects={toggleProjects} projectControls={shown.length ? 'thread-projects' : ''} /></div>
      <div className="project-list" id="thread-projects" ref={results}>
        {grouping === 'state' && <StatePanels groups={groups} verified={verified} now={now} unread={unread} markRead={markRead} markUnread={markUnread} graphical={false} />}
        {grouping === 'project' && shown.map(project => {
          const isCollapsed = isProjectCollapsed(project)
          return <ProjectPanel key={project.id} project={project} rows={windows.get(project.id)!} verified={verified} now={now} unread={unread} markRead={markRead} markUnread={markUnread} markProjectRead={markProjectRead} collapsed={isCollapsed} toggle={() => setCollapsed(previous => ({ ...previous, [project.id]: !isCollapsed }))} />
        })}
        {shown.length === 0 && <div className="empty-state"><BrandLogo /><h2>{loading ? 'Finding your conversations…' : narrowed ? 'No matching sessions' : filter === 'active' && projects.length > 0 ? 'No active sessions' : 'No projects to show yet'}</h2><p>{loading ? 'Connecting to Kimaki and OpenCode on this machine.' : narrowed ? 'Try another search or switch back to all sessions.' : filter === 'active' && projects.length > 0 ? 'Idle sessions are hidden. Choose All sessions to see them.' : 'Your registered Kimaki projects will appear here.'}</p>{(narrowed || filter === 'active' && projects.length > 0) && <Button className="empty-state-action" onClick={() => { setQuery(''); setFilter('all') }}>{narrowed ? 'Clear filters' : 'Show all sessions'}</Button>}</div>}
      </div>
    </main></>}
    {!workspace && <footer className="user-panel-footer">{userPanel}</footer>}
  </div>{managementHost ? createPortal(management, managementHost) : !sections && management}{historyOpen && <ConversationSearch close={() => setHistoryOpen(false)} />}{pins.pinLimitReached && <PinLimitDialog close={pins.dismissPinLimit} />}</PinnedSessions.Provider></LaterSessions.Provider>
}

function DetachedThread({ snapshot, sessionId, transportError }: { snapshot: Snapshot | null; sessionId: string; transportError: boolean }) {
  useAppearance()
  const none = useMemo(() => new Set<string>(), [])
  useRetention(snapshot, sessionId, none, none, none, transportError, true)
  return <ChatWorkspace snapshot={snapshot} detachedSession={sessionId} transportError={transportError} />
}

function LiveDashboard({ snapshot, transportError }: { snapshot: Snapshot | null; transportError: boolean }) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => { const timer = setInterval(() => setNow(Date.now()), 1000); return () => clearInterval(timer) }, [])
  return <Dashboard snapshot={snapshot} transportError={transportError} now={now} />
}

export default function App() {
  const { snapshot, transportError } = useSnapshot()
  const detachedSession = window.threaddeckDesktop && new URLSearchParams(window.location.search).get('thread-window')
  return <ProfileProvider>{detachedSession ? <DetachedThread snapshot={snapshot} sessionId={detachedSession} transportError={transportError} /> : <ChatWorkspace snapshot={snapshot} transportError={transportError}><LiveDashboard snapshot={snapshot} transportError={transportError} /></ChatWorkspace>}</ProfileProvider>
}
