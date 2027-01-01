import { useEffect, useRef, useState } from 'react'
import { ArrowUp, ChevronDown, ChevronRight, Folder, FolderOpen, FolderPlus, Hash, Plus, RefreshCw, Search, X } from 'lucide-react'
import { projectSchema, type Project } from '../../shared/model'
import { projectBrowseSchema, projectFolderName, type ProjectBrowse } from '../../shared/projects'
import { BrandLogo } from '../components/brand-logo'
import { FilterTabGroup } from '../components/filter-tabs'
import { Button } from '../components/ui/button'
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from '../components/ui/dropdown-menu'
import { Input } from '../components/ui/input'
import { TooltipHint } from '../components/ui/tooltip'
import { SidebarToggle } from './sidebar-toggle'
import './project-browser.css'

const tabs = [
  { value: 'new', label: 'New project', icon: <FolderPlus aria-hidden /> },
  { value: 'existing', label: 'Existing folder', icon: <FolderOpen aria-hidden /> },
] as const
type Missing = { directory: string; name: string }
class ProjectError extends Error {
  constructor(message: string, readonly missing?: Missing) { super(message) }
}
async function request(url: string, options?: RequestInit) {
  const response = await fetch(`/api/projects/${url}`, options)
  const value = await response.json()
  if (!response.ok) throw new ProjectError(value.error || 'Projects unavailable', value.missing)
  return value
}
type Destination = Pick<ProjectBrowse, 'directory' | 'registered'>
type Navigation = { listing: ProjectBrowse | null; change: (path?: string) => void; disabled: boolean }

function LocationMenu({ listing, change, disabled, compact = false, onEdit }: Navigation & { compact?: boolean; onEdit?: (editing: boolean) => void }) {
  const [draft, setDraft] = useState<string>()
  function edit(value?: string) { setDraft(value); onEdit?.(value !== undefined) }
  const path = listing?.directory || ''
  const locations = [...new Set([...(listing?.locations || []), path].filter(Boolean))]
  if (draft !== undefined) return <div className="project-path-edit"><Input aria-label="Folder path" autoFocus value={draft} onChange={event => setDraft(event.target.value)} spellCheck={false} onFocus={event => event.target.select()} onKeyDown={event => {
    if (event.key === 'Escape') { event.stopPropagation(); edit() }
    if (event.key === 'Enter') { event.preventDefault(); if (draft.trim()) { edit(); change(draft) } }
  }} /><Button type="button" disabled={!draft.trim()} onClick={() => { edit(); change(draft) }}>Go</Button></div>
  return <DropdownMenu>
    <DropdownMenuTrigger asChild><Button type="button" disabled={disabled} variant="ghost" className={`project-location${compact ? ' compact' : ''}`} aria-label={`${compact ? 'Look in' : 'Create in'} ${path}`}>
      <FolderOpen aria-hidden /><span title={path}>{path || 'Choose location'}</span><ChevronDown aria-hidden />
    </Button></DropdownMenuTrigger>
    <DropdownMenuContent align="start" className="project-places">
      <DropdownMenuRadioGroup value={path} onValueChange={value => value === 'path' ? edit(path) : change(value)}>
        {locations.map(place => <DropdownMenuRadioItem key={place} value={place}><Folder size={16} aria-hidden />{place}</DropdownMenuRadioItem>)}
        <DropdownMenuRadioItem value="path">Enter folder path…</DropdownMenuRadioItem>
      </DropdownMenuRadioGroup>
    </DropdownMenuContent>
  </DropdownMenu>
}

