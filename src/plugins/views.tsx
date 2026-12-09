import { Component, lazy, Suspense, type ReactNode } from 'react'
import type { Project, Session } from '../../shared/model'
import { pluginDefinitions, type PluginId } from '../../shared/plugins'
import { usePlugins } from './context'

export type PluginViewProps = { projects: Project[]; open: (session: Session) => void; timezone: string; sidebarHost?: HTMLDivElement | null }
const views = { calendar: lazy(() => import('./calendar/view')) }
export const PluginManager = lazy(() => import('./manager'))
export function requestedPluginSection(search: string) {
  const parameters = new URLSearchParams(search)
  return pluginDefinitions.find(plugin => parameters.has(plugin.view.reportParameter))?.view.section
}
export function PluginWorkspace({ section, projects, open, sidebarHost }: Omit<PluginViewProps, 'timezone'> & { section: string }) {
  const definition = pluginDefinitions.find(plugin => plugin.view.section === section)
  return definition ? <PluginView id={definition.id} projects={projects} open={open} sidebarHost={sidebarHost} /> : null
}
class PluginFailure extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false }
  static getDerivedStateFromError() { return { failed: true } }
  render() {
    return this.state.failed ? <main className="chat-pane"><div className="chat-transcript"><h2>Plugin could not open</h2><p role="alert">Your conversations are still available. Switch sections, then retry or disable this plugin.</p><button onClick={() => this.setState({ failed: false })}>Retry plugin</button></div></main> : this.props.children
  }
}
export function PluginView({ id, projects, open, sidebarHost }: Omit<PluginViewProps, 'timezone'> & { id: PluginId }) {
  const host = usePlugins(), plugin = host?.plugins.find(p => p.id === id), View = views[id]
  if (!plugin?.enabled || !plugin.available) return <main className="chat-pane"><div className="chat-transcript"><h2>Calendar</h2><p role="status">{plugin?.reason || 'Enable Calendar in Plugins to open this report.'}</p></div></main>
  return <PluginFailure key={id}><Suspense fallback={<main className="chat-pane"><p className="chat-transcript" role="status">Loading Calendar…</p></main>}><View projects={projects} open={open} timezone={plugin.timezone} sidebarHost={sidebarHost} /></Suspense></PluginFailure>
}
