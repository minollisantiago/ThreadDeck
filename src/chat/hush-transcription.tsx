import writing from './voice-ui/hush-writing.apng'
import still from './voice-ui/hush-writing.png'

export function HushTranscription() {
  return <div className="chat-hush-transcription" role="status" aria-label="Hush is transcribing your audio">
    <picture aria-hidden="true"><source media="(prefers-reduced-motion: reduce)" srcSet={still} /><img src={writing} alt="" width="48" height="26" /></picture>
    <span><em>Hush</em> transcribing…</span>
  </div>
}
