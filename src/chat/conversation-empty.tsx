import { useEffect, useRef, useState, type ReactNode } from 'react'
import { ArrowUpRight, FlaskConical, GitCompareArrows, Layers, Pause, Play } from 'lucide-react'
import { BrandLogo } from '../components/brand-logo'
import { RecoveryHush } from '../components/recovery-hush'
import './conversation-empty.css'

const suggestions = [
  { text: 'Explain the architecture', Icon: Layers },
  { text: 'Review uncommitted changes', Icon: GitCompareArrows },
  { text: 'Find missing tests', Icon: FlaskConical },
]
const weave = Array.from({ length: 26 }, (_, index) => Array.from({ length: 41 }, (_, step) => {
  const along = step * 10, wave = Math.sin(along / 68) * 18 + Math.sin(along / 31) * 6
  return index < 18 ? `${index * 18 + wave},${along}` : `${along},${(index - 18) * 50 + wave * .2}`
}).join(' '))

function LoomFrame({ label, children }: { label: string; children: ReactNode }) {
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
  return <section className="chat-empty" aria-label={label} data-engine={engine}>
    <div className="chat-empty-weave" aria-hidden="true"><svg viewBox="0 0 340 400" preserveAspectRatio="none">{weave.map((points, index) => <polyline key={index} points={points} />)}</svg></div>
    <canvas ref={canvas} className="chat-empty-canvas" aria-hidden="true" />
    <div className="chat-empty-copy">{children}</div>
    {engine === 'webgl' && <button type="button" className="chat-empty-motion" onClick={() => setPaused(value => !value)} aria-pressed={paused} aria-label={paused ? 'Resume loom animation' : 'Pause loom animation'}>{paused ? <Play size={12} aria-hidden="true" /> : <Pause size={12} aria-hidden="true" />}</button>}
  </section>
}

export function WorkspaceEmpty({ missing, find, create, connect }: { missing: boolean; find: () => void; create: () => void; connect: () => void }) {
  const actions = <>
    {missing && <p role="status">Your last thread is unavailable.</p>}
    <div className="chat-empty-prompts chat-empty-actions">
      <button type="button" onClick={find} aria-keyshortcuts="Control+K Meta+K">Find a conversation <kbd aria-hidden="true">Ctrl K</kbd></button>
      <button type="button" onClick={create} aria-keyshortcuts="Control+N Meta+N">New conversation <kbd aria-hidden="true">Ctrl N</kbd></button>
      <button type="button" onClick={connect} aria-keyshortcuts="Control+J Meta+J">Connect a project <kbd aria-hidden="true">Ctrl J</kbd></button>
    </div>
  </>
  if (missing) return <section className="chat-empty chat-missing" aria-label="Conversation actions">
    <div className="chat-empty-copy">{actions}</div>
    <RecoveryHush scene="lost-thread" />
  </section>
  return <LoomFrame label="Conversation actions">{actions}</LoomFrame>
}

export function ConversationEmpty({ projectName, disabled, hasDraft, choose }: { projectName: string; disabled: boolean; hasDraft: boolean; choose: (text: string) => void }) {
  return <LoomFrame label="New conversation">
    <BrandLogo size={49} aria-hidden="true" />
    <div className="chat-empty-project" title={projectName}>{projectName}</div>
    <h2>Start a thread</h2>
    <div className="chat-empty-suggestions" role="group" aria-label="Suggested prompts">
      {suggestions.map(({ text, Icon }) => <button key={text} type="button" disabled={disabled || hasDraft} onClick={() => choose(text)}>
        <Icon size={19} strokeWidth={1.7} aria-hidden="true" />
        {text}
        <ArrowUpRight size={17} strokeWidth={1.7} aria-hidden="true" />
      </button>)}
    </div>
    <span className="chat-empty-draft-hint" style={{ visibility: hasDraft ? 'visible' : 'hidden' }}>Clear your draft to use a suggestion.</span>
  </LoomFrame>
}
