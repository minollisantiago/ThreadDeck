import { useEffect, useRef, useState } from 'react'
import { Item } from '@radix-ui/react-dropdown-menu'
import { ChevronDown, ChevronsDownUp, ChevronsUpDown, CircleCheck, CircleDashed, CircleX, Clock3, EllipsisVertical, Group, Inbox, Lightbulb, RefreshCw } from 'lucide-react'
import type { Project } from '../../shared/model'
import { proposalStatuses, type Proposal, type ProposalStatus } from '../../shared/proposals'
import { FilterTabGroup, type FilterTabOption } from '../components/filter-tabs'
import { SidebarSearch } from '../components/sidebar-search'
import { ProjectCollapse } from '../components/project-collapse'
import { TooltipHint } from '../components/ui/tooltip'
import { Button } from '../components/ui/button'
import { Badge } from '../components/ui/badge'
import { DropdownMenu, DropdownMenuContent, DropdownMenuTrigger } from '../components/ui/dropdown-menu'
import { useProposalsContext, type ProposalFilter } from './use-proposals'
import './proposals.css'

const filters: readonly FilterTabOption<ProposalFilter>[] = [{ value: 'inbox', label: 'Inbox' }, { value: 'all', label: 'All' }, { value: 'progress', label: 'In progress' }, { value: 'snoozed', label: 'Snoozed' }, { value: 'done', label: 'Done' }, { value: 'dismissed', label: 'Dismissed' }]
const icons = { inbox: Inbox, progress: CircleDashed, snoozed: Clock3, done: CircleCheck, dismissed: CircleX }
const statuses = Object.keys(proposalStatuses) as ProposalStatus[]
export function ProposalBadge({ proposal }: { proposal: Proposal }) { return <Badge className={`proposal-status proposal-status-${proposal.status}`}><span className="status-dot" />{proposalStatuses[proposal.status]}</Badge> }

// Stop at a sentence or a whole word, even for long technical summaries.
function summaryPreview(summary: string) {
  let preview = ''
  for (const [index, word] of summary.trim().split(/\s+/, 9).entries()) {
    const next = preview ? `${preview} ${word}` : word
    if (index === 8 || (preview && [...next].length > 48)) return `${preview.replace(/[,;:]$/, '')}…`
    preview = next
    if (/[.!?]$/.test(word)) break
  }
  return preview
}

function ProposalRow({ proposal, project }: { proposal: Proposal; project?: string }) {
  const workspace = useProposalsContext()
  const selected = workspace.selectedId === proposal.id
  const Icon = icons[proposal.status]
  const description = `proposal-description-${proposal.id}`
  return <div className="session-row proposal-tree-row" data-selected={selected}>
    <div className="session-copy">
      <TooltipHint label={proposal.title}><button type="button" className="session-title" aria-current={selected} aria-describedby={description} onClick={() => workspace.selectProposal(proposal.id)}>{proposal.title}</button></TooltipHint>
      <span id={description} className="proposal-row-summary">{project ?? summaryPreview(proposal.summary)}</span>
    </div>
    {project === undefined && workspace.filter === 'all' && <span className="proposal-row-status" data-status={proposal.status}><Icon size={13} aria-hidden="true" />{proposalStatuses[proposal.status]}</span>}
  </div>
}

