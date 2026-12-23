import transcribing from './voice-ui/hush-transcribing.apng'
import transcribingStill from './voice-ui/hush-transcribing.png'
import working from './voice-ui/hush-working.apng'
import workingStill from './voice-ui/hush-working.png'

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
