import { useEffect, useState, type CSSProperties, type ReactElement } from 'react'
import type { CalendarReport, CalendarSession } from '../../../shared/calendar'
import { Tooltip, TooltipContent, TooltipTrigger } from '../../components/ui/tooltip'
import { SessionChanges } from './diff-stats'

type Block = CalendarReport['data']['blocks'][number]
const compact = (value: number) => new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(value)
type EventInfo = { session: CalendarSession; block: Block; timezone: string }

export function EventHoverCard({ session, block, timezone, disabled, children }: EventInfo & { disabled: boolean; children: ReactElement }) {
  const [open, setOpen] = useState(false)
  useEffect(() => { if (disabled) setOpen(false) }, [disabled])
  return <Tooltip open={!disabled && open} onOpenChange={value => setOpen(!disabled && value)}>
    <TooltipTrigger asChild>{children}</TooltipTrigger>
    <TooltipContent className="calendar-event-hover" side="right" align="start" sideOffset={10} collisionPadding={12} hideArrow>
      <EventPreview session={session} block={block} timezone={timezone} />
    </TooltipContent>
  </Tooltip>
}

// Only mounted for the open card, not once per event in a dense week.
function EventPreview({ session, block, timezone }: EventInfo) {
  const clock = new Intl.DateTimeFormat(undefined, { timeZone: timezone, hour: '2-digit', minute: '2-digit' })
  const date = new Intl.DateTimeFormat(undefined, { timeZone: timezone, month: 'short', day: 'numeric' })
  const minutes = Math.round(block.duration)
  const duration = block.start === block.end ? 'Duration unknown' : `${Math.floor(minutes / 60)}h ${minutes % 60}m estimated activity`
  return <div className="calendar-event-preview" style={{ '--project-color': session.color } as CSSProperties}>
        <div className="calendar-event-project"><i aria-hidden="true" />{session.project}</div>
        <strong className="calendar-event-title">{session.title}</strong>
        <p className="calendar-event-time">{date.format(block.start)} · {clock.format(block.start)} – {clock.format(block.end)}<br />{timezone} · {duration}</p>
        <div className="calendar-event-metrics"><span>{session.models.join(', ') || 'Model unavailable'}</span><span>{block.usage?.recorded ? `${compact(block.usage.total)} event tokens${block.usage.missing ? ' · partial' : ''}` : 'Event tokens unavailable'}</span></div>
        <SessionChanges session={session} />
        <p className="calendar-event-evidence">{session.status}{session.possible.length > 0 && ` · ${session.possible.length} possible repository/time matches (not confirmed)`}</p>
        {session.prompt && <div className="calendar-event-excerpt"><span>First recorded request</span><p>{session.prompt}</p></div>}
        {session.outcome && <div className="calendar-event-excerpt"><span>Recorded outcome</span><p>{session.outcome}</p></div>}
        {session.commits.length > 0 ? <div className="calendar-event-commits"><span>Confirmed commits</span><ul>{session.commits.slice(0, 3).map(commit => <li key={commit.hash}><code>{commit.hash.slice(0, 7)}</code><span>{commit.subject}</span></li>)}</ul>{session.commits.length > 3 && <p>+{session.commits.length - 3} more in details</p>}</div> : <p className="calendar-event-no-commits">No linked commits does not imply unfinished work.</p>}
        <div className="calendar-event-hint">Click the event or press Enter for full details</div>
      </div>
}