export function ProposalSidebar({ projects }: { projects: Project[] }) {
  const workspace = useProposalsContext()
  const search = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set())
  const [byStatus, setByStatus] = useState(false)
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      if (event.key !== '/' || event.repeat || event.isComposing || event.ctrlKey || event.metaKey || event.altKey || document.querySelector('dialog[open], .profile-popup:popover-open, [role=menu]')) return
      if (event.target instanceof HTMLElement && event.target.closest('input,textarea,select,[contenteditable]')) return
      event.preventDefault(); search.current?.focus()
    }
    window.addEventListener('keydown', key, true); return () => window.removeEventListener('keydown', key, true)
  }, [])
  const names = new Map(projects.map(p => [p.id, p.name]))
  const query = workspace.query.trim().toLowerCase()
  const searched = workspace.proposals.filter(p => names.has(p.projectId) && `${p.title} ${p.summary} ${names.get(p.projectId)}`.toLowerCase().includes(query))
  const shown = searched.filter(p => workspace.filter === 'all' || p.status === workspace.filter)
  const groups = (byStatus ? statuses.map(id => ({ id, name: proposalStatuses[id] })) : projects)
    .map(({ id, name }) => ({ id, name, rows: shown.filter(p => (byStatus ? p.status : p.projectId) === id) }))
    .filter(group => group.rows.length)
  const anyOpen = groups.some(group => !collapsed.has(group.id))
  function resetTree() {
    setCollapsed(new Set()); list.current?.scrollTo(0, 0)
  }
  function filter(value: ProposalFilter, source = searched) {
    workspace.setFilter(value); resetTree()
    const first = source.find(p => names.has(p.projectId) && (value === 'all' || p.status === value))
    if (first) workspace.select(first.id)
  }
  function toggle(id: string) {
    const next = new Set(collapsed)
    if (!next.delete(id)) next.add(id)
    setCollapsed(next)
  }
  return <>
    <header className="page-header">
      <div className="identity"><h1>Proposals</h1></div>
      <div className="sidebar-actions">
        <TooltipHint label="Refresh proposals"><Button variant="outline" size="icon" aria-label="Refresh proposals" disabled={workspace.loading || workspace.busy} onClick={() => void workspace.refresh()}><RefreshCw aria-hidden="true" /></Button></TooltipHint>
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild><Button variant="outline" size="icon" aria-label="Proposal options" title="Proposal options"><EllipsisVertical aria-hidden="true" /></Button></DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="thread-options-menu">
            <Item disabled={!groups.length} onSelect={() => setCollapsed(new Set(anyOpen ? groups.map(g => g.id) : []))}>
              {anyOpen ? <ChevronsDownUp /> : <ChevronsUpDown />}{anyOpen ? 'Collapse all' : 'Expand all'}
            </Item>
            <Item onSelect={() => { setByStatus(!byStatus); resetTree() }}><Group />{byStatus ? 'Group by project' : 'Group by status'}</Item>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </header>
    <main className="thread-browser proposal-browser">
      <div className="toolbar">
        <SidebarSearch inputRef={search} query={workspace.query} setQuery={value => { workspace.setQuery(value); resetTree() }} placeholder="Search projects or proposals…" label="Search projects or proposals" hint="Filter projects or proposals" />
        <div className="filter-toolbar"><FilterTabGroup filter={workspace.filter} setFilter={filter} filters={filters} label="Filter proposals" /></div>
      </div>
      {workspace.error && <div className="proposals-error" role="alert">{workspace.error}{workspace.loaded && <span>Showing the last successful snapshot. Refresh before making changes.</span>}</div>}
      <div className="project-list" id="thread-projects" ref={list}>
        {!workspace.loaded && workspace.loading ? <p className="project-empty" role="status">Loading proposals…</p> : groups.map(group => {
          const id = `proposal-project-${group.id}`, open = !collapsed.has(group.id)
          return <section className="project-panel" key={group.id}>
            <div className="project-heading" data-connected={open}>
              <button type="button" className="project-toggle" aria-label={`Toggle proposals for ${group.name}`} aria-expanded={open} aria-controls={id} onClick={() => toggle(group.id)} />
              <ChevronDown className={`chevron ${open ? '' : 'is-closed'}`} aria-hidden="true" />
              <span className="project-name">{group.name}</span>
            </div>
            <ProjectCollapse id={id} collapsed={!open}><div className="project-sessions">
              {group.rows.map(p => <ProposalRow key={p.id} proposal={p} project={byStatus ? names.get(p.projectId) : undefined} />)}
            </div></ProjectCollapse>
          </section>
        })}
        {workspace.loaded && !shown.length && (workspace.query || workspace.filter !== 'inbox' ? <div className="empty-state"><Lightbulb /><h2>No matching proposals</h2><p>Try another search or filter.</p><Button className="empty-state-action" onClick={() => { workspace.setQuery(''); filter('inbox', workspace.proposals); search.current?.focus() }}>Back to inbox</Button></div> : <p className="project-empty">No proposals in this inbox.</p>)}
      </div>
    </main>
    <div className="proposal-review-stamp"><Clock3 size={13} aria-hidden="true" /><span>{workspace.reviewedAt === null ? 'No discovery review yet' : `Last review · ${new Date(workspace.reviewedAt).toLocaleString()}`}</span></div>
  </>
}
