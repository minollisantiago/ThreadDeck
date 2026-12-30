import { ChatMarkdown } from './markdown'
import { TooltipHint } from '../components/ui/tooltip'
import { AttachmentRow } from './attachment-row'
import { UserPromptAvatar } from '../components/profile-avatar'

type Item = Draft['files'][number]

function SendingAudio({ file, attention }: { file: Item; attention: boolean }) {
  const audio = useRef<HTMLAudioElement>(null)
  const meter = localMedia(file)?.recording
  const time = meter ? audioTime(meter.duration) : '–:––'
  return <div className="chat-audio chat-sending-audio" role="img" aria-label={`Audio recording${meter ? ` · ${time}` : ''}`}>
    <div className="chat-audio-controls" aria-hidden="true">
      <span className="chat-send-indicator">{attention ? <CircleAlert size={16} /> : <ArrowUp size={16} />}</span>
      <div className="chat-audio-track"><AudioWaveform peaks={meter?.peaks || []} audio={audio} elapsed={0} playing={false} total={meter?.duration || 0} /></div>
      <span className="chat-audio-time">{time}</span>
      <span className="chat-audio-speed">1×</span>
      <span className="chat-audio-volume-button"><Volume2 size={18} /></span>
      <span className="chat-audio-forward"><CornerUpRight size={16} /></span>
    </div>
  </div>
}

export function OutgoingMessage({ text, files, state, queued, restore, canRestore }: { text: string; files: Item[]; state: string; queued: boolean; restore: () => void; canRestore: boolean }) {
  const attention = state === 'unknown' || state === 'failed'
  const images = files.filter(isImage)
  const recordings = files.filter(file => file.audioPrompt || localMedia(file)?.recording)
  const others = files.filter(file => !images.includes(file) && !recordings.includes(file))
  return <article className="chat-message user chat-outgoing" data-state={state} data-media={!!(images.length || recordings.length)} aria-label="Outgoing prompt">
    <div className="chat-avatar-rail" aria-hidden="true"><UserPromptAvatar /></div>
    <div className="chat-message-content">
      <div className="chat-message-meta"><strong>You</strong><small role="status">{state === 'submitted' ? queued ? 'Queued' : 'Sent' : attention ? state === 'failed' ? 'Couldn’t send' : 'Delivery uncertain' : 'Sending…'}</small></div>
      {text && <ChatMarkdown text={text} />}
      {images.length > 0 && <OutgoingImages files={images} />}
      {recordings.map(file => <SendingAudio key={file.id} file={file} attention={attention} />)}
      {others.length > 0 && <div className="chat-staged-files">{others.map(file => <AttachmentRow key={file.id} name={file.name} size={file.size} />)}</div>}
      {attention && <TooltipHint label={canRestore ? 'Put this prompt back in the editor without resending it' : 'Save or clear your current draft before restoring this prompt'}><button className="chat-restore-prompt" onClick={restore} disabled={!canRestore}>Restore prompt</button></TooltipHint>}
    </div>
  </article>
}
import { useRef } from 'react'
import { ArrowUp, CircleAlert, CornerUpRight, Volume2 } from 'lucide-react'
import { audioTime } from '../../shared/audio'
import { AudioWaveform } from './audio-waveform'
import { OutgoingImages } from './attachment-pills'
import { isImage, localMedia } from './local-media'
import type { Draft } from './drafts'
import './audio.css'
