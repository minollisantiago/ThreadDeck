import { useEffect, useRef, useState } from 'react'
import { AlertCircle, Check, ChevronUp, Download, Eye, File, FileArchive, FileCode2, FileSpreadsheet, FileText, FileVideo, Pause, Play, X } from 'lucide-react'
import { Button } from '../components/ui/button'
import { TooltipHint } from '../components/ui/tooltip'
import { ImagePreview } from './image-preview'
import './attachment-row.css'

export function attachmentSize(size?: number) {
  if (size === undefined || !Number.isFinite(size) || size < 0) return '—'
  if (size < 1024) return `${size} B`
  if (size < 1024 * 1024) return `${Math.ceil(size / 1024)} KiB`
  return `${(size / (1024 * 1024)).toFixed(1)} MiB`
}

function HtmlThumbnail({ name, url, preview }: { name: string; url: string; preview: () => void }) {
  const button = useRef<HTMLButtonElement>(null)
  const [page, setPage] = useState<{ title: string; excerpt: string }>()
  useEffect(() => {
    if (!button.current || typeof IntersectionObserver === 'undefined') return
    const controller = new AbortController()
    const observer = new IntersectionObserver(entries => {
      if (!entries.some(entry => entry.isIntersecting)) return
      observer.disconnect()
      void fetch(`${url}?thumbnail=html`, { signal: controller.signal }).then(async response => {
        if (!response.ok || !response.headers.get('Content-Type')?.startsWith('application/json')) return
        const data = await response.json()
        if (typeof data?.title === 'string' && typeof data.excerpt === 'string') setPage(data)
      }).catch(() => { /* The preview button works without thumbnail text. */ })
    })
    observer.observe(button.current)
    return () => { observer.disconnect(); controller.abort() }
  }, [url])
  return <button ref={button} type="button" aria-label="Preview HTML" className="chat-html-cover" onClick={preview}>
    <span className="chat-html-sheet" aria-hidden="true">
      <strong>{page?.title || name}</strong><span>{page?.excerpt}</span>
    </span>
    <span className="chat-video-play"><Eye size={22} aria-hidden /></span>
  </button>
}

function VideoPlayer({ name, url, failed }: { name: string; url: string; failed: () => void }) {
  const video = useRef<HTMLVideoElement>(null)
  const [playing, setPlaying] = useState(false)
  function toggle() {
    const element = video.current
    if (!element) return
    if (element.paused) void element.play().catch(failed)
    else element.pause()
  }
  return <span className="chat-video-player">
    <video ref={video} className="chat-attachment-video" aria-label={name} src={url} controls playsInline autoPlay autoFocus onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)} onError={failed} />
    <button type="button" className="chat-video-play" data-playing={playing} aria-label={`${playing ? 'Pause' : 'Play'} ${name}`} onClick={toggle}>
      {playing ? <Pause size={22} fill="currentColor" aria-hidden="true" /> : <Play size={22} fill="currentColor" aria-hidden="true" />}
    </button>
  </span>
}

export function AttachmentRow({ name, size, url, video, preview, remove, disabled = false, available = true }: {
  name: string; size?: number; url?: string; video?: { width?: number | null; height?: number | null }; preview?: () => void; remove?: () => void; disabled?: boolean; available?: boolean
}) {
  const [player, setPlayer] = useState<'closed' | 'open' | 'failed'>('closed')
  const playButton = useRef<HTMLButtonElement>(null)
  const expanded = player === 'open'
  const action = expanded ? 'Close video' : player === 'failed' ? 'Retry' : 'Play'
  if (video && url && !expanded) return <div className="chat-image chat-video-preview">
    <button ref={playButton} type="button" aria-label={`${action} ${name}`} onClick={() => setPlayer('open')}>
      <ImagePreview src={`${url}?thumbnail=1`} name={name} lazy width={video.width} height={video.height} video />
      <span className="chat-video-play" aria-hidden="true"><Play size={22} fill="currentColor" /></span>
    </button>
    <span>{name}<a href={url} download={name} aria-label={`Download ${name}`}>Download</a></span>
    {player === 'failed' && <span role="status">Couldn’t play this video. Retry or download the file.</span>}
  </div>
  const extension = name.split('.').pop()?.toLowerCase()
  const Icon = video ? FileVideo : preview || extension === 'html' || extension === 'htm' ? FileCode2
    : ['zip', 'tar', 'gz', '7z', 'rar'].includes(extension || '') ? FileArchive
      : ['csv', 'tsv', 'xls', 'xlsx'].includes(extension || '') ? FileSpreadsheet
        : ['pdf', 'txt', 'md', 'json', 'yaml', 'yml', 'log'].includes(extension || '') ? FileText : File
  if (url && !preview && !video && !remove) {
    const dot = name.lastIndexOf('.')
    const split = dot > 0 && name.length - dot <= 10 ? dot : name.length
    return <TooltipHint label={`Download ${name} · ${attachmentSize(size)}`}>
      <a className="chat-download-chip" href={url} download={name} aria-label={`Download ${name}`}>
        <Icon size={16} aria-hidden />
        <span className="chat-chip-name"><span>{name.slice(0, split)}</span>{name.slice(split)}</span>
        <Download size={14} aria-hidden />
      </a>
    </TooltipHint>
  }
  const cover = preview && url && !video
  return <span className={`chat-attachment-row${cover ? ' chat-html-card' : ''}`} role="group" aria-label={name} data-unavailable={!available}>
    {cover && <HtmlThumbnail key={url} name={name} url={url} preview={preview} />}
    <Icon className="chat-attachment-icon" size={16} aria-hidden="true" />
    <TooltipHint label={name}><span className="chat-attachment-name" tabIndex={0}>{name}</span></TooltipHint>
    <span className="chat-attachment-size">{attachmentSize(size)}</span>
    <span className="chat-attachment-actions">
      {expanded && <TooltipHint label="Close video"><Button type="button" variant="ghost" size="icon" aria-label={`Close video ${name}`} onClick={() => { setPlayer('closed'); requestAnimationFrame(() => playButton.current?.focus({ preventScroll: true })) }}><ChevronUp aria-hidden="true" /></Button></TooltipHint>}
      {preview && !cover && <TooltipHint label="Preview HTML"><Button variant="ghost" size="icon" aria-label="Preview HTML" onClick={preview}><Eye aria-hidden="true" /></Button></TooltipHint>}
      {url && <TooltipHint label="Download file"><Button asChild variant="ghost" size="icon"><a href={url} download={name} aria-label={`Download ${name}`}><Download aria-hidden="true" /></a></Button></TooltipHint>}
      {remove && <><TooltipHint label={available ? 'Ready to send' : 'Reattach this file after reload'}><span className="chat-attachment-readiness" role="img" aria-label={available ? 'Ready to send' : 'Reattach this file after reload'} tabIndex={available ? undefined : 0}>{available ? <Check size={14} aria-hidden="true" /> : <AlertCircle size={15} aria-hidden="true" />}</span></TooltipHint><TooltipHint label="Remove attachment"><span className="chat-attachment-remove"><Button variant="ghost" size="icon" aria-label={`Remove ${name}`} disabled={disabled} onClick={remove}><X aria-hidden="true" /></Button></span></TooltipHint></>}
    </span>
    {video && url && expanded && <VideoPlayer name={name} url={url} failed={() => setPlayer('failed')} />}
  </span>
}
