import { Archive, CheckCheck, ChevronsDownUp, ChevronsUpDown, EllipsisVertical, Group } from 'lucide-react'
import { Item } from '@radix-ui/react-dropdown-menu'
import { useRef } from 'react'
import { Button } from './ui/button'
import type { Grouping } from '../lib/view'
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from './ui/dropdown-menu'

export function ThreadOptions({ grouping, setGrouping, unreadCount, markAllRead, allProjectsCollapsed, toggleProjects, projectControls, manage }: {
  grouping: Grouping; setGrouping: (value: Grouping) => void; unreadCount: number; markAllRead: () => void
  allProjectsCollapsed: boolean; toggleProjects: () => void; projectControls: string; manage: () => void
}) {
  const nextGrouping = grouping === 'project' ? 'state' : 'project'
  const openingManagement = useRef(false)
  return <DropdownMenu modal={false}>
    <DropdownMenuTrigger asChild>
      <Button variant="outline" size="icon" aria-label="Thread options" title="Thread options"><EllipsisVertical aria-hidden="true" /></Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" className="thread-options-menu" aria-label="Thread options" onCloseAutoFocus={event => {
      // Let the management search field take focus instead of the menu trigger.
      if (openingManagement.current) event.preventDefault()
      openingManagement.current = false
    }}>
      {grouping === 'project' && <Item disabled={!projectControls} aria-controls={projectControls || undefined} onSelect={toggleProjects}>
        {allProjectsCollapsed ? <ChevronsUpDown /> : <ChevronsDownUp />}{allProjectsCollapsed ? 'Expand all' : 'Collapse all'}
      </Item>}
      <Item disabled={!unreadCount} onSelect={markAllRead}><CheckCheck />Mark all as read</Item>
      <Item onSelect={() => setGrouping(nextGrouping)}><Group />Group by {nextGrouping}</Item>
      <Item onSelect={() => { openingManagement.current = true; manage() }}><Archive />Manage threads</Item>
    </DropdownMenuContent>
  </DropdownMenu>
}