function FolderBrowser({ listing, change, disabled, loading, open, useName }: Navigation & { loading: boolean; open: (entry: Destination) => void; useName: (value: string) => void }) {
  const [query, setQuery] = useState('')
  const search = useRef<HTMLInputElement>(null)
  const matches = listing?.entries.filter(item => item.name.toLowerCase().includes(query.trim().toLowerCase()))
  return <div className="project-explorer">
    <div className="explorer-bar">
      <div className="explorer-path">
        <TooltipHint label="Parent folder"><Button size="icon" variant="ghost" aria-label="Parent folder" disabled={disabled || !listing?.parent} onClick={() => change(listing?.parent || undefined)}><ArrowUp /></Button></TooltipHint>
        <LocationMenu compact listing={listing} change={change} disabled={disabled} />
        <TooltipHint label="Refresh folders"><Button size="icon" variant="ghost" aria-label="Refresh folders" disabled={disabled} onClick={() => change(listing?.directory)}><RefreshCw /></Button></TooltipHint>
      </div>
      <div className="project-pane-search"><Search size={16} aria-hidden /><Input ref={search} aria-label="Search folders" placeholder="Search folders" value={query} onChange={e => setQuery(e.target.value)} onKeyDown={e => {
        if (e.key === 'Escape' && query) { e.stopPropagation(); setQuery('') }
      }} />{query && <Button variant="ghost" size="icon" aria-label="Clear search" onClick={() => { setQuery(''); search.current?.focus() }}><X /></Button>}</div>
    </div>
    <div aria-busy={loading}>
      {loading ? <div role="status" aria-label="Loading folders">{[35, 22, 30, 26, 19].map(width => <div key={width} className="project-pane-row" aria-hidden><i className="skeleton-shape size-4" /><i className="skeleton-shape h-3" style={{ width: `${width}%` }} /><i className="skeleton-shape ml-auto h-3 w-14" /></div>)}</div> : matches && listing && <>
        {matches.map(item => {
          const action = item.registered ? 'Open' : 'Connect'
          return <div className="project-pane-row" key={item.directory}>
            <button className="browse-folder" disabled={disabled} aria-label={`Browse ${item.name}`} onClick={() => change(item.directory)}><Folder size={17} aria-hidden /><span>{item.name}</span><ChevronRight size={14} aria-hidden /></button>
            <Button disabled={disabled} variant="ghost" className="open-folder" aria-label={`${action} ${item.name}`} onClick={() => open(item)}>{action}</Button>
          </div>
        })}
        {!matches.length && <p className="project-pane-empty">{query.trim() ? 'No matching folders.' : 'No subfolders here.'} <button onClick={() => useName(query.trim())}>Create a project here</button></p>}
        {listing.entries.length >= 500 && <p>Showing the first 500 folders. Enter a more specific folder path.</p>}
        {listing.parent && <Button disabled={disabled} className="open-folder" variant="ghost" onClick={() => open(listing)}>{listing.registered ? 'Open this project' : 'Connect this folder'}</Button>}
      </>}
    </div>
  </div>
}

