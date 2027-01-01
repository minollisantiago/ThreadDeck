import { memo, useContext, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { ArrowRight } from 'lucide-react'
import { z } from 'zod'
import { type PublishedMessage } from '../../shared/chat'
import { ChatMarkdown } from './markdown'
import { inlineImageType } from '../../shared/image'
import { ImagePreview } from './image-preview'
import { attachmentByteLimit, discordAttachmentUrl, inlineVideoType, publishedAttachments } from '../../shared/discord-attachments'
import { displayPublishedMessage, groupPublishedMessages, localOperatorPrompt, type PublishedMessageGroup } from './message-groups'
import { formatMessageTime } from './message-time'
import { TooltipHint } from '../components/ui/tooltip'
import { CopyMessage } from './copy-message'
import { publishedMarkdown } from './published-markdown'
import { ChatHush, type HushExpression } from './hush-avatar'
import { inlineAudioType } from '../../shared/audio'
import { AudioMessage } from './audio-message'
import { AttachmentRow } from './attachment-row'
import { ProfileAvatar } from '../components/profile-avatar'
import { ProfileContext } from '../hooks/use-profile'
import { EmbedImage, embedLink, embedSchema } from './embed'
import { agentButtonId } from '../../shared/chat-actions'
import { chatRequest, jsonRequest } from './api'

export function attachmentUrl(threadId: string, messageId: string, id: string) { return `/api/chat/threads/${threadId}/messages/${messageId}/attachments/${id}` }
const componentSchema = z.looseObject({ type: z.number(), content: z.string().optional(), components: z.array(z.unknown()).optional(), accessory: z.unknown().optional(), accent_color: z.number().nullish(), label: z.string().optional(), custom_id: z.string().optional(), disabled: z.boolean().optional(), items: z.array(z.unknown()).optional(), media: z.unknown().optional(), file: z.unknown().optional() })
const mediaSchema = z.object({ url: z.string().nullish(), proxy_url: z.string().nullish(), attachment_id: z.string().nullish(), content_type: z.string().nullish() })
function ImageViewer({ src, name, opener, close }: { src: string; name: string; opener: HTMLElement; close: () => void }) {
  const ref = useRef<HTMLDialogElement>(null)
  useLayoutEffect(() => { const dialog = ref.current; dialog?.showModal(); return () => { dialog?.close(); if (opener.isConnected) opener.focus() } }, [opener])
  return <dialog className="chat-image-dialog" ref={ref} aria-label={name} onCancel={event => { event.preventDefault(); close() }} onClick={event => { if (event.target === ref.current) close() }}><button autoFocus onClick={close}>Close image</button><ImagePreview key={src} src={src} name={name} /></dialog>
}
type ImageState = { src: string; name: string; opener: HTMLElement }
type MessageActions = { threadId: string; discordUrl?: string; actionsEnabled?: boolean; actionsStale?: boolean; preview: (name: string, url: string) => void; forwardAudio?: (name: string, url: string) => void; showImage: (image: ImageState) => void }

const PublishedMessageBody = memo(function PublishedMessageBody({ raw, continuation, role, threadId, discordUrl, actionsEnabled, actionsStale, preview, forwardAudio, showImage }: MessageActions & { raw: PublishedMessage; continuation: boolean; role: 'assistant' | 'user' }) {
  const actionLock = useRef(false)
  const [answer, setAnswer] = useState<{ id: string; label: string; pending: boolean } | null>(null)
  const [actionError, setActionError] = useState('')
  async function choose(customId: string, label: string) {
    if (actionLock.current || actionsStale) return
    actionLock.current = true; setActionError(''); setAnswer({ id: customId, label, pending: true })
    try {
      await chatRequest(`threads/${threadId}/action`, z.object({ submitted: z.literal(true) }), jsonRequest({ messageId: raw.id, customId }))
      setAnswer({ id: customId, label, pending: false })
    } catch (error) {
      setActionError(error instanceof Error ? error.message : 'Could not submit this choice')
      setAnswer(null)
      // Never automatically retry an action: the first request may have arrived.
    }
  }
  function imageView(url: string, name: string, key: string, width?: number | null, height?: number | null): ReactNode {
    return <div key={key} className="chat-image"><button aria-label={`Enlarge ${name}`} onClick={event => showImage({ src: url, name, opener: event.currentTarget })}><ImagePreview key={url} src={url} name={name} lazy width={width} height={height} /></button><span>{name}<a href={url} download={name}>Download</a></span></div>
  }
  function fileView(message: PublishedMessage, file: PublishedMessage['attachments'][number]): ReactNode {
    const url = attachmentUrl(threadId, message.id, file.id)
    if (file.size <= attachmentByteLimit && inlineVideoType(file)) return <AttachmentRow key={url} name={file.filename} size={file.size || undefined} url={url} video={file} />
    if (!(file.width && file.height) && inlineAudioType(file.filename, file.content_type)) return <AudioMessage key={file.id} src={url} name={file.filename} size={file.size} duration={typeof file.duration_secs === 'number' ? file.duration_secs : undefined} waveform={typeof file.waveform === 'string' ? file.waveform : undefined} forward={forwardAudio ? () => forwardAudio(file.filename, url) : undefined} />
    const html = /\.html?$/i.test(file.filename) || file.content_type?.split(';')[0].trim().toLowerCase() === 'text/html'
    return inlineImageType(file.filename, file.content_type) ? imageView(url, file.filename, file.id, file.width, file.height) : <AttachmentRow key={file.id} name={file.filename} size={file.size} url={url} preview={html ? () => preview(file.filename, url) : undefined} />
  }
  function mediaView(value: unknown, key: string, message: PublishedMessage, used: Set<string>, description?: string, fallback?: ReactNode): ReactNode {
    const parsed = mediaSchema.safeParse(value)
    if (parsed.success) {
      const media = parsed.data, urls = [media.url, media.proxy_url].filter((url): url is string => Boolean(url))
      const ids = urls.map(url => discordAttachmentUrl(url)?.id).filter(Boolean)
      const file = message.attachments.find(file => file.id === media.attachment_id || ids.includes(file.id) || urls.some(url => file.url === url || file.proxy_url === url || `attachment://${file.filename}` === url))
      if (file) { if (used.has(file.id)) return null; used.add(file.id); return fileView(message, file) }
    }
    return fallback === undefined ? <p key={key} className="chat-muted">{description || 'Media'}{discordUrl && <> · <a href={discordUrl}>View in Discord</a></>}</p> : fallback
  }
  function component(value: unknown, key: string, message: PublishedMessage, used: Set<string>): ReactNode {
    const parsed = componentSchema.safeParse(value)
    if (!parsed.success) return <p key={key} className="chat-muted">Unsupported Discord content{discordUrl && <> · <a href={discordUrl}>Open in Discord</a></>}</p>
    const item = parsed.data
    if (item.type === 2 && item.custom_id && agentButtonId.test(item.custom_id) && actionsEnabled && raw.author.bot) return <button key={key} type="button" className="chat-answer-button" disabled={item.disabled || actionsStale || actionLock.current} aria-pressed={answer?.id === item.custom_id} onClick={() => void choose(item.custom_id!, item.label || 'Choose option')}>
      <span>{item.label || 'Choose option'}</span>
      {answer?.id === item.custom_id ? <small>{answer.pending ? 'Sending…' : 'Selected'}</small> : <ArrowRight size={15} aria-hidden="true" />}
    </button>
    if (item.type === 10) return <ChatMarkdown key={key} text={item.content || ''} />
    if (item.type === 14) return <hr key={key} />
    if ([1, 9, 17].includes(item.type)) return <div key={key} className={item.type === 17 ? 'chat-container' : 'chat-component-group'} style={item.accent_color != null ? { '--chat-container-accent': `#${item.accent_color.toString(16).padStart(6, '0')}` } as CSSProperties : undefined}>{item.components?.map((child, i) => component(child, `${key}-${i}`, message, used))}{item.accessory ? component(item.accessory, `${key}-accessory`, message, used) : null}</div>
    if ([12, 13, 11].includes(item.type)) {
      const media = item.type === 12 ? item.items || [] : [{ media: item.media || item.file }]
      return <div className="chat-attachments" key={key}>{media.map((raw, i) => {
        const parsed = z.object({ media: z.unknown(), description: z.string().nullish() }).safeParse(raw)
        return mediaView(parsed.success ? parsed.data.media : undefined, `${key}-${i}`, message, used, parsed.success ? parsed.data.description || undefined : undefined)
      })}</div>
    }
    return <div key={key} className="chat-action-unavailable"><span>{item.label || 'Discord interaction'}</span>{discordUrl ? <a href={discordUrl}>Respond in Discord</a> : <span>Not available in this client yet</span>}</div>
  }
  const message = { ...displayPublishedMessage(raw), attachments: publishedAttachments(raw) }, used = new Set<string>()
  return <TooltipHint label={new Date(message.timestamp).toLocaleString()}><article className={`chat-message ${role}`} data-message-id={message.id}>
    {continuation && <time className="sr-only" dateTime={message.timestamp}>{new Date(message.timestamp).toLocaleString()}</time>}
    {message.content && <ChatMarkdown text={message.content} />}
    {message.components.map((item, i) => component(item, `${message.id}-${i}`, message, used))}
    {answer && <span className="sr-only" role="status">{answer.pending ? `Sending ${answer.label}` : `Selected ${answer.label}`}</span>}
    {actionError && <p className="chat-action-error" role="alert">{actionError}</p>}
    {message.embeds.map((raw, i) => {
      const parsed = embedSchema.safeParse(raw)
      if (!parsed.success) return null
      const embed = parsed.data, href = embedLink(embed.url), name = embed.title || 'Website preview'
      const media = (value: NonNullable<typeof embed.image>, thumbnail = false) => mediaView(value, `embed-${i}-${thumbnail ? 'thumbnail' : 'image'}`, message, used, undefined, <EmbedImage media={value} name={name} href={href} thumbnail={thumbnail} />)
      return <div className="chat-container chat-embed" key={i}>
        {embed.thumbnail && media(embed.thumbnail, true)}
        {embed.title && <strong className="chat-embed-title">{href ? <a data-chat-external href={href} target="_blank" rel="noreferrer noopener">{embed.title}</a> : embed.title}</strong>}
        {embed.description && <ChatMarkdown text={embed.description} />}
        {embed.fields?.map((field, n) => <div key={n}><strong>{field.name}</strong><ChatMarkdown text={field.value} /></div>)}
        {embed.image && media(embed.image)}
      </div>
    })}
    {message.attachments.some(file => !used.has(file.id)) && <div className="chat-attachments">{message.attachments.filter(file => !used.has(file.id)).map(file => fileView(message, file))}</div>}
    {message.edited_timestamp && <TooltipHint label={new Date(message.edited_timestamp).toLocaleString()}><small className="chat-message-edited">edited</small></TooltipHint>}
  </article></TooltipHint>
})

function MessageAvatar({ first, author, role, expression }: { first: PublishedMessage; author: string; role: 'assistant' | 'user'; expression: HushExpression }) {
  const profile = useContext(ProfileContext)?.profile ?? null
  const operator = localOperatorPrompt(first)
  return <div className="chat-avatar-rail" aria-hidden="true">{role === 'assistant' ? <span className="chat-avatar"><ChatHush expression={expression} /></span> : <ProfileAvatar profile={operator || first.author.id === profile?.id ? profile : null} className="chat-avatar" fallback={author.slice(0, 1)} />}</div>
}

const GroupCopy = memo(function GroupCopy({ messages }: { messages: PublishedMessage[] }) {
  const markdown = useMemo(() => publishedMarkdown(messages), [messages])
  return <CopyMessage markdown={markdown} />
})

function expressionFor(group: PublishedMessageGroup, latest: boolean, busy: boolean, stale: boolean): HushExpression {
  if (!latest || group.role !== 'assistant') return 'ready'
  if (stale) return 'asleep'
  if (!busy) return 'sleeping'
  // Once a live response is being edited or extended, show Hush reading along.
  return group.messages.length > 1 || group.messages[0].edited_timestamp ? 'reading' : 'thinking'
}

const PublishedGroupView = memo(function PublishedGroupView({ group, expression, copyable, ...actions }: MessageActions & { group: PublishedMessageGroup; expression: HushExpression; copyable: boolean }) {
  const working = expression === 'thinking' || expression === 'reading'
  const first = group.messages[0], operator = localOperatorPrompt(first), author = operator ? 'You' : first.author.global_name || first.author.username, role = group.role === 'assistant' ? 'assistant' : 'user'
  return <section className={`chat-message-group ${role}`} aria-label={`Messages from ${author}`} data-message-group={group.id}>
    <MessageAvatar first={first} author={author} role={role} expression={expression} />
    <div className="chat-message-content"><div className="chat-message-meta"><strong>{author}</strong>{working ? <span className="chat-response-working" role="status">Working…</span> : <TooltipHint label={new Date(first.timestamp).toLocaleString()}><time dateTime={first.timestamp}>{formatMessageTime(first.timestamp)}</time></TooltipHint>}{operator?.queued && <small>Queued</small>}</div>
      {group.messages.map((raw, index) => <PublishedMessageBody key={raw.id} raw={raw} continuation={index > 0} role={role} {...actions} />)}
      {copyable && <GroupCopy messages={group.messages} />}
    </div>
  </section>
})

export const PublishedMessages = memo(function PublishedMessages({ messages, threadId, discordUrl, preview, forwardAudio, actionsEnabled = false, busy = false, stale = false }: { messages: PublishedMessage[]; threadId: string; discordUrl?: string; preview: (name: string, url: string) => void; forwardAudio?: (name: string, url: string) => void; actionsEnabled?: boolean; busy?: boolean; stale?: boolean }) {
  const [image, setImage] = useState<ImageState | null>(null)
  const previous = useRef<PublishedMessageGroup[]>([])
  const groups = useMemo(() => groupPublishedMessages(messages, previous.current), [messages])
  previous.current = groups
  return <>{groups.map((group, index) => <PublishedGroupView key={group.id} group={group} threadId={threadId} discordUrl={discordUrl} preview={preview} forwardAudio={forwardAudio} actionsEnabled={actionsEnabled} actionsStale={stale} showImage={setImage}
    expression={expressionFor(group, index === groups.length - 1, busy, stale)}
    copyable={group.role === 'assistant' && !(index === groups.length - 1 && (busy || stale))} />)}
    {image && <ImageViewer src={image.src} name={image.name} opener={image.opener} close={() => setImage(null)} />}
  </>
})
