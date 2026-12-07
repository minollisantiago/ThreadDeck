import { CheckCheck, ChevronsDownUp, ChevronsUpDown, Group } from 'lucide-react'
import { useRef } from 'react'
import { Button } from './ui/button'
import { TooltipHint } from './ui/tooltip'
import type { Grouping } from '../lib/view'
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from './ui/dropdown-menu'

export function ThreadOptions({ grouping, setGrouping, unreadCount, markAllRead, allProjectsCollapsed, toggleProjects, projectControls }: {
  grouping: Grouping; setGrouping: (value: Grouping) => void; unreadCount: number; markAllRead: () => void
  allProjectsCollapsed: boolean; toggleProjects: () => void; projectControls: string
}) {
  const restoringFocus = useRef(false)
  const toggleLabel = allProjectsCollapsed ? 'Expand all projects' : 'Collapse all projects'
  return <div className="thread-list-actions">
    {grouping === 'project' && <TooltipHint label={toggleLabel}><Button variant="ghost" size="icon" aria-label={toggleLabel} aria-expanded={!allProjectsCollapsed && Boolean(projectControls)} aria-controls={projectControls || undefined} disabled={!projectControls} onClick={toggleProjects}>{allProjectsCollapsed ? <ChevronsUpDown aria-hidden="true" /> : <ChevronsDownUp aria-hidden="true" />}</Button></TooltipHint>}
    <TooltipHint label={`Mark all ${unreadCount} unread responses as read`}><Button variant="ghost" size="icon" aria-label="Mark all as read" disabled={unreadCount === 0} onClick={markAllRead}><CheckCheck aria-hidden="true" /></Button></TooltipHint>
    <DropdownMenu><TooltipHint label={`Group threads by ${grouping}`} onTriggerFocus={event => { if (restoringFocus.current) event.preventDefault() }}><DropdownMenuTrigger asChild><Button variant="ghost" size="icon" aria-label="Group threads"><Group aria-hidden="true" /></Button></DropdownMenuTrigger></TooltipHint>
      <DropdownMenuContent align="end" aria-label="Group threads" onCloseAutoFocus={() => {
        // Keep Radix's accessible focus restoration, but don't reopen its tooltip.
        restoringFocus.current = true
        queueMicrotask(() => { restoringFocus.current = false })
      }}><DropdownMenuRadioGroup value={grouping} onValueChange={value => { if (value === 'project' || value === 'state') setGrouping(value) }}>
        <DropdownMenuRadioItem value="project">By project</DropdownMenuRadioItem><DropdownMenuRadioItem value="state">By state</DropdownMenuRadioItem>
      </DropdownMenuRadioGroup></DropdownMenuContent>
    </DropdownMenu>
  </div>
}
