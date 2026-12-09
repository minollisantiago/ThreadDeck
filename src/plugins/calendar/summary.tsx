import { useState, type CSSProperties } from 'react'
import { Copy } from 'lucide-react'
import { dateInZone, type CalendarReport } from '../../../shared/calendar'
import { Button } from '../../components/ui/button'

const hours = (value: number) => `${Math.floor(Math.round(value * 60) / 60)}h ${Math.round(value * 60) % 60}m`
const compact = (value: number) => new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(value)

export function CalendarSummary({ report, project, selectProject }: { report: CalendarReport | null; project: string; selectProject: (directory: string) => void }) {
  const [copied, setCopied] = useState('')
  const data = report?.data
  if (!data || !report) return <div className="calendar-summary"><h2>Activity report</h2><p>The summary will appear when a report is available.</p></div>
  const chosen = data.projects.find(p => p.directory === project), usage = chosen?.usage || data.usage
  const weekday = new Intl.DateTimeFormat(undefined, { timeZone: data.timezone, weekday: 'short' })
  const dayNumber = new Intl.DateTimeFormat(undefined, { timeZone: data.timezone, day: 'numeric' })
  const maxHours = Math.max(1, ...data.daily)
  const maxCommits = Math.max(1, ...(data.repositoryActivity || []).flatMap(p => p.days.map(day => day.commits)))
  return <div className="calendar-summary" aria-label="Activity report summary">
    <section><span className="calendar-kicker">ESTIMATED SESSION ACTIVITY</span><strong className="calendar-total">{hours(chosen?.hours ?? data.hours)}</strong><p>{chosen ? chosen.name : 'Parallel intervals counted once.'} Agent-session estimates, not human working hours.</p></section>
    <section><h2>Projects</h2>{data.projects.map(p => <button className="calendar-project-row" key={p.directory} aria-pressed={project === p.directory} onClick={() => selectProject(project === p.directory ? '' : p.directory)}><span><i style={{ background: p.color }} />{p.name}</span><strong>{hours(p.hours)}</strong></button>)}</section>
    <section><h2>Activity by day</h2><div className="calendar-bars">{data.dates.map((date, index) => <div className="calendar-bar" key={date} aria-label={`${dateInZone(data.timezone, date)}: ${hours(data.daily[index] || 0)}`} title={`${weekday.format(date)} · ${hours(data.daily[index] || 0)}`}><span>{(data.daily[index] || 0).toFixed(1)}h</span><i style={{ height: `${(data.daily[index] || 0) / maxHours * 60}px` }} /><span>{weekday.format(date)}</span></div>)}</div></section>
    <section><h2>Repository commits</h2><p className="sr-only">All retained repository commits by reporting date, including commits without a session link. Green intensity uses one scale across projects. A dash means Git evidence is unavailable.</p><div className="calendar-repo-grid" style={{ '--calendar-days': data.dates.length } as CSSProperties} role="table" aria-label="Repository commits by day"><div className="calendar-repo-row" role="row"><span role="columnheader" className="sr-only">Repository</span><span aria-hidden="true" />{data.dates.map(date => <span role="columnheader" key={date} aria-label={dateInZone(data.timezone, date)}>{dayNumber.format(date)}</span>)}</div>{data.projects.map(p => {
      const activity = data.repositoryActivity?.find(row => row.directory === p.directory)
      return <div className="calendar-repo-row" role="row" key={p.directory}><span className="calendar-repo-name" role="rowheader" title={p.directory}>{p.name}</span>{data.dates.map((date, index) => {
        const day = activity?.days[index]
        const label = `${p.name} · ${dateInZone(data.timezone, date)} · ${day?.available ? `${day.commits} commits` : 'Git evidence unavailable'}`
        return <span className="calendar-repo-square" role="cell" key={date} title={label} aria-label={label} style={{ '--intensity': `${day?.available && day.commits ? 20 + 80 * day.commits / maxCommits : 0}%` } as CSSProperties}>{day?.available ? '' : '—'}</span>
      })}</div>
    })}</div></section>
    <section><h2>Recorded tokens</h2><strong>{usage?.recorded ? compact(usage.total) : 'Unavailable'}</strong><p>{usage?.missing ? 'Partial recorded usage. Some calls have no token counts.' : 'Provider-reported model-call usage, including repeated context.'}</p></section>
    <section><h2>Report notes</h2>{data.summary.lines.map((line, index) => <p key={index}>{line}</p>)}<p>Striped events have no linked commits. This does not imply unfinished work.</p></section>
    <section><details><summary>Coverage and method</summary>{data.notes.map((note, index) => <p key={index}>{note}</p>)}<p>{data.method}</p></details></section>
    <section><Button variant="outline" onClick={async () => { try { const url = new URL(window.location.origin); url.searchParams.set('calendar-report', report.id); await navigator.clipboard.writeText(url.href); setCopied('Report link copied. Opens this exact local snapshot.') } catch { setCopied('Could not copy the report link.') } }}><Copy size={13} />Copy report link</Button><p role="status">{copied}</p></section>
  </div>
}
