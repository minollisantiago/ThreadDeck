import transcribing from './voice-ui/hush-transcribing.apng'
import transcribingStill from './voice-ui/hush-transcribing.png'
import working from './voice-ui/hush-working.apng'
import workingStill from './voice-ui/hush-working.png'
// The first error can appear while the asset server is unreachable.
import error from './voice-ui/hush-error.apng?inline'
import errorStill from './voice-ui/hush-error.png?inline'
import { X } from 'lucide-react'

export function HushError({ message, dismiss }: { message: string; dismiss?: () => void }) {
  return <div className="chat-hush-status chat-hush-error" role="alert">
    <picture aria-hidden="true">
      <source media="(prefers-reduced-motion: reduce)" srcSet={errorStill} />
      <img src={error} alt="" width="48" height="26" />
    </picture>
    <span>{message}</span>
    {dismiss && <button type="button" aria-label="Dismiss error" onClick={dismiss}><X size={13} /></button>}
  </div>
}

export function HushStatus({ activity }: { activity: 'transcribing' | 'working' }) {
  const voice = activity === 'transcribing'
  return <div className="chat-hush-status" role="status" aria-label={voice ? 'Kimaki is transcribing your audio' : 'Agent activity'}>
    <picture aria-hidden="true">
      <source media="(prefers-reduced-motion: reduce)" srcSet={voice ? transcribingStill : workingStill} />
      <img src={voice ? transcribing : working} alt="" width="48" height="26" />
    </picture>
    {voice ? <span><em>Kimaki</em> transcribing…</span> : <span><span className="chat-agent-prefix"><em>Agent</em> is </span>working…</span>}
  </div>
}
