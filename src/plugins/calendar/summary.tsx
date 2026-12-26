import { useState, type CSSProperties, type ReactNode } from 'react'
import { ChartNoAxesColumn, ChevronRight, Clock3, Copy, GitBranch, GitCommitHorizontal, Info, Layers, Network, type LucideIcon } from 'lucide-react'
import { currentWeek, dateInZone, type CalendarReport } from '../../../shared/calendar'
import { Button } from '../../components/ui/button'
import { TooltipProvider } from '../../components/ui/tooltip'
import { RepositoryCell } from './repository-cell'
import { BranchTree, Subagents, SummaryEvidence, TokenBreakdown } from './summary-sections'
import './summary.css'

type Data = CalendarReport['data']
type Project = Data['projects'][number]
type Filter = { project: string; selectProject: (directory: string) => void }
const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 })
const tokens = (usage?: Data['usage']) => usage?.recorded ? usage.total : undefined
function duration(hours: number) {
  const minutes = Math.round(hours * 60)
  return minutes < 60 ? `${minutes}m` : `${Math.floor(minutes / 60)}h ${String(minutes % 60).padStart(2, '0')}m`
}

function Ribbon({ icon: Icon, label, value, color, expanded = false, children }: {
  icon: LucideIcon; label: string; value: ReactNode; color: string; expanded?: boolean; children: ReactNode
}) {
  return <details className="calendar-ribbon" open={expanded} style={{ '--ribbon-color': color } as CSSProperties}>
    <summary><Icon size={15} aria-hidden />{label}<span>{value}</span><ChevronRight size={14} aria-hidden /></summary>
    <div className="calendar-ribbon-body">{children}</div>
  </details>
}

function Breakdown({ data, project, selectProject, metric, today }: Filter & { data: Data; metric: 'hours' | 'tokens'; today: string }) {
  const time = metric === 'hours'
  const format = (value?: number) => value === undefined ? '—' : time ? duration(value) : compact.format(value)
  const daily = data.dates.map((_, i) => time ? data.daily[i] : tokens(data.dailyUsage?.[i]))
  const maxDay = Math.max(0, ...daily.map(n => n ?? 0))
  const weekday = new Intl.DateTimeFormat(undefined, { timeZone: data.timezone, weekday: 'short' })
  const rows = data.projects.map(p => ({ p, value: time ? p.hours : tokens(p.usage) })).sort((a, b) => (b.value ?? -1) - (a.value ?? -1))
  const maxProject = rows[0]?.value || 1
  return <>
    <div className={`calendar-bars ${time ? '' : 'calendar-token-bars'}`} role="group" aria-label={time ? 'Activity by day' : 'Tokens by day'}>
      {data.dates.map((date, i) => {
        const day = dateInZone(data.timezone, date), value = daily[i]
        const label = `${day} · ${day > today ? 'Upcoming' : value === undefined ? 'Unavailable' : time ? duration(value) : `${value.toLocaleString()} tokens`}`
        return <div className="calendar-bar" key={date} data-today={day === today} role="img" title={label} aria-label={label}>
          {value === undefined && day <= today ? '—' : <i style={{ height: value && maxDay ? `${value / maxDay * 63}px` : '2px' }} data-empty={!value} />}
          <span>{weekday.format(date)}</span>
        </div>
      })}
    </div>
    {rows.length > 0 && <h3 className="calendar-project-heading">By project</h3>}
    {rows.map(({ p, value }) => <button key={p.directory} className="calendar-project-row" aria-pressed={project === p.directory}
      title={`${p.directory} · ${!time && value !== undefined ? `${value.toLocaleString()} tokens` : format(value)}`}
      onClick={() => selectProject(project === p.directory ? '' : p.directory)}>
      <span className="calendar-project-name"><i style={{ background: p.color }} />{p.name}</span>
      <span className="calendar-track">{value ? <i style={{ background: p.color, width: `${100 * value / maxProject}%` }} /> : null}</span>
      <span>{format(value)}</span>
    </button>)}
  </>
}

function repositoryRows(data: Data) {
  const activity = new Map(data.repositoryActivity?.map(row => [row.directory, row.days]))
  return data.projects.map(p => {
    const days = data.dates.map((_, i) => activity.get(p.directory)?.[i])
    const known = days.filter(day => day?.available)
    const total = known.length ? known.reduce((n, day) => n + day!.commits, 0) : undefined
    return { p, days, total, partial: known.length < days.length }
  })
}
function commitCount(rows: ReturnType<typeof repositoryRows>) {
  if (!rows.some(row => row.total !== undefined)) return '—'
  return rows.reduce((n, row) => n + (row.total ?? 0), 0).toLocaleString()
}

