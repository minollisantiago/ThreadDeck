import { useContext } from 'react'
import { AudioLines, CalendarRange, Puzzle, RefreshCw } from 'lucide-react'
import { pluginDefinitions } from '../../shared/plugins'
import { Button } from '../components/ui/button'
import { WorkspaceSectionsContext } from '../chat/sections'
import { usePlugins } from './context'
import './plugins.css'

export default function PluginManager() {
  const host = usePlugins(), navigation = useContext(WorkspaceSectionsContext)
  const voice = host?.plugins.find(p => p.id === 'voice')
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
        <AudioLines size={22} /><div><h3 id="plugin-voice">Voice Assistant</h3><span>First-party · v1</span></div>
        <label className="plugin-enable"><input type="checkbox" checked={voice.enabled} disabled={host?.busy} onChange={event => void host?.enable('voice', event.target.checked)} />Enable Voice Assistant</label>
      </div><p>Use your ChatGPT subscription to direct work by voice. Select Voice Assistant in the sidebar or press <kbd>Ctrl+Shift+Space</kbd> to start or end a call.</p>
      <dl className="voice-capabilities">
        <dt>Projects</dt><dd>List projects, create a new project or link an existing folder. Kimaki creates a Discord channel for each new project.</dd>
        <dt>Threads</dt><dd>Start a thread or send a follow-up. Sending interrupts a running agent. Say “queue” to wait until it finishes.</dd>
        <dt>Updates</dt><dd>Find a thread, check what’s running or hear the latest agent report.</dd>
        <dt>Read aloud</dt><dd>Ask “Read the last three messages in this thread.” Say “Continue reading” for longer messages.</dd>
        <dt>Limits</dt><dd>Voice uses your projects directory (<code>~/projects</code> by default). Use <strong>Add project or channel</strong> for other locations or to choose a Discord server. Handle permission requests, attachments and slash commands in chat.</dd>
      </dl>
      <p className="voice-example"><strong>Try saying</strong> “Create a project called Orchard and start building a landing page.”</p>
      <p className="plugin-capabilities">During a call, OpenAI receives microphone audio and relevant workspace context. Clear requests take effect immediately. Ending the call doesn’t stop accepted work.</p>
      {voice.reason && <p className="plugin-error">{voice.reason}</p>}
      </section>}
      <p className="plugin-footnote">Trusted first-party plugins only. This host does not install or sandbox third-party code.</p>
    </div></main>
}
