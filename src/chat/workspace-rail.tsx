import { useContext, useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { AudioLines, CalendarDays, CalendarRange, Lightbulb, Menu, MessagesSquare, Monitor, PanelLeft, Puzzle, X } from 'lucide-react'
import { VoiceControls } from '../plugins/voice-hub'
import { BrandLogo } from '../components/brand-logo'
import { TooltipHint } from '../components/ui/tooltip'
import { SidebarToggle } from './sidebar-toggle'
import type { WorkspaceSection, WorkspaceSections } from './sections'
import { pluginDefinitions } from '../../shared/plugins'
import { usePlugins } from '../plugins/context'

const sections = [
  { key: 'threads', label: 'Threads', Icon: MessagesSquare },
  { key: 'schedules', label: 'Schedules', Icon: CalendarDays },
  { key: 'proposals', label: 'Proposals', Icon: Lightbulb },
] as const satisfies readonly { key: WorkspaceSection; label: string; Icon: typeof MessagesSquare }[]

export function WorkspaceRail({ navigation, sidebarOpen, toggleSidebar, review, controls, profile }: {
  navigation: WorkspaceSections | null; sidebarOpen: boolean; toggleSidebar?: () => void
  review: ReactNode; controls: ReactNode; profile: ReactNode
}) {
  const preview = window.threaddeckDesktop?.openAppPreview
  const plugins = usePlugins()
  const voice = useContext(VoiceControls)
  const voiceLabel = voice?.calling ? 'End voice call' : 'Voice Assistant'
  const [mobile, setMobile] = useState(() => innerWidth <= 760), [open, setOpen] = useState(false)
  const dialog = useRef<HTMLDialogElement>(null), id = useId(), titleId = useId()
  useEffect(() => {
    const resize = () => { setMobile(innerWidth <= 760); if (innerWidth > 760) { dialog.current?.close(); setOpen(false) } }
    window.addEventListener('resize', resize)
    return () => window.removeEventListener('resize', resize)
  }, [])
  useEffect(() => { const panel = dialog.current; return () => panel?.close() }, [mobile])
  const close = () => { dialog.current?.close(); setOpen(false) }
  const navigate = (key: WorkspaceSection) => { close(); navigation?.setSection(key) }
  const rail = <nav className="workspace-rail" aria-label="Workspace controls">
    {mobile ? <header className="workspace-drawer-heading"><div><BrandLogo size={23} aria-hidden="true" /><h2 id={titleId}>Workspace</h2></div><button type="button" className="workspace-drawer-close" aria-label="Close workspace navigation" onClick={close}><X aria-hidden="true" /></button></header> :
    <TooltipHint label="ThreadDeck"><div className="workspace-rail-brand"><BrandLogo size={25} aria-label="ThreadDeck" role="img" /></div></TooltipHint>
    }
    {mobile ? <button type="button" className="workspace-rail-section" onClick={() => { close(); if (!sidebarOpen) toggleSidebar?.() }}><PanelLeft aria-hidden="true" /><span>Thread browser</span></button> : <SidebarToggle rail open={sidebarOpen} toggle={() => toggleSidebar?.()} />}
    {mobile ? <div className="workspace-drawer-review" onClick={event => { if ((event.target as HTMLElement).closest('button')) close() }}>{review}</div> : review}
    <div className="workspace-rail-sections" role="group" aria-label="Workspace sections">
      {sections.map(({ key, label, Icon }) => <TooltipHint key={key} label={label} disabled={mobile}><button type="button" className="workspace-rail-section" aria-label={label} aria-pressed={navigation?.section === key} onClick={() => navigate(key)}><Icon aria-hidden="true" />{mobile && <span>{label}</span>}</button></TooltipHint>)}
      {pluginDefinitions.filter(p => plugins?.plugins.some(state => state.id === p.id && state.enabled)).map(plugin => <TooltipHint key={plugin.id} label={plugin.view.label} disabled={mobile}><button type="button" className="workspace-rail-section" aria-label={plugin.view.label} aria-pressed={navigation?.section === plugin.view.section} onClick={() => navigate(plugin.view.section)}><CalendarRange aria-hidden="true" />{mobile && <span>{plugin.view.label}</span>}</button></TooltipHint>)}
      {voice && plugins?.plugins.some(p => p.id === 'voice' && p.enabled) &&
        <TooltipHint label={`${voiceLabel} · Ctrl+Shift+Space`} disabled={mobile}>
          <button type="button" className="workspace-rail-section rail-voice" aria-label={voiceLabel} aria-pressed={voice.calling} aria-keyshortcuts="Control+Shift+Space" onClick={() => { close(); voice.toggle() }}>
            <AudioLines aria-hidden="true" />{mobile && <span>{voiceLabel}</span>}
          </button>
        </TooltipHint>}
    </div>
    <div className="workspace-rail-bottom">
      <TooltipHint label="Plugins" disabled={mobile}><button type="button" className="workspace-rail-section" aria-label="Plugins" aria-pressed={navigation?.section === 'plugins'} onClick={() => navigate('plugins')}><Puzzle aria-hidden="true" />{mobile && <span>Plugins</span>}</button></TooltipHint>
      {controls}
      {preview && <TooltipHint label="Local app preview (experimental)" disabled={mobile}><button type="button" className="workspace-rail-preview" aria-label="Open local app preview" onClick={() => preview()}><Monitor aria-hidden="true" />{mobile && <span>App preview</span>}</button></TooltipHint>}
      {profile}
    </div>
  </nav>
  if (!mobile) return rail
  return <>
    <header className="workspace-mobile-header"><button type="button" aria-label="Open workspace navigation" aria-haspopup="dialog" aria-expanded={open} aria-controls={id} onClick={() => { dialog.current?.showModal(); setOpen(true) }}><Menu aria-hidden="true" /></button><BrandLogo size={21} aria-hidden="true" /><span>ThreadDeck</span></header>
    <dialog ref={dialog} id={id} className="workspace-navigation-drawer" aria-labelledby={titleId} onClose={() => setOpen(false)} onCancel={event => { if (dialog.current?.querySelector('[popover]:popover-open')) event.preventDefault() }} onClick={event => {
      if (event.target !== event.currentTarget) return
      const bounds = event.currentTarget.getBoundingClientRect()
      if (event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom) close()
    }}>{rail}</dialog>
  </>
}
