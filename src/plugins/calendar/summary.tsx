import { useState, type CSSProperties } from 'react'
import { Copy } from 'lucide-react'
import { dateInZone, type CalendarReport } from '../../../shared/calendar'
import { Button } from '../../components/ui/button'
import { TooltipProvider } from '../../components/ui/tooltip'
import { RepositoryCell } from './repository-cell'
import { SummaryEvidence, SummaryUsage } from './summary-sections'

const hours = (value: number) => `${Math.floor(Math.round(value * 60) / 60)}h ${Math.round(value * 60) % 60}m`

export function CalendarSummary({ report, project, selectProject, selectSession }: { report: CalendarReport | null; project: string; selectProject: (directory: string) => void; selectSession?: (id: string) => void }) {
  const [copied, setCopied] = useState('')
  const data = report?.data
  if (!data || !report) return <div className="calendar-summary"><h2>Activity report</h2><p>The summary will appear when a report is available.</p></div>
  const chosen = data.projects.find(p => p.directory === project), usage = chosen ? chosen.usage : data.usage
  const weekday = new Intl.DateTimeFormat(undefined, { timeZone: data.timezone, weekday: 'short' })
  const dayNumber = new Intl.DateTimeFormat(undefined, { timeZone: data.timezone, day: 'numeric' })
  const maxHours = Math.max(1, ...data.daily)
  const maxCommits = Math.max(1, ...(data.repositoryActivity || []).flatMap(p => p.days.map(day => day.commits)))
  return <TooltipProvider delayDuration={250}><div className="calendar-summary" aria-label="Activity report summary">
    <section><span className="calendar-kicker">ESTIMATED SESSION ACTIVITY</span><strong className="calendar-total">{hours(chosen?.hours ?? data.hours)}</strong><p>{chosen ? chosen.name : 'Parallel intervals counted once.'} Agent-session estimates, not human working hours.</p></section>
    <section><h2>Projects</h2>{data.projects.map(p => <button className="calendar-project-row" key={p.directory} aria-pressed={project === p.directory} onClick={() => selectProject(project === p.directory ? '' : p.directory)}><span><i style={{ background: p.color }} />{p.name}</span><strong>{hours(p.hours)}</strong></button>)}</section>
    <section><h2>Activity by day</h2><div className="calendar-bars">{data.dates.map((date, index) => <div className="calendar-bar" key={date} aria-label={`${dateInZone(data.timezone, date)}: ${hours(data.daily[index] || 0)}`} title={`${weekday.format(date)} · ${hours(data.daily[index] || 0)}`}><span>{(data.daily[index] || 0).toFixed(1)}h</span><i style={{ height: `${(data.daily[index] || 0) / maxHours * 60}px` }} /><span>{weekday.format(date)}</span></div>)}</div></section>
    <section><h2>Repository commits</h2><p className="sr-only">All retained repository commits by reporting date, including commits without a session link. Green intensity uses one scale across projects. A dash means Git evidence is unavailable.</p><div className="calendar-repo-grid" style={{ '--calendar-days': data.dates.length } as CSSProperties} role="table" aria-label="Repository commits by day"><div className="calendar-repo-row" role="row"><span role="columnheader" className="sr-only">Repository</span><span aria-hidden="true" />{data.dates.map(date => <span role="columnheader" key={date} aria-label={dateInZone(data.timezone, date)}>{dayNumber.format(date)}</span>)}</div>{data.projects.map(p => {
      const activity = data.repositoryActivity?.find(row => row.directory === p.directory)
      return <div className="calendar-repo-row" role="row" key={p.directory}><span className="calendar-repo-name" role="rowheader" title={p.directory}>{p.name}</span>{data.dates.map((date, index) => {
        const day = activity?.days[index]
        return <RepositoryCell key={date} name={p.name} date={date} timezone={data.timezone} day={day} maxCommits={maxCommits} />
      })}</div>
    })}</div></section>
    <SummaryUsage data={data} usage={usage} selectedProject={chosen?.name} />
    <SummaryEvidence data={data} selectSession={selectSession} />
    <section><Button variant="outline" onClick={async () => { try { const url = new URL(window.location.origin); url.searchParams.set('calendar-report', report.id); await navigator.clipboard.writeText(url.href); setCopied('Report link copied. Opens this exact local snapshot.') } catch { setCopied('Could not copy the report link.') } }}><Copy size={13} />Copy report link</Button><p role="status">{copied}</p></section>
  </div></TooltipProvider>
}
