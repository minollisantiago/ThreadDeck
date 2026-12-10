import type { CalendarSession } from '../../../shared/calendar'

export type Diff = { added?: number; deleted?: number; binary?: number; missingStats?: number }
export function DiffStats({ stats, available = true }: { stats: Diff; available?: boolean }) {
  const known = available && stats.added !== undefined && stats.deleted !== undefined
  return <div className="calendar-diff-stats">
    {known ? <><span className="calendar-diff-added" aria-label={`${stats.added!.toLocaleString('en-US')} lines added`}>+{stats.added!.toLocaleString('en-US')}</span><span className="calendar-diff-deleted" aria-label={`${stats.deleted!.toLocaleString('en-US')} lines deleted`}>-{stats.deleted!.toLocaleString('en-US')}</span></> : <span className="calendar-diff-note">Line statistics unavailable</span>}
    {Boolean(stats.binary) && <span className="calendar-diff-note">{stats.binary} binary</span>}
    {known && Boolean(stats.missingStats) && <span className="calendar-diff-note">Partial</span>}
  </div>
}

export function commitStats(commits: CalendarSession['commits']) {
  const recorded = commits.filter(commit => commit.stats)
  return { added: recorded.reduce((n, c) => n + c.stats!.added, 0), deleted: recorded.reduce((n, c) => n + c.stats!.deleted, 0), binary: recorded.reduce((n, c) => n + c.stats!.binary, 0), missingStats: commits.length - recorded.length, available: recorded.length > 0 }
}

export function SessionChanges({ session }: { session: CalendarSession }) {
  if (session.status.startsWith('Git')) return <p className="calendar-event-evidence">Commit and file evidence unavailable</p>
  const stats = commitStats(session.commits), files = new Set(session.commits.flatMap(commit => commit.files)).size
  return <div className="calendar-session-changes"><span><strong>{session.commits.length}</strong> {session.commits.length === 1 ? 'commit' : 'commits'} · <strong>{files}</strong> {files === 1 ? 'file' : 'files'} changed</span>{session.commits.length > 0 && <DiffStats stats={stats} available={stats.available} />}</div>
}
