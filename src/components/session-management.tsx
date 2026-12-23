import { useContext, useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Archive, ArrowLeft } from 'lucide-react'
import { SidebarToggle } from '../chat/sidebar-toggle'
import { WorkspaceControls } from '../chat/navigation'
import type { Project, Session } from '../../shared/model'
import { cleanupSettingsSchema, type CleanupSettings } from '../lib/session-cleanup'
import { Button } from './ui/button'
import './session-management.css'
import type { useRetention } from '../hooks/use-retention'
import { RetentionPanel } from './retention-panel'
import { ManagementSelect } from './management-select'

export function SessionManagement({ projects, hidden, settings, setSettings, restore, open, close, error, shared }: {
  shared?: ReturnType<typeof useRetention>
  projects: Project[]; hidden: ReadonlySet<string>; settings: CleanupSettings; setSettings: (value: CleanupSettings) => void
  restore: (session: Session) => void; open?: (session: Session) => void; close: () => void; error: string
}) {
  const workspace = useContext(WorkspaceControls), search = useRef<HTMLInputElement>(null)
  const id = useId()
  const [query, setQuery] = useState(''), [projectId, setProjectId] = useState(''), [visibility, setVisibility] = useState('hidden'), [page, setPage] = useState(0)
  const [enabled, setEnabled] = useState(settings.enabled), [days, setDays] = useState(String(settings.days)), [invalid, setInvalid] = useState(false), [message, setMessage] = useState('')
  useLayoutEffect(() => {
    search.current?.focus({ preventScroll: true })
  }, [Boolean(shared?.view)])
  const legacy = !shared
  const matches = useMemo(() => {
    if (!legacy) return []
    const needle = query.trim().toLocaleLowerCase()
    return projects.filter(project => !projectId || project.id === projectId).flatMap(project => project.sessions.map(session => ({ project, session })))
      .filter(({ project, session }) => (visibility === 'all' || hidden.has(session.id)) && (!needle || `${project.name} ${session.title}`.toLocaleLowerCase().includes(needle)))
      .sort((a, b) => (b.session.activityAt ?? b.session.updatedAt) - (a.session.activityAt ?? a.session.updatedAt) || a.session.id.localeCompare(b.session.id))
  }, [legacy, projects, projectId, visibility, hidden, query])
  const currentPage = Math.min(page, Math.max(0, Math.ceil(matches.length / 50) - 1))
  return <main className="chat-pane schedule-pane session-management" aria-labelledby={`${id}-title`} onKeyDown={event => {
    if (event.key === 'Escape' && !event.defaultPrevented) close()
  }}>
    <header className="chat-pane-header">
      {!workspace?.sidebarOpen && workspace?.toggleSidebar && <SidebarToggle open={false} toggle={workspace.toggleSidebar} />}
      <div><span className="chat-channel-name"><span className="channel-hash">#</span>Threads</span><strong>Conversation manager</strong></div>
      <Button variant="outline" onClick={close}><ArrowLeft size={13} />Back to threads</Button>
    </header>
    <div className="chat-transcript schedule-document"><div className="schedule-page">
    <div className="schedule-kicker"><Archive size={14} />THREADS <span>{projects.length} {projects.length === 1 ? 'project' : 'projects'}</span></div>
    <h2 id={`${id}-title`}>Manage conversations</h2>
    {shared ? shared.view ? <RetentionPanel projects={projects} view={shared.view} update={shared.update} search={search} open={open} close={close} error={error} /> : <p role="status">{error || 'Loading retention settings…'}</p> : <><form onSubmit={event => {
      event.preventDefault()
      const parsed = cleanupSettingsSchema.safeParse({ enabled, days: days.trim() ? Number(days) : NaN })
      setInvalid(!parsed.success)
      if (parsed.success) { setSettings(parsed.data); setMessage('Cleanup settings saved.') }
    }}>
      <h3>Automatic cleanup</h3>
      <label className="cleanup-enabled"><input type="checkbox" checked={enabled} onChange={event => { setEnabled(event.target.checked); setMessage('') }} />Hide untouched conversations automatically</label>
      <label htmlFor={`${id}-days`}>Untouched for more than (days)</label>
      <div className="cleanup-days"><input id={`${id}-days`} type="number" min="1" max="36500" step="1" required value={days} aria-invalid={invalid} aria-describedby={`${id}-policy${invalid ? ` ${id}-error` : ''}`} onChange={event => { setDays(event.target.value); setInvalid(false); setMessage('') }} /><Button type="submit">Save policy</Button></div>
      {invalid && <p id={`${id}-error`} role="alert">Enter a whole number from 1 to 36,500 days.</p>}
      <p id={`${id}-policy`}>By default, ThreadDeck hides conversations untouched for more than 30 elapsed days. Pinned, Later, running, queued and pending work are protected. Unknown activity or unavailable safety checks pause hiding.</p>
      <p>Untouched means the latest session update or execution completion across the conversation and its child agents, or latest known completed response. Prompts, model work and renames count; listing, opening and marking read do not.</p>
      <p>Nothing is deleted or archived in OpenCode or Discord, and no disk space is reclaimed. Hidden conversations stay in search and here. Restore gives them a fresh policy interval; pin or mark Later to keep them visible indefinitely. Disabling cleanup stops new hides; use Restore for existing hidden conversations.</p>
      <p>These preferences apply to this browser / desktop profile. Cleanup runs while ThreadDeck is open, after successful activity and pending-work checks.</p>
      <p role="status">{error || message}</p>
    </form>
    <div className="management-filters">
      <input ref={search} aria-label="Search managed conversations" placeholder="Search title or project…" value={query} onChange={event => { setQuery(event.target.value); setPage(0) }} />
      <ManagementSelect aria-label="Project" value={projectId} onChange={event => { setProjectId(event.target.value); setPage(0) }}><option value="">All projects</option>{projects.map(project => <option key={project.id} value={project.id}>{project.name}</option>)}</ManagementSelect>
      <ManagementSelect aria-label="Conversation visibility" value={visibility} onChange={event => { setVisibility(event.target.value); setPage(0) }}><option value="hidden">Hidden conversations</option><option value="all">All conversations</option></ManagementSelect>
    </div>
    <p role="status">{matches.length} matching conversations · {hidden.size} hidden</p>
    <ul className="managed-conversations">{matches.slice(currentPage * 50, (currentPage + 1) * 50).map(({ project, session }) => <li key={session.id}>
      <div><strong>{session.title}</strong><small>{project.name} · {hidden.has(session.id) ? 'Hidden in ThreadDeck' : session.status} · Last work: {session.activityAt ? new Date(session.activityAt).toLocaleString() : 'Unknown'}</small></div>
      {hidden.has(session.id) && <Button variant="outline" aria-label={`Restore ${session.title}`} onClick={() => { restore(session); setMessage(`Restored ${session.title}.`) }}>Restore</Button>}
      {open && <Button variant="ghost" aria-label={`Open ${session.title}`} onClick={() => { if (hidden.has(session.id)) restore(session); open(session); close() }}>Open</Button>}
    </li>)}</ul>
    {!matches.length && <p>No matching conversations. Try All conversations or another search.</p>}
    {matches.length > 50 && <nav aria-label="Conversation pages"><Button variant="outline" disabled={!currentPage} onClick={() => setPage(currentPage - 1)}>Previous</Button><span>Page {currentPage + 1} of {Math.ceil(matches.length / 50)}</span><Button variant="outline" disabled={(currentPage + 1) * 50 >= matches.length} onClick={() => setPage(currentPage + 1)}>Next</Button></nav>}
    </>}
    </div></div>
  </main>
}
