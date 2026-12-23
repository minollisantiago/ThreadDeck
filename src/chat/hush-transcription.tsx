import transcribing from './voice-ui/hush-transcribing.apng'
import still from './voice-ui/hush-transcribing.png'

export function HushTranscription() {
  return <div className="chat-hush-transcription" role="status" aria-label="Kimaki is transcribing your audio">
    <picture aria-hidden="true"><source media="(prefers-reduced-motion: reduce)" srcSet={still} /><img src={transcribing} alt="" width="48" height="26" /></picture>
    <span><em>Kimaki</em> transcribing…</span>
  </div>
}
