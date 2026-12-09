import type { ReactNode } from 'react'
import { CalendarDays, CalendarRange, Lightbulb, MessagesSquare, Monitor, Puzzle } from 'lucide-react'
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
  return <nav className="workspace-rail" aria-label="Workspace controls">
    <TooltipHint label="ThreadDeck"><div className="workspace-rail-brand"><BrandLogo size={25} aria-label="ThreadDeck" role="img" /></div></TooltipHint>
    <SidebarToggle rail open={sidebarOpen} toggle={() => toggleSidebar?.()} />
    {review}
    <div className="workspace-rail-sections" role="group" aria-label="Workspace sections">
      {sections.map(({ key, label, Icon }) => <TooltipHint key={key} label={label}><button type="button" className="workspace-rail-section" aria-label={label} aria-pressed={navigation?.section === key} onClick={() => navigation?.setSection(key)}><Icon aria-hidden="true" /></button></TooltipHint>)}
      {pluginDefinitions.filter(p => plugins?.plugins.some(state => state.id === p.id && state.enabled)).map(plugin => <TooltipHint key={plugin.id} label={plugin.view.label}><button type="button" className="workspace-rail-section" aria-label={plugin.view.label} aria-pressed={navigation?.section === plugin.view.section} onClick={() => navigation?.setSection(plugin.view.section)}><CalendarRange aria-hidden="true" /></button></TooltipHint>)}
    </div>
    <div className="workspace-rail-bottom">
      <TooltipHint label="Plugins"><button type="button" className="workspace-rail-section" aria-label="Plugins" aria-pressed={navigation?.section === 'plugins'} onClick={() => navigation?.setSection('plugins')}><Puzzle aria-hidden="true" /></button></TooltipHint>
      {controls}
      {preview && <TooltipHint label="Local app preview (experimental)"><button type="button" className="workspace-rail-preview" aria-label="Open local app preview" onClick={() => preview()}><Monitor aria-hidden="true" /></button></TooltipHint>}
      {profile}
    </div>
  </nav>
}
