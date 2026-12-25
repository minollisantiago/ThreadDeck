import type { CalendarReport } from '../../../shared/calendar'
import { GitCommitHorizontal } from 'lucide-react'
import type { CSSProperties } from 'react'

type Data = CalendarReport['data']
type Usage = NonNullable<Data['usage']>
const number = (value: number) => new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(value)

export function TokenBreakdown({ usage }: { usage?: Usage }) {
  const rows = [['Input', usage?.input], ['Output', usage?.output], ['Cache read', usage?.cache?.read], ['Cache write', usage?.cache?.write], ['Reasoning¹', usage?.reasoning]] as const
  return <details className="calendar-token-breakdown"><summary>Token usage breakdown</summary>{usage?.recorded ? <dl className="calendar-stat-list">{rows.map(([label, value]) => <div key={label}><dt>{label}</dt><dd title={value?.toLocaleString('en-US')}>{value === undefined ? 'Unavailable' : number(value)}</dd></div>)}</dl> : <p>No recorded token usage available.</p>}<p>¹ Reasoning is reported separately; not added to the total. {usage?.missing ? `${usage.missing} calls without usage. ` : ''}Totals cover recorded calls only; unavailable sources are excluded.</p></details>
}

export function Subagents({ data }: { data: Data }) {
  const cells = (usage?: Usage) => <><td>{usage?.subagentRuns?.toLocaleString() ?? '—'}</td><td>{usage?.delegated?.toLocaleString() ?? '—'}</td></>
  const active = data.projects.filter(p => p.usage?.subagentRuns || p.usage?.delegated)
  if (!active.length && data.usage?.delegated === undefined && data.usage?.subagentRuns === undefined) return <p>Subagent data unavailable.</p>
  return <table className="calendar-subagents" aria-label="Subagent activity by project">
    <thead><tr><th>Project</th><th>Runs</th><th>Model calls</th></tr></thead>
    <tbody>{active.map(p => <tr key={p.directory}><th scope="row"><span className="calendar-project-name"><i style={{ background: p.color }} />{p.name}</span></th>{cells(p.usage)}</tr>)}</tbody>
    <tfoot><tr><th scope="row">Total</th>{cells(data.usage)}</tr></tfoot>
  </table>
}

export function BranchTree({ data }: { data: Data }) {
  const groups = new Map<string, NonNullable<Data['branches']>>()
  for (const branch of data.branches ?? []) {
    if (!groups.has(branch.project)) groups.set(branch.project, [])
    groups.get(branch.project)!.push(branch)
  }
  return <>
    {groups.size ? <ul className="calendar-tree">{Array.from(groups, ([project, branches]) =>
      <li key={project} style={{ '--tree-color': data.projects.find(p => p.name === project)?.color ?? 'var(--accent)' } as CSSProperties}>
        <span className="calendar-project-name"><i />{project}</span>
        <ul>{branches.map(branch => <li key={branch.name}>
          <span title={branch.name}>{branch.name}</span>
          <GitCommitHorizontal size={15} aria-hidden /><span>{branch.commits}<span className="sr-only"> commits</span></span>
        </li>)}</ul>
      </li>)}</ul> : <p>{data.branches ? 'No recorded branches.' : 'Historical branch evidence unavailable.'}</p>}
    {Boolean(data.unattributedBranchCommits) && <p>{data.unattributedBranchCommits} linked {data.unattributedBranchCommits === 1 ? 'commit has' : 'commits have'} no confirmed historical branch. Counts are partial.</p>}
  </>
}

export function SummaryEvidence({ data, selectSession }: { data: Data; selectSession?: (id: string) => void }) {
  const noLinked = data.sessions.filter(s => !s.commits.length)
  const completed = noLinked.filter(s => !/^(Active|No final|Git)/.test(s.status))
  const sessionButton = (id: string, text: string) => <button className="calendar-summary-link" key={id} disabled={!selectSession || !data.blocks.some(block => block.session === id)} onClick={() => selectSession?.(id)}>{text}</button>
  return <>
    <section><p>Session time estimates agent activity, not human work. Overlaps count once. Filters change the timeline and top totals; the ribbons cover all projects.</p>
      <p>Commits include unlinked repository activity. Branch counts require recorded Git branch and hash evidence. A dash means data is unavailable.</p>
      <p>Runs count distinct subagent sessions with model activity in this range. Recorded delegated calls count once in parent token totals, including cached context.</p></section>
    <section><h2>No linked commits · {completed.length} with final responses</h2><p>Research and planning can succeed without commits. Striped grid blocks indicate evidence, not failure.</p><div className="calendar-summary-session-list">{completed.map(s => sessionButton(s.id, s.title))}</div>{noLinked.length > completed.length && <p>{noLinked.length - completed.length} other sessions: active status, unavailable Git, or no recorded final response. Inspect their blocks.</p>}</section>
    <section><h2>Activity report</h2>{data.summary.lines.map((line, index) => <p key={index}>{line}</p>)}</section>
    {data.summary.followups.length > 0 && <section><h2>Evidence-based follow-ups</h2>{data.summary.followups.map(followup => sessionButton(followup.id, followup.text))}</section>}
    <section><details><summary>Coverage and timing</summary><p>Split at gaps longer than 30 minutes; clipped to the selected local calendar dates and split visually at midnight. Today includes only activity collected so far. Minimum block height never adds time. Isolated events have unknown duration.</p><p>{data.method}</p>{data.inventory?.map((p, index) => <p key={index}>{p.project}: {p.sessions} retained sessions examined; {p.excludedSubagents === undefined ? 'unknown number of' : p.excludedSubagents} represented subagents excluded.</p>)}{data.notes.map((note, index) => <p key={index}>{note}</p>)}{data.possibleCommits !== undefined && <p>{data.possibleCommits} Git commits in the selected range without a confirmed session link. Possible matches shown in details.</p>}{Boolean(data.usage?.missing) && <p>Token coverage: {data.usage!.missing} model calls have no recorded usage; token totals are incomplete.</p>}</details></section>
  </>
}
