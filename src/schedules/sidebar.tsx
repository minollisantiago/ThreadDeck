import { useEffect, useRef, useState } from 'react'
import { Item } from '@radix-ui/react-dropdown-menu'
import { ChevronDown, ChevronsDownUp, ChevronsUpDown, CircleAlert, EllipsisVertical, Plus, RefreshCw } from 'lucide-react'
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from '../components/ui/dropdown-menu'
import type { Project } from '../../shared/model'
import { scheduleTitle } from '../../shared/schedules'
import { Button } from '../components/ui/button'
import { TooltipHint } from '../components/ui/tooltip'
import { SidebarSearch } from '../components/sidebar-search'
import { FilterTabGroup } from '../components/filter-tabs'
import { ProjectCollapse } from '../components/project-collapse'
import { useSchedulesContext } from './use-schedules'
import './schedules.css'
import { WorkspaceTabs } from '../chat/sections'
import { hasScheduleError, ScheduleSidebarRow } from './sidebar-row'

const filters = [{ value: 'all', label: 'All' }, { value: 'cron', label: 'Recurring' }, { value: 'at', label: 'One-time' }] as const

export function ScheduleTabs() {
  return <WorkspaceTabs />
}
export function ScheduleSidebar({ projects }: { projects: Project[] }) {
  const workspace = useSchedulesContext()
  const [query, setQuery] = useState(''), [filter, setFilter] = useState<'all' | 'cron' | 'at'>('all')
  const search = useRef<HTMLInputElement>(null)
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      if (event.key !== '/' || event.repeat || event.isComposing || event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open], .profile-popup:popover-open')) return
      if (event.target instanceof HTMLElement && event.target.closest('input,textarea,select,[contenteditable]')) return
      event.preventDefault(); search.current?.focus()
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  }, [])
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({})
  const tasks = workspace.tasks.filter(task => projects.some(project => project.id === task.projectId))
  const shown = tasks.filter(task => `${scheduleTitle(task)} ${task.prompt || task.preview} ${projects.find(p => p.id === task.projectId)?.name || ''}`.toLowerCase().includes(query.toLowerCase()) && (filter === 'all' || task.kind === filter))
  const groups = projects.filter(project => shown.some(task => task.projectId === project.id))
  const emptyMessage = !projects.length ? 'Register a project to manage its schedules.' : !workspace.available ? 'Schedules unavailable.' : query || filter !== 'all' ? 'No matching schedules.' : 'No schedules yet. Use New schedule to add one.'
  const disabled = !workspace.available || workspace.locked
  const anyOpen = groups.some(project => !collapsed[project.id])
  const failed = tasks.find(hasScheduleError)
  const jumpTarget = useRef<number | null>(null)
  const defaultProject = tasks.find(task => task.id === workspace.selectedId)?.projectId ?? projects[0]?.id
  function jumpToError() {
    if (!failed) return
    setQuery(''); setFilter('all')
    setCollapsed(previous => ({ ...previous, [failed.projectId]: false }))
    jumpTarget.current = failed.id
    workspace.selectTask(failed.id)
  }
  return <>
  <header className="page-header">
    <div className="identity"><h1>Schedules</h1></div>
    <div className="sidebar-actions">
      <TooltipHint label="Refresh schedules"><Button variant="outline" size="icon" aria-label="Refresh schedules" disabled={workspace.loading} onClick={() => void workspace.refresh()}><RefreshCw aria-hidden="true" /></Button></TooltipHint>
      <TooltipHint label="New schedule"><Button variant="outline" size="icon" aria-label="New schedule" disabled={disabled || !defaultProject} onClick={() => workspace.setEditor({ projectId: defaultProject })}><Plus aria-hidden="true" /></Button></TooltipHint>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild><Button variant="outline" size="icon" aria-label="Schedule options" title="Schedule options"><EllipsisVertical aria-hidden="true" /></Button></DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="thread-options-menu" onCloseAutoFocus={event => {
          if (jumpTarget.current === null) return
          const target = document.getElementById(`schedule-${jumpTarget.current}`)
          jumpTarget.current = null
          if (target?.getClientRects().length) {
            event.preventDefault(); target.focus({ preventScroll: true }); target.scrollIntoView({ block: 'center' })
          }
        }}>
          <Item disabled={!groups.length} onSelect={() => setCollapsed(previous => ({ ...previous, ...Object.fromEntries(groups.map(p => [p.id, anyOpen])) }))}>
            {anyOpen ? <ChevronsDownUp /> : <ChevronsUpDown />}{anyOpen ? 'Collapse all' : 'Expand all'}
          </Item>
          <Item disabled={!failed} onSelect={jumpToError}><CircleAlert />Jump to error</Item>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  </header>
  <main className="thread-browser"><div className="toolbar"><SidebarSearch inputRef={search} query={query} setQuery={term => { setQuery(term); if (term) setCollapsed({}) }} placeholder="Search projects or schedules…" label="Search projects or schedules" hint="Filter projects or schedules" /><div className="filter-toolbar"><FilterTabGroup filter={filter} setFilter={setFilter} filters={filters} label="Filter schedules" /></div></div>
  {workspace.error && <div className="schedules-sidebar-error" role="alert">{workspace.error}{workspace.checkedAt !== null && <span>Showing the last successful snapshot. Changes are disabled.</span>}</div>}
  <div className="project-list" id="thread-projects">{workspace.loading && workspace.checkedAt === null ? <p className="project-empty" role="status">Loading schedules…</p> : groups.map(project => {
    const rows = shown.filter(task => task.projectId === project.id)
    const id = `schedule-project-${project.id}`
    const open = !collapsed[project.id]
    return <section className="project-panel" key={project.id}>
      <div className="project-heading" data-connected={open}>
        <button type="button" className="project-toggle" aria-label={`Toggle schedules for ${project.name}`} aria-expanded={open} aria-controls={id} onClick={() => setCollapsed(previous => ({ ...previous, [project.id]: !previous[project.id] }))} />
        <ChevronDown className={`chevron ${open ? '' : 'is-closed'}`} aria-hidden="true" />
        <span className="project-name">{project.name}</span>
        <span className="project-pills">
          {!open && rows.some(hasScheduleError) && <CircleAlert className="schedule-row-error" size={15} role="img" aria-label="Schedule error" />}
          <TooltipHint label={`Add schedule in ${project.name}`}><Button className="project-create" size="icon" variant="ghost" disabled={disabled} aria-label={`Add schedule in ${project.name}`} onClick={() => workspace.setEditor({ projectId: project.id })}><Plus aria-hidden="true" /></Button></TooltipHint>
        </span>
      </div>
      <ProjectCollapse id={id} collapsed={!open}><div className="project-sessions">{rows.map(task => <ScheduleSidebarRow key={task.id} task={task} projects={projects} />)}</div></ProjectCollapse>
    </section>
  })}{!groups.length && !(workspace.loading && workspace.checkedAt === null) && <div className="project-empty"><p>{emptyMessage}</p>
    {(query || filter !== 'all') && <Button variant="ghost" onClick={() => { setQuery(''); setFilter('all') }}>Clear filters</Button>}
  </div>}</div></main></>
}
