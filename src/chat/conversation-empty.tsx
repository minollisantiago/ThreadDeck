import { useEffect, useRef, useState } from 'react'
import { Pause, Play } from 'lucide-react'
import './conversation-empty.css'

const suggestions = ['Explain the architecture', 'Review uncommitted changes', 'Find missing tests']
const weave = Array.from({ length: 26 }, (_, index) => Array.from({ length: 41 }, (_, step) => {
  const along = step * 10, wave = Math.sin(along / 68) * 18 + Math.sin(along / 31) * 6
  return index < 18 ? `${index * 18 + wave},${along}` : `${along},${(index - 18) * 50 + wave * .2}`
}).join(' '))

export function ConversationEmpty({ projectName, disabled, hasDraft, choose }: { projectName: string; disabled: boolean; hasDraft: boolean; choose: (text: string) => void }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const binding = useRef<{ pause: (value: boolean) => void; dispose: () => void } | null>(null)
  const [engine, setEngine] = useState<'webgl' | 'fallback'>('fallback')
  const [paused, setPaused] = useState(false)
  const pausedRef = useRef(paused); pausedRef.current = paused
  useEffect(() => {
    let cancelled = false
    // Share the calendar's bounded, theme-aware renderer rather than allocating
    // another GPU context/animation loop for every new-conversation tab.
    void import('../plugins/calendar/loom').then(({ mountCalendarLoom }) => {
      if (cancelled || !canvas.current) return
      binding.current = mountCalendarLoom(canvas.current, value => { if (!cancelled) setEngine(value) })
      binding.current.pause(pausedRef.current)
    }).catch(() => { /* The static weave remains visible if the renderer cannot load. */ })
    return () => { cancelled = true; binding.current?.dispose(); binding.current = null }
  }, [])
  useEffect(() => { binding.current?.pause(paused) }, [paused])
  return <section className="chat-empty" aria-label="New conversation" data-engine={engine}>
    <div className="chat-empty-weave" aria-hidden="true"><svg viewBox="0 0 340 400" preserveAspectRatio="none">{weave.map((points, index) => <polyline key={index} points={points} />)}</svg></div>
    <canvas ref={canvas} className="chat-empty-canvas" aria-hidden="true" />
    <div className="chat-empty-copy">
      <p>Your first prompt creates a linked Kimaki session and Discord thread in {projectName}.</p>
      <div className="chat-empty-prompts" role="group" aria-label="Suggested prompts">
        <span className="chat-empty-label">Suggested prompts</span>
        {suggestions.map(text => <button key={text} type="button" disabled={disabled || hasDraft} onClick={() => choose(text)}>{text}</button>)}
      </div>
      {hasDraft && <span className="chat-empty-draft-hint">Clear your draft to use a suggestion.</span>}
    </div>
    {engine === 'webgl' && <button type="button" className="chat-empty-motion" onClick={() => setPaused(value => !value)} aria-pressed={paused} aria-label={paused ? 'Resume loom animation' : 'Pause loom animation'}>{paused ? <Play size={12} aria-hidden="true" /> : <Pause size={12} aria-hidden="true" />}</button>}
  </section>
}