export function ProjectBrowser({ toggle, sidebarOpen, close, create }: { toggle: () => void; sidebarOpen: boolean; close: () => void; create: (p: Project) => void }) {
  const [mode, setMode] = useState<'new' | 'existing'>('new')
  const [editingPath, setEditingPath] = useState(false)
  const [location, setLocation] = useState<{ directory?: string }>({}), [name, setName] = useState('')
  const [listing, setListing] = useState<ProjectBrowse | null>(null), [guild, setGuild] = useState('')
  const [error, setError] = useState<ProjectError>(), [loading, setLoading] = useState(true), [busy, setBusy] = useState(false)
  const mounted = useRef(true)
  const fresh = mode === 'new', trimmed = name.trim(), valid = projectFolderName.safeParse(name).success
  const duplicate = listing?.entries.some(item => item.name === trimmed)
  const parent = listing?.directory || ''
  const separator = /[\\/]$/.test(parent) ? '' : parent.includes('\\') ? '\\' : '/'
  const needsGuild = listing && listing.guilds.length > 1
  function change(directory?: string) { setError(undefined); setLoading(true); setLocation({ directory }) }
  useEffect(() => {
    mounted.current = true
    return () => { mounted.current = false }
  }, [])
  useEffect(() => {
    const controller = new AbortController()
    request(`browse${location.directory ? `?directory=${encodeURIComponent(location.directory)}` : ''}`, { signal: controller.signal }).then(value => {
      if (controller.signal.aborted) return
      const data = projectBrowseSchema.parse(value)
      setListing(data); setGuild(previous => data.guilds.includes(previous) ? previous : data.guilds.length === 1 ? data.guilds[0] : '')
    }).catch(error => {
      if (controller.signal.aborted) return
      setListing(null); setError(error instanceof ProjectError ? error : new ProjectError('Could not load folders. Try refreshing.'))
    }).finally(() => { if (!controller.signal.aborted) setLoading(false) })
    return () => controller.abort()
  }, [location])
  useEffect(() => {
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !busy && !event.defaultPrevented && !document.querySelector('dialog[open], [role=menu]')) close()
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [close, busy])
  async function open(destination: Destination, newFolder?: string) {
    if (busy || loading || !listing) return
    if (!newFolder && destination.registered) { create(destination.registered); return }
    if (needsGuild && !guild) { setError(new ProjectError('Choose a Discord server first.')); return }
    setBusy(true); setError(undefined)
    try {
      const body = { directory: destination.directory, newFolder, ...(guild && { guild }) }
      const project = projectSchema.parse(await request('register', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }))
      if (mounted.current) create(project)
    } catch (error) { setError(error instanceof ProjectError ? error : new ProjectError('Could not confirm registration. Refresh folders before retrying.')) }
    finally { setBusy(false) }
  }
  return <main className="chat-pane project-pane" aria-label="Add a project">
    <header className="chat-pane-header"><SidebarToggle toggle={toggle} open={sidebarOpen} /><strong>Projects</strong><Button variant="ghost" size="icon" disabled={busy} onClick={close} aria-label="Close project browser"><X /></Button></header>
    <div className="project-pane-scroll"><div className="project-pane-form thread-browser">
      <BrandLogo size={49} aria-label="Hush" />
      <div className="chat-empty-project"><Hash size={16} aria-hidden />Projects</div>
      <h1>Add a project</h1>
      <p>{fresh ? 'Give your project a folder and a Discord channel for its threads.' : 'Browse folders by name. Connect a folder or open an existing project.'}</p>
      <div className="toolbar"><FilterTabGroup filter={mode} setFilter={next => { if (!busy && next !== mode) { setEditingPath(false); setMode(next); if (listing) setError(undefined) } }} filters={tabs} label="Project source" /></div>
      {needsGuild && <div className="project-pane-field">Discord server<DropdownMenu>
        <DropdownMenuTrigger asChild><Button disabled={busy} className="project-location" aria-label="Discord server">{guild || 'Choose a server…'}<ChevronDown /></Button></DropdownMenuTrigger>
        <DropdownMenuContent className="project-places"><DropdownMenuRadioGroup value={guild} onValueChange={id => { setGuild(id); setError(undefined) }}>
          {listing.guilds.map(id => <DropdownMenuRadioItem key={id} value={id}>{id}</DropdownMenuRadioItem>)}
        </DropdownMenuRadioGroup></DropdownMenuContent>
      </DropdownMenu></div>}
      {error && <p role="alert">{error.message} {error.missing && <button onClick={() => { setName(error.missing!.name); setMode('new'); change(error.missing!.directory) }}>Create “{error.missing.name}” instead</button>} {!listing && <button onClick={() => change()}>Reload default folder</button>}</p>}
      {busy && <p role="status">Adding project…</p>}
      {fresh ? <form onSubmit={event => {
        event.preventDefault()
        if (!editingPath && valid && !duplicate && listing) void open(listing, trimmed)
      }}>
        <label>Project name<Input required disabled={busy} autoFocus autoComplete="off" spellCheck={false} placeholder="e.g. Storyboard" value={name} onChange={e => { setName(e.target.value); if (listing) setError(undefined) }} /></label>
        <div className="project-pane-field">Create in<LocationMenu listing={listing} disabled={busy || loading} change={change} onEdit={setEditingPath} /></div>
        {loading ? <p role="status">Loading folders…</p> : duplicate ? <p role="alert">This folder already exists. <button type="button" onClick={() => setMode('existing')}>Browse existing folders</button></p> : trimmed && !valid ? <p role="alert">Use a visible folder name of up to 255 characters without slashes or colons.</p> : valid && parent && <code><Folder size={16} />{parent}{separator}<b>{trimmed}</b></code>}
        <Button type="submit" className="project-pane-create" disabled={editingPath || !valid || duplicate || !listing || loading || busy || Boolean(needsGuild && !guild)}><Plus />Create project</Button>
      </form> : <FolderBrowser key={parent} listing={listing} change={change} disabled={loading || busy} loading={loading} open={open} useName={value => { setName(value); setMode('new') }} />}
    </div></div>
  </main>
}