function CommitMap({ data, rows, today }: { data: Data; rows: ReturnType<typeof repositoryRows>; today: string }) {
  const dayNumber = new Intl.DateTimeFormat(undefined, { timeZone: data.timezone, day: 'numeric' })
  const maxCommits = Math.max(1, ...rows.flatMap(r => r.days.map(day => day?.available ? day.commits : 0)))
  const visible = rows.filter(row => row.total || row.partial)
  if (!visible.length) return <p>{rows.length ? 'No commits in this range.' : 'Git evidence unavailable.'}</p>
  return <div className="calendar-repo-grid" style={{ '--calendar-days': data.dates.length } as CSSProperties} role="table" aria-label="Repository commits by day">
    <div className="calendar-repo-row" role="row">
      <span role="columnheader" aria-label="Repository" />
      {data.dates.map(date => <span role="columnheader" key={date} data-today={dateInZone(data.timezone, date) === today} aria-label={dateInZone(data.timezone, date)}>{dayNumber.format(date)}</span>)}
      <span role="columnheader" aria-label="Total" />
    </div>
    {visible.map(({ p, days, total }) => <div className="calendar-repo-row" role="row" key={p.directory}>
      <span className="calendar-repo-name" role="rowheader" title={p.directory}>{p.name}</span>
      {data.dates.map((date, i) => <RepositoryCell key={date} name={p.name} date={date} timezone={data.timezone} day={days[i]} maxCommits={maxCommits} />)}
      <span role="cell">{total ?? '—'}</span>
    </div>)}
  </div>
}

function OverviewHeader({ data, chosen, commits, partial }: { data: Data; chosen?: Project; commits: string; partial: boolean }) {
  const week = currentWeek(data.timezone), usage = chosen ? chosen.usage : data.usage
  const range = new Intl.DateTimeFormat(undefined, { timeZone: data.timezone, month: 'short', day: 'numeric' })
  const thisWeek = dateInZone(data.timezone, data.dates[0]) === week.from && data.dates.length === 7
  return <>
    <div className="calendar-overview-title"><ChartNoAxesColumn size={17} aria-hidden />
      <h2>{chosen?.name || (thisWeek ? 'This week' : 'Overview')}</h2>
      <span>{range.formatRange(data.dates[0], data.dates.at(-1)!)}</span>
    </div>
    <dl className="calendar-totals">
      <div><dt>Session time</dt><dd>{duration(chosen?.hours ?? data.hours)}</dd></div>
      <div><dt>Commits {partial && commits !== '—' && <small>Partial</small>}</dt><dd>{commits}</dd></div>
      <div><dt>Tokens {Boolean(usage?.missing) && <small>Partial</small>}</dt><dd title={usage?.recorded ? `${usage.total.toLocaleString()} recorded tokens` : undefined}>{usage?.recorded ? compact.format(usage.total) : '—'}</dd></div>
    </dl>
  </>
}

export function CalendarSummary({ report, project, selectProject, selectSession }: Filter & { report: CalendarReport | null; selectSession?: (id: string) => void }) {
  const [copied, setCopied] = useState('')
  if (!report) return <div className="calendar-summary"><div className="calendar-overview-title"><h2>Activity report</h2></div><p>The summary will appear when a report is available.</p></div>
  const { data } = report, today = dateInZone(data.timezone)
  const chosen = data.projects.find(p => p.directory === project)
  const rows = repositoryRows(data), selected = chosen ? rows.filter(row => row.p === chosen) : rows
  const { subagentRuns, delegated } = data.usage ?? {}
  const breakdown = { data, project, selectProject, today }
  return <TooltipProvider delayDuration={250}><div className="calendar-summary" aria-label="Activity report summary">
    <OverviewHeader data={data} chosen={chosen} commits={commitCount(selected)} partial={selected.some(r => r.partial)} />
    <div className="calendar-ribbons">
      {chosen && <button className="calendar-summary-link" onClick={() => selectProject('')}>Show all projects</button>}
      <Ribbon label="Session time" icon={Clock3} value={duration(data.hours)} color="var(--accent)" expanded>
        <Breakdown {...breakdown} metric="hours" />
      </Ribbon>
      <Ribbon label="Commits" icon={GitCommitHorizontal} value={commitCount(rows)} color="var(--working)" expanded>
        <CommitMap data={data} rows={rows} today={today} />
      </Ribbon>
      <Ribbon label="Tokens" icon={Layers} value={data.usage?.recorded ? compact.format(data.usage.total) : '—'} color="#b1a7f2">
        <Breakdown {...breakdown} metric="tokens" />
        <TokenBreakdown usage={chosen ? chosen.usage : data.usage} />
      </Ribbon>
      <Ribbon label="Subagents" icon={Network} value={subagentRuns !== undefined ? `${subagentRuns} ${subagentRuns === 1 ? 'run' : 'runs'}` : delegated !== undefined ? `${delegated} calls` : '—'} color="#88c1f2">
        <Subagents data={data} />
      </Ribbon>
      <Ribbon label="Branches" icon={GitBranch} value={data.branches?.length ?? '—'} color="#91eff8">
        <BranchTree data={data} />
      </Ribbon>
      <details className="calendar-report-details">
        <summary><Info size={15} aria-hidden />Report details</summary>
        <SummaryEvidence data={data} selectSession={selectSession} />
        <Button variant="outline" onClick={async () => {
          try {
            const url = new URL(window.location.origin)
            url.searchParams.set('calendar-report', report.id)
            await navigator.clipboard.writeText(url.href)
            setCopied('Report link copied. Opens this exact local snapshot.')
          } catch { setCopied('Could not copy the report link.') }
        }}><Copy size={13} />Copy report link</Button><p role="status">{copied}</p>
      </details>
    </div>
  </div></TooltipProvider>
}
