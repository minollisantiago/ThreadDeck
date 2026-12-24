import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { createPortal } from 'react-dom'
import { CalendarRange, ChevronDown, ChevronLeft, ChevronRight, Copy, MessageSquare, RefreshCw, SlidersHorizontal, X } from 'lucide-react'
import working from '../../chat/voice-ui/hush-working.apng'
import still from '../../chat/voice-ui/hush-working.png'
import { calendarRequestSchema, currentWeek, dateInZone, shiftDate, type CalendarReport, type CalendarRequest, type CalendarSession } from '../../../shared/calendar'
import type { Session } from '../../../shared/model'
import { Button } from '../../components/ui/button'
import { TooltipProvider } from '../../components/ui/tooltip'
import type { PluginViewProps } from '../views'
import { useCalendar } from './use-calendar'
import { CalendarSummary } from './summary'
import { CalendarLoading } from './loading'
import { EventHoverCard } from './event-hover-card'
import { DiffStats, SessionChanges } from './diff-stats'
import './calendar.css'

// Choose the higher WCAG contrast against the actual project fill. Both
// stripe tones move away from the ink, so neither can reduce that contrast.
function eventColors(value: string) {
  const color = /^#[0-9a-f]{6}$/i.test(value) ? value : '#88c1f2'
  const linear = (start: number) => {
    const c = parseInt(color.slice(start, start + 2), 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  const luminance = 0.2126 * linear(1) + 0.7152 * linear(3) + 0.0722 * linear(5)
  const darkInk = (luminance + 0.05) ** 2 >= 0.0525
  return { '--project-color': color, '--event-ink': darkInk ? '#000' : '#fff', '--event-stripe': darkInk ? '#fff' : '#000' }
}

const selectionKey = 'threaddeck:plugin:calendar:selection'
const hours = (value: number) => `${Math.floor(Math.round(value * 60) / 60)}h ${Math.round(value * 60) % 60}m`
const compact = (value: number) => new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(value)
function initialRequest(timezone: string): CalendarRequest {
  try { const saved = calendarRequestSchema.safeParse(JSON.parse(sessionStorage.getItem(selectionKey) || 'null')); if (saved.success) return saved.data } catch { /* Optional navigation state. */ }
  return { ...currentWeek(timezone), timezone, projects: [] }
}
export function calendarConversation(session: CalendarSession, projects: PluginViewProps['projects']): Session | undefined {
  const known = projects.flatMap(p => p.sessions).find(s => s.id === session.id || session.thread && s.threadId === session.thread && s.guildId === session.guild)
  if (known) return known
  const candidates = projects.filter(p => p.directory === (session.projectDirectory || session.directory))
  if (candidates.length !== 1 || !session.thread || !/^\d{17,20}$/.test(session.thread)) return
  return { id: session.id, title: session.title, projectId: candidates[0].id, threadId: session.thread, guildId: /^\d{17,20}$/.test(session.guild) ? session.guild : null, status: 'idle', updatedAt: 0, agentCount: 0 }
}
type Block = CalendarReport['data']['blocks'][number]
function ActivityDetails({ session, block, report, projects, open, close }: { session: CalendarSession; block: Block; report: CalendarReport; projects: PluginViewProps['projects']; open: PluginViewProps['open']; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null), conversation = calendarConversation(session, projects)
  const clock = new Intl.DateTimeFormat(undefined, { timeZone: report.data.timezone, dateStyle: 'medium', timeStyle: 'short' })
  useLayoutEffect(() => {
    const previous = document.activeElement, panel = dialog.current
    panel?.showModal()
    return () => { panel?.close(); if (previous instanceof HTMLElement && previous.isConnected) previous.focus() }
  }, [])
  const discord = session.thread && /^\d{17,20}$/.test(session.thread) && /^\d{17,20}$/.test(session.guild) ? `https://discord.com/channels/${session.guild}/${session.thread}` : null
  return <dialog ref={dialog} className="calendar-details" aria-labelledby="calendar-detail-title" onCancel={event => { event.preventDefault(); close() }}>
    <header><div><span className="calendar-kicker">{session.project}</span><h2 id="calendar-detail-title">{session.title}</h2></div><Button variant="ghost" size="icon" aria-label="Close activity details" onClick={close}><X size={18} /></Button></header>
    <div className="calendar-detail-body"><p>{clock.format(block.start)} – {clock.format(block.end)}<br />{report.data.timezone} · {block.duration ? hours(block.duration / 60) : 'Duration unknown'}</p><div className="calendar-detail-facts"><span>{session.models.join(', ') || 'Model unavailable'}</span><span>{session.status}</span><span>{block.usage?.recorded ? `${compact(block.usage.total)} event tokens${block.usage.missing ? ' · partial' : ''}` : 'Event tokens unavailable'}</span></div>
      <SessionChanges session={session} />
      <h3>First recorded request</h3><p className="calendar-excerpt">{session.prompt}</p><h3>Recorded outcome</h3><p className="calendar-excerpt">{session.outcome}</p><h3>Confirmed commits</h3>{session.commits.length ? <ul className="calendar-detail-commits">{session.commits.map(commit => <li key={commit.hash}><strong>{commit.subject}</strong><code>{commit.hash.slice(0, 7)}</code><DiffStats stats={commit.stats || {}} /><pre>{commit.files.join('\n')}</pre></li>)}</ul> : <p>No linked commits. This does not imply unfinished work.</p>}{session.possible.length > 0 && <p>{session.possible.length} repository/time-only matches are possible, not confirmed.</p>}<details><summary>Source details</summary><p>{session.directory}<br />{session.id}<br />Collected {new Date(report.generatedAt).toLocaleString()}</p><p>Outcomes describe retained evidence at the reporting cutoff, not a current completion audit.</p></details></div>
    <footer>{conversation ? <Button onClick={() => { close(); open(conversation) }}><MessageSquare size={14} />Open thread</Button> : discord ? <a href={discord} target="_blank" rel="noreferrer">Open original Discord thread ↗</a> : <span>Conversation unavailable in the local inventory.</span>}<Button variant="outline" onClick={close}>Close</Button></footer></dialog>
}

const refreshLabels = {
  busy: ['Updating calendar…', 'Updating…'], ready: ['Calendar updated', 'Updated'],
  error: ['Update failed', 'Failed'], saved: ['Saved snapshot', 'Saved'], empty: ['No report yet', 'No report'],
}

function CalendarRefresh({ state, saved, status }: { state: ReturnType<typeof useCalendar>; saved: boolean; status: string }) {
  const busy = state.loading || state.refreshing
  const phase = busy ? 'busy' : state.error ? 'error' : saved ? 'saved' : state.report ? 'ready' : 'empty'
  const retry = phase === 'error' && !saved
  const [label, compact] = refreshLabels[phase]
  return <div className="calendar-refresh" data-state={phase} title={state.error || status}>
    <picture aria-hidden="true">
      {busy && <source media="(prefers-reduced-motion: no-preference)" srcSet={working} />}
      <img src={still} alt="" width="48" height="26" />
    </picture>
    {(phase === 'ready' || phase === 'error') && <svg className="calendar-monitor" aria-hidden="true" viewBox="0 0 21 13" shapeRendering="crispEdges">
      <path fill="currentColor" d={phase === 'ready' ? 'M4 6h3v2h2V6h2V4h2V2h3v3h-2v2h-2v2h-2v2H7V9H4Z' : 'M6 2h3v2h3V2h3v3h-2v3h2v3h-3V9H9v2H6V8h2V5H6Z'} />
    </svg>}
    <span aria-hidden="true">{label}</span><span aria-hidden="true">{compact}</span>
    <Button variant="ghost" aria-label={retry ? 'Retry' : 'Refresh calendar'} disabled={busy || saved} onClick={state.refresh}>
      {retry ? 'Retry' : <RefreshCw aria-hidden="true" size={14} />}
    </Button>
  </div>
}

export default function CalendarView({ projects, open, timezone, sidebarHost }: PluginViewProps) {
  const [request, setRequest] = useState(() => initialRequest(timezone))
  const [form, setForm] = useState(request), [formError, setFormError] = useState('')
  const [savedId, setSavedId] = useState(() => new URLSearchParams(window.location.search).get('calendar-report'))
  const state = useCalendar(request, savedId), report = state.report
  const [project, setProject] = useState(''), [selected, setSelected] = useState<Block | null>(null)
  const [now, setNow] = useState(Date.now)
  const scroll = useRef<HTMLDivElement>(null)
  const settings = useRef<HTMLDivElement>(null), settingsId = useId()
  const [settingsOpen, setSettingsOpen] = useState(false)
  useEffect(() => { const timer = setInterval(() => setNow(Date.now()), 60_000); return () => clearInterval(timer) }, [])
  useEffect(() => { try { sessionStorage.setItem(selectionKey, JSON.stringify(request)) } catch { /* Optional navigation state. */ } }, [request])
  useEffect(() => { setSelected(null); setProject('') }, [report?.id])
  useEffect(() => { if (savedId && report) setForm(report.request) }, [savedId, report?.id])
  useLayoutEffect(() => {
    const element = scroll.current
    if (!element || !report) return
    const key = `threaddeck:calendar-scroll:${report.request.from}:${report.request.to}`
    try { element.scrollTop = Number(sessionStorage.getItem(key) || 7 * 52) } catch { element.scrollTop = 7 * 52 }
    const remember = () => { try { sessionStorage.setItem(key, String(element.scrollTop)) } catch { /* Optional scroll state. */ } }
    element.addEventListener('scroll', remember)
    return () => element.removeEventListener('scroll', remember)
  }, [report?.id])
  function browse(value: CalendarRequest) {
    setRequest(value); setForm(value); setFormError(''); setSavedId(null)
    const url = new URL(window.location.href); url.searchParams.delete('calendar-report'); window.history.replaceState(null, '', url)
  }
  function apply(event: React.FormEvent) {
    event.preventDefault()
    const parsed = calendarRequestSchema.safeParse(form)
    if (!parsed.success) { setFormError(parsed.error.issues.map(issue => issue.message).join('; ')); return }
    browse(parsed.data)
    settings.current?.hidePopover()
  }
  const data = report?.data, displayZone = data?.timezone || request.timezone, today = dateInZone(displayZone, now)
  const sessions = new Map(data?.sessions.map(session => [session.id, session]) || [])
  const shown = data?.blocks.filter(block => !project || sessions.get(block.session)?.projectDirectory === project || sessions.get(block.session)?.directory === project) || []
  useLayoutEffect(() => {
    if (!scroll.current) return
    const observer = new ResizeObserver(entries => {
      for (const { target } of entries) {
        const content = target.firstElementChild as HTMLElement | null
        if (content) (target as HTMLElement).dataset.textFits = String(content.scrollHeight <= target.clientHeight - 10 && content.scrollWidth <= target.clientWidth - 10)
      }
    })
    scroll.current.querySelectorAll('.calendar-block').forEach(block => observer.observe(block))
    return () => observer.disconnect()
  }, [report, project])
  const activeSession = selected && sessions.get(selected.session)
  const dateLabel = (date: string) => new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', timeZone: 'UTC' }).format(new Date(`${date}T12:00:00Z`))
  const clock = new Intl.DateTimeFormat(undefined, { timeZone: displayZone, hour: '2-digit', minute: '2-digit' })
  const range = report?.request || request
  const showLoader = !report && !state.error && (state.loading || state.refreshing)
  const status = state.loading ? 'Loading calendar…' : state.refreshing ? 'Collecting activity… You can keep using conversations.' : report ? `${displayZone} · Updated ${new Date(report.generatedAt).toLocaleString()}${savedId ? ' · Saved snapshot' : ''}` : 'No cached report yet.'
  return <main className="chat-pane calendar-pane" aria-busy={state.loading || state.refreshing}>
    <header className="calendar-toolbar" aria-label="Calendar controls">
      <h1 className="calendar-title">Calendar</h1>
      <nav className="calendar-week-nav" aria-label="Calendar week"><Button variant="ghost" size="icon" aria-label="Previous week" onClick={() => browse({ ...range, from: shiftDate(range.from, -7), to: shiftDate(range.to, -7) })}><ChevronLeft aria-hidden="true" size={16} /></Button><Button className="calendar-range-trigger" variant="ghost" aria-label={`Choose dates, ${dateLabel(range.from)} – ${dateLabel(range.to)}`} popoverTarget={settingsId} aria-haspopup="dialog" aria-expanded={settingsOpen} aria-controls={settingsId}>{dateLabel(range.from)} – {dateLabel(range.to)}<span className="calendar-range-year">{range.from.slice(0, 4)}{range.to.slice(0, 4) !== range.from.slice(0, 4) ? `–${range.to.slice(0, 4)}` : ''}</span></Button><Button variant="ghost" size="icon" aria-label="Next week" onClick={() => browse({ ...range, from: shiftDate(range.from, 7), to: shiftDate(range.to, 7) })}><ChevronRight aria-hidden="true" size={16} /></Button><Button variant="outline" className="calendar-this-week" onClick={() => browse({ ...range, ...currentWeek(displayZone), timezone: displayZone })}>This week</Button></nav>
      <label className="calendar-project-filter"><span className="sr-only">Filter calendar project</span><select aria-label="Filter calendar project" value={project} onChange={event => setProject(event.target.value)}><option value="">All report projects</option>{data?.projects.map(p => <option key={p.directory} value={p.directory}>{p.name}</option>)}</select><ChevronDown aria-hidden="true" size={14} /></label>
      <div className="calendar-toolbar-actions">
        <CalendarRefresh state={state} saved={Boolean(savedId)} status={status} />
        <Button className="calendar-settings-trigger" variant="ghost" size="icon" aria-label="Dates and reporting timezone" title="Dates and reporting timezone" popoverTarget={settingsId} aria-haspopup="dialog" aria-expanded={settingsOpen} aria-controls={settingsId}><SlidersHorizontal aria-hidden="true" size={16} /></Button>
      </div>
    </header>
    <div ref={settings} id={settingsId} popover="auto" role="dialog" aria-labelledby={`${settingsId}-title`} className="calendar-range-picker" onToggle={event => { setSettingsOpen(event.newState === 'open'); if (event.newState === 'open') event.currentTarget.querySelector('input')?.focus({ preventScroll: true }) }}>
      <header><h2 id={`${settingsId}-title`}>Dates and reporting timezone</h2><Button variant="ghost" size="icon" aria-label="Close calendar settings" popoverTarget={settingsId} popoverTargetAction="hide"><X aria-hidden="true" size={16} /></Button></header>
      <form onSubmit={apply}><label>From<input type="date" required autoFocus value={form.from} aria-invalid={Boolean(formError)} aria-describedby="calendar-range-help calendar-range-error" onChange={event => setForm({ ...form, from: event.target.value })} /></label><label>To<input type="date" required value={form.to} aria-invalid={Boolean(formError)} aria-describedby="calendar-range-help calendar-range-error" onChange={event => setForm({ ...form, to: event.target.value })} /></label><label className="calendar-timezone-field">Reporting timezone<input required value={form.timezone} aria-invalid={Boolean(formError)} aria-describedby="calendar-range-help calendar-range-error" onChange={event => setForm({ ...form, timezone: event.target.value })} /></label><p id="calendar-range-help">1–7 inclusive calendar days. Default week: Sunday–Saturday.</p><p id="calendar-range-error" role={formError ? 'alert' : undefined}>{formError}</p><p className="calendar-report-status">{status}{savedId && ' · Use This week or choose dates to return to browsing.'}{savedId && ' Refresh is unavailable for saved snapshots.'}</p><Button variant="outline" type="submit">Show range</Button></form>
    </div>
    <span className="calendar-status sr-only" role="status">{!state.error && status}</span>
    {showLoader && <CalendarLoading from={range.from} to={range.to} collecting={state.refreshing} saved={Boolean(savedId)} />}
    {state.error && <div className="calendar-error" role="alert">{state.error} {report && 'Showing the last collected report.'}</div>}
    {data && report && <div className="calendar-body"><TooltipProvider delayDuration={250}><section className="calendar-schedule" aria-label="Recorded activity calendar"><div className="calendar-scroll" ref={scroll} tabIndex={0} aria-label="Scrollable activity timeline"><div className="calendar-grid" style={{ '--calendar-days': data.dates.length } as CSSProperties}><div className="calendar-time-heading" />{data.dates.map((date, index) => {
      const day = dateInZone(displayZone, date), weekday = new Intl.DateTimeFormat(undefined, { timeZone: displayZone, weekday: 'short' }).format(date)
      const activity = project ? `${new Set(shown.filter(block => block.day === index).map(block => block.session)).size} sessions` : hours(data.daily[index])
      return <div className="calendar-day-heading" data-today={day === today} key={day}><span>{weekday} {new Intl.DateTimeFormat(undefined, { timeZone: displayZone, day: 'numeric' }).format(date)}</span><small>{day === today ? 'Today' : day > today ? 'Upcoming' : activity}</small></div>
    })}<div className="calendar-hours">{Array.from({ length: 24 }, (_, hour) => <span key={hour}>{String(hour).padStart(2, '0')}:00</span>)}</div>{data.dates.map((date, day) => <div className="calendar-day-column" key={date} aria-label={dateInZone(displayZone, date)}>{shown.filter(block => block.day === day).map((block, index) => {
      const session = sessions.get(block.session)
      if (!session) return null
      return <EventHoverCard key={`${block.session}:${block.start}:${index}`} session={session} block={block} timezone={displayZone} disabled={Boolean(selected) || settingsOpen}><button className="calendar-block" data-unlinked={!session.commits.length} style={{ top: block.minute / 60 * 52, height: Math.max(28, block.duration) / 60 * 52, left: `calc(${block.lane / block.lanes * 100}% + 2px)`, width: `calc(${100 / block.lanes}% - 4px)`, ...eventColors(session.color) } as CSSProperties} aria-label={`${session.title}, ${clock.format(block.start)} to ${clock.format(block.end)}, ${session.project}`} onClick={() => setSelected(block)}><div className="calendar-block-content"><strong>{session.title}</strong><span>{clock.format(block.start)} · {session.project}</span>{block.duration > 90 && <small>{block.usage?.recorded ? `${compact(block.usage.total)} tokens` : 'Tokens unavailable'}</small>}</div></button></EventHoverCard>
    })}</div>)}</div></div>{shown.length === 0 && <p className="calendar-no-activity">No recorded activity in this selection. Check coverage before interpreting this as an empty period.</p>}</section></TooltipProvider>
      </div>}
    {!report && !showLoader && <div className="calendar-empty"><CalendarRange size={32} /><h2>No calendar report</h2><p>Refresh to collect activity for this range. Existing WeekTrace commands and scheduled reports remain unchanged.</p></div>}
    {selected && activeSession && report && <ActivityDetails session={activeSession} block={selected} report={report} projects={projects} open={open} close={() => setSelected(null)} />}
    {sidebarHost && createPortal(<CalendarSummary key={report?.id || 'empty'} report={report} project={project} selectProject={setProject} selectSession={id => setSelected(data?.blocks.find(block => block.session === id) || null)} />, sidebarHost)}
  </main>
}
