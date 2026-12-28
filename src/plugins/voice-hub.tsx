import { useEffect, useRef, useState } from 'react'
import { AudioLines, Mic, MicOff, PhoneOff, X } from 'lucide-react'
import { connectMedia, type MediaUpdate } from '../../shared/voice/media.js'
import worklet from '../../scripts/voice-proof/audio.js?url&no-inline'
import { AuroraRibbon } from '../chat/aurora-ribbon'
import { audioTime } from '../../shared/audio'
import { usePlugins } from './context'
import './voice.css'

type Call = { media?: ReturnType<typeof connectMedia>; since?: number }
export function VoiceHub({ reveal, thread, open }: { reveal: () => void; thread?: string; open: (id: string) => void }) {
  const plugin = usePlugins()?.plugins.find(p => p.id === 'voice')
  const call = useRef<Call | null>(null)
  const [view, setView] = useState<MediaUpdate>({})
  const [elapsed, setElapsed] = useState(0)
  const [calling, setCalling] = useState(false)
  function stop(error?: string) {
    const old = call.current
    call.current = null
    old?.media?.stop()
    setView({ error }); setCalling(false); setElapsed(0)
    delete document.body.dataset.voiceCall
  }
  async function toggle() {
    if (call.current) return stop()
    reveal()
    if (document.querySelector('.chat-capture')) return stop('Finish your voice note first.')
    if (!plugin?.available) return stop(plugin?.reason || 'Voice unavailable')
    const owner: Call = {}
    call.current = owner
    document.body.dataset.voiceCall = 'true'
    setCalling(true); setView({})
    try {
      const response = await fetch('/api/plugins/voice/connect', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}', signal: AbortSignal.timeout(10000) })
      const ticket = await response.json()
      if (owner !== call.current) return
      if (!response.ok || !ticket.token) return stop(ticket.error || 'Voice unavailable')
      owner.media = connectMedia(ticket, worklet, event => {
        if (owner !== call.current) return
        if (event.ended) return stop(event.error)
        if (event.ready) owner.since = performance.now()
        setView(previous => ({ ...previous, ...event }))
      })
    } catch { if (owner === call.current) stop('Could not connect to Voice.') }
  }
  useEffect(() => {
    if (!plugin?.enabled) { stop(); return }
    const key = (e: KeyboardEvent) => {
      if (e.code !== 'Space' || !(e.ctrlKey || e.metaKey) || !e.shiftKey || e.altKey || e.isComposing) return
      e.preventDefault(); e.stopImmediatePropagation()
      if (!e.repeat) void toggle()
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  }, [plugin, reveal])
  useEffect(() => () => stop(), [])
  useEffect(() => { if (view.ready) call.current?.media?.select(thread) }, [thread, view.ready])
  useEffect(() => {
    if (!view.ready) return
    const id = setInterval(() => { if (call.current?.since) setElapsed((performance.now() - call.current.since) / 1000) }, 500)
    return () => clearInterval(id)
  }, [view.ready])
  if (!plugin?.enabled) return null
  if (!calling) return <div className="voice-start">{view.error ? <><span role="alert">{view.error}</span><button aria-label="Dismiss" onClick={() => stop()}><X /></button></> : <button onClick={toggle}><AudioLines />Voice Hub <kbd>Ctrl+Shift+Space</kbd></button>}</div>
  return <section className="voice-hub" aria-label="Voice Hub"><div>
    {view.action ? <button className="voice-target" title={view.action} disabled={!view.thread} onClick={() => view.thread && open(view.thread)}>{view.action}</button> : <strong>Voice Hub</strong>}<span role="status">{!view.ready ? 'Connecting…' : view.muted ? 'Muted' : view.speaking ? 'Speaking' : 'Listening'}</span>
    <time>{audioTime(elapsed)}</time>
    <button disabled={!view.ready} aria-label={view.muted ? 'Unmute' : 'Mute'} onClick={() => call.current?.media?.mute(!view.muted)}>{view.muted ? <MicOff /> : <Mic />}</button>
    <button className="voice-end" aria-label="End call" onClick={() => stop()}><PhoneOff /></button>
  </div><div className="chat-audio-track"><AuroraRibbon peaks={[(view.level || 0) ** 2 / 3]} paused={!!view.muted || !view.ready} /></div></section>
}
