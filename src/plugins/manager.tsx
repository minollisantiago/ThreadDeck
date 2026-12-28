import { useContext, useEffect, useRef } from 'react'
import { AudioLines, CalendarRange, Puzzle, RefreshCw } from 'lucide-react'
import { pluginDefinitions } from '../../shared/plugins'
import { Button } from '../components/ui/button'
import { WorkspaceSectionsContext } from '../chat/sections'
import { usePlugins } from './context'
import './plugins.css'

export default function PluginManager({ showVoiceHub }: { showVoiceHub: () => void }) {
  const host = usePlugins(), navigation = useContext(WorkspaceSectionsContext)
  const voice = host?.plugins.find(p => p.id === 'voice')
  const previous = useRef(voice?.enabled)
  useEffect(() => {
    if (previous.current === false && voice?.enabled) showVoiceHub()
    previous.current = voice?.enabled
  }, [voice?.enabled, showVoiceHub])
  return <main className="chat-pane plugin-manager"><header className="chat-pane-header"><div><span className="chat-channel-name">WORKSPACE</span><strong className="chat-thread-title">Plugins</strong></div><Button variant="ghost" size="icon" aria-label="Refresh plugin settings" onClick={() => void host?.refresh()}><RefreshCw size={15} /></Button></header>
    <div className="plugin-document"><div className="plugin-kicker"><Puzzle size={15} />OPTIONAL TOOLS</div><h2>Your workspace, extended</h2><p>Enable the tools you want. Their views and processing load only when you use them.</p>
      {host?.error && <p className="plugin-error" role="alert">{host.error}</p>}
      {pluginDefinitions.map(definition => {
        const state = host?.plugins.find(p => p.id === definition.id)
        return <section className="plugin-card" key={definition.id} aria-labelledby={`plugin-${definition.id}`}><div className="plugin-card-heading"><CalendarRange size={22} /><div><h3 id={`plugin-${definition.id}`}>{definition.name}</h3><span>First-party · v{definition.version}</span></div><label className="plugin-enable"><input type="checkbox" checked={state?.enabled || false} disabled={!state || host?.busy} onChange={event => void host?.enable(definition.id, event.target.checked)} />Enable Calendar</label></div><p>{definition.description}</p><p className="plugin-capabilities">Access: retained activity and Git evidence · opens conversations</p>
          {state?.reason && <p className="plugin-error">{state.reason} <a href="https://github.com/minollisantiago/WeekTrace" target="_blank" rel="noreferrer">WeekTrace setup</a></p>}
          <p>Agents can keep using the WeekTrace CLI, instructions and standalone reports. Disabling this plugin stops its collection; saved reports are retained.</p>
          {state?.enabled && state.available && <Button variant="outline" onClick={() => navigation?.setSection(definition.view.section)}>Open Calendar</Button>}
        </section>
      })}
      {voice && <section className="plugin-card" aria-labelledby="plugin-voice"><div className="plugin-card-heading">
        <AudioLines size={22} /><div><h3 id="plugin-voice">Voice Hub</h3><span>First-party · v1</span></div>
        <label className="plugin-enable"><input type="checkbox" checked={voice.enabled} disabled={host?.busy} onChange={event => void host?.enable('voice', event.target.checked)} />Enable Voice</label>
      </div><p>Talk to ThreadDeck and direct coding sessions with your ChatGPT subscription. Start a call from the sidebar or press Ctrl+Shift+Space.</p>
      <p className="plugin-capabilities">Access during a call: microphone audio sent to OpenAI · read and prompt linked sessions</p>
      {voice.reason && <p className="plugin-error">{voice.reason}</p>}
      {voice.enabled && <Button variant="outline" onClick={showVoiceHub}>Show Voice Hub</Button>}</section>}
      <p className="plugin-footnote">Trusted first-party plugins only. This host does not install or sandbox third-party code.</p>
    </div></main>
}
