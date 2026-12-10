import { useId, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { X } from 'lucide-react'
import type { CalendarReport } from '../../../shared/calendar'
import { dateInZone } from '../../../shared/calendar'
import { Button } from '../../components/ui/button'
import { Tooltip, TooltipContent, TooltipTrigger } from '../../components/ui/tooltip'
import { DiffStats } from './diff-stats'

type Day = NonNullable<CalendarReport['data']['repositoryActivity']>[number]['days'][number]
function RepositoryInfo({ day }: { day?: Day }) {
  if (!day?.available) return <p className="calendar-event-evidence">Git evidence unavailable</p>
  return <><p className="calendar-repository-counts"><strong>{day.commits}</strong> commits · {day.files === undefined ? 'File statistics unavailable' : `${day.files} unique files`}</p><DiffStats stats={day.commits === 0 ? { added: 0, deleted: 0, binary: 0 } : day} available={!day.commits || day.missingStats !== day.commits} />{Boolean(day.missingStats) && <p className="calendar-diff-note">Line statistics unavailable for {day.missingStats} commits.</p>}</>
}
function RepositoryDialog({ title, day, close }: { title: string; day?: Day; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null), id = useId()
  useLayoutEffect(() => {
    const previous = document.activeElement, element = dialog.current
    element?.showModal()
    return () => { element?.close(); if (previous instanceof HTMLElement && previous.isConnected) previous.focus() }
  }, [])
  return <dialog ref={dialog} className="calendar-details calendar-repository-dialog" aria-labelledby={id} onCancel={event => { event.preventDefault(); close() }}><header><h2 id={id}>{title}</h2><Button variant="ghost" size="icon" aria-label="Close repository details" onClick={close}><X aria-hidden="true" size={18} /></Button></header><div className="calendar-detail-body"><RepositoryInfo day={day} /><p>All retained repository commits by local committer date, including commits without a session link. Line totals are textual diff lines, not necessarily code.</p></div></dialog>
}
export function RepositoryCell({ name, date, timezone, day, maxCommits }: { name: string; date: number; timezone: string; day?: Day; maxCommits: number }) {
  const [open, setOpen] = useState(false), [details, setDetails] = useState(false)
  const title = `${name} · ${new Intl.DateTimeFormat(undefined, { timeZone: timezone, weekday: 'short', month: 'short', day: 'numeric' }).format(date)}`
  const label = `${name} · ${dateInZone(timezone, date)} · ${day?.available ? `${day.commits} commits${day.files !== undefined ? ` · ${day.files} unique files` : ''}${day.added !== undefined && day.deleted !== undefined && (!day.commits || day.missingStats !== day.commits) ? ` · ${day.added} lines added · ${day.deleted} lines deleted` : ' · Line statistics unavailable'}${day.missingStats ? ' · partial statistics' : ''}` : 'Git evidence unavailable'}`
  return <span role="cell" aria-label={label}><Tooltip open={!details && open} onOpenChange={setOpen}><TooltipTrigger asChild><button className="calendar-repo-square" type="button" aria-label={label} onClick={() => { setOpen(false); setDetails(true) }} style={{ '--intensity': `${day?.available && day.commits ? 20 + 80 * day.commits / maxCommits : 0}%` } as CSSProperties}>{day?.available ? '' : '—'}</button></TooltipTrigger><TooltipContent className="calendar-event-hover calendar-repository-hover" side="right" align="start" sideOffset={10} collisionPadding={12} hideArrow><strong className="calendar-event-title">{title}</strong><RepositoryInfo day={day} /><p className="calendar-event-hint">All repository commits, including unlinked commits.<br />Click the cell or press Enter for details.</p></TooltipContent></Tooltip>{details && <RepositoryDialog title={title} day={day} close={() => setDetails(false)} />}</span>
}
