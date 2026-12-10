import type { CalendarReport } from '../../../shared/calendar'
import { dateInZone } from '../../../shared/calendar'

type Data = CalendarReport['data']
type Usage = NonNullable<Data['usage']>
const number = (value: number) => new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(value)
const tokens = (usage?: Usage) => usage?.recorded ? `${number(usage.total)} tokens${usage.missing ? ' · partial' : ''}` : 'Unavailable'
const delegated = (usage?: Usage) => usage?.recorded && usage.delegated !== undefined ? `${usage.delegated.toLocaleString('en-US')} calls` : 'Unavailable'

export function TokenBreakdown({ usage }: { usage?: Usage }) {
  const rows = [['Input', usage?.input], ['Output', usage?.output], ['Cache read', usage?.cache?.read], ['Cache write', usage?.cache?.write], ['Reasoning¹', usage?.reasoning]] as const
  return <details className="calendar-token-breakdown"><summary>Token usage breakdown</summary>{usage?.recorded ? <dl className="calendar-stat-list">{rows.map(([label, value]) => <div key={label}><dt>{label}</dt><dd title={value?.toLocaleString('en-US')}>{value === undefined ? 'Unavailable' : number(value)}</dd></div>)}</dl> : <p>No recorded token usage available.</p>}<p>¹ Reasoning is reported separately; not added to the total. {usage?.missing ? `${usage.missing} calls without usage. ` : ''}Totals cover recorded calls only; unavailable sources are excluded.</p></details>
}

export function SummaryUsage({ data, usage, selectedProject }: { data: Data; usage?: Usage; selectedProject?: string }) {
  const weekday = new Intl.DateTimeFormat(undefined, { weekday: 'short', timeZone: data.timezone })
  const max = Math.max(1, ...(data.dailyUsage || []).map(day => day.recorded ? day.total : 0))
  return <>
    <section aria-label="Token usage"><h2>Token usage</h2><strong className="calendar-total calendar-token-total" title={usage?.recorded ? `${usage.total.toLocaleString('en-US')} recorded tokens` : undefined}>{tokens(usage)}</strong><p>Recorded usage, including cached context.{selectedProject && ` Total: ${selectedProject}. Project rows and daily charts cover the full report.`}</p>{data.projects.map(p => <div className="calendar-project-row calendar-stat-row" key={p.directory}><span><i style={{ background: p.color }} />{p.name}</span><strong title={p.usage?.recorded ? p.usage.total.toLocaleString('en-US') : undefined}>{p.usage?.recorded ? number(p.usage.total) : 'Unavailable'}</strong></div>)}<TokenBreakdown usage={usage} /></section>
    <section><h2>Tokens by day</h2><div className="calendar-bars calendar-token-bars">{data.dates.map((date, index) => {
      const value = data.dailyUsage?.[index], label = `${dateInZone(data.timezone, date)} · ${tokens(value)}`
      return <div className="calendar-bar" key={date} title={label} aria-label={label}><span>{value?.recorded ? number(value.total) : '—'}</span><i style={{ height: `${(value?.recorded ? value.total : 0) / max * 60}px` }} /><span>{weekday.format(date)}</span></div>
    })}</div><p>Full report · unavailable days are shown as —, not zero.</p></section>
    <section><h2>Delegated calls</h2><strong className="calendar-total">{delegated(usage)}</strong>{data.projects.map(p => <div className="calendar-project-row calendar-stat-row" key={p.directory}><span>{p.name}</span><strong>{delegated(p.usage)}</strong></div>)}<p>Recorded subagent model calls, included once in parent token totals without adding activity hours. Calls outside parent blocks remain in session and summary totals.</p></section>
  </>
}

export function SummaryEvidence({ data, selectSession }: { data: Data; selectSession?: (id: string) => void }) {
  const noLinked = data.sessions.filter(s => !s.commits.length)
  const completed = noLinked.filter(s => !/^(Active|No final|Git)/.test(s.status))
  const branchProjects = new Set(data.branches?.map(branch => branch.project))
  const sessionButton = (id: string, text: string) => <button className="calendar-summary-link" key={id} disabled={!selectSession || !data.blocks.some(block => block.session === id)} onClick={() => selectSession?.(id)}>{text}</button>
  return <>
    <section><h2>Branches worked on</h2>{data.branches?.length ? <><dl className="calendar-stat-list">{data.branches.map(branch => <div key={`${branch.project}:${branch.name}`}><dt title={`${branch.project} · ${branch.name}`}>{branchProjects.size > 1 ? `${branch.project} · ${branch.name}` : branch.name}</dt><dd>{branch.commits} {branch.commits === 1 ? 'commit' : 'commits'}</dd></div>)}</dl><p>Commit counts use recorded Git branch/hash evidence, not current branch containment.</p></> : <p>Historical branch evidence unavailable.</p>}{Boolean(data.unattributedBranchCommits) && <p>{data.unattributedBranchCommits} linked {data.unattributedBranchCommits === 1 ? 'commit has' : 'commits have'} no confirmed historical branch. Counts are partial.</p>}</section>
    <section><h2>No linked commits · {completed.length} with final responses</h2><p>Research and planning can succeed without commits. Striped grid blocks indicate evidence, not failure.</p><div className="calendar-summary-session-list">{completed.map(s => sessionButton(s.id, s.title))}</div>{noLinked.length > completed.length && <p>{noLinked.length - completed.length} other sessions: active status, unavailable Git, or no recorded final response. Inspect their blocks.</p>}</section>
    <section><h2>Activity report</h2>{data.summary.lines.map((line, index) => <p key={index}>{line}</p>)}</section>
    {data.summary.followups.length > 0 && <section><h2>Evidence-based follow-ups</h2>{data.summary.followups.map(followup => sessionButton(followup.id, followup.text))}</section>}
    <section><details><summary>Coverage and timing</summary><p>Split at gaps longer than 30 minutes; clipped to the selected local calendar dates and split visually at midnight. Today includes only activity collected so far. Minimum block height never adds time. Isolated events have unknown duration.</p><p>{data.method}</p>{data.inventory?.map((p, index) => <p key={index}>{p.project}: {p.sessions} retained sessions examined; {p.excludedSubagents === undefined ? 'unknown number of' : p.excludedSubagents} represented subagents excluded.</p>)}{data.notes.map((note, index) => <p key={index}>{note}</p>)}{data.possibleCommits !== undefined && <p>{data.possibleCommits} Git commits in the selected range without a confirmed session link. Possible matches shown in details.</p>}{Boolean(data.usage?.missing) && <p>Token coverage: {data.usage!.missing} model calls have no recorded usage; token totals are incomplete.</p>}</details></section>
  </>
}
