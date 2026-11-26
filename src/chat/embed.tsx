import { z } from 'zod'
import { ChatMarkdown } from './markdown'
import { ImagePreview } from './image-preview'

const mediaSchema = z.object({ url: z.string().nullish(), proxy_url: z.string().nullish(), attachment_id: z.string().nullish(), content_type: z.string().nullish(), width: z.number().nullish(), height: z.number().nullish() })
export const embedSchema = z.object({ title: z.string().optional(), url: z.string().optional(), description: z.string().optional(), image: mediaSchema.optional(), thumbnail: mediaSchema.optional(), fields: z.array(z.object({ name: z.string(), value: z.string() })).optional() })

function safeLink(value?: string) {
  try {
    const url = new URL(value || '')
    return url.protocol === 'https:' && !url.username && !url.password ? url.href : undefined
  } catch { return undefined }
}

// Use Discord's cached preview, never load a website's original tracking image.
function proxyImage(value?: string | null) {
  const safe = safeLink(value || undefined)
  if (!safe) return undefined
  const url = new URL(safe)
  return ['images-ext-1.discordapp.net', 'images-ext-2.discordapp.net', 'media.discordapp.net'].includes(url.hostname) && !url.port && url.pathname.startsWith('/external/') ? safe : undefined
}

export function EmbedImage({ media, name, href, thumbnail = false }: { media: z.infer<typeof mediaSchema>; name: string; href?: string; thumbnail?: boolean }) {
  const src = proxyImage(media.proxy_url) || proxyImage(media.url)
  if (!src) return null
  const image = <ImagePreview key={src} src={src} name={name} lazy width={media.width} height={media.height} />
  return <div className={thumbnail ? 'chat-embed-thumbnail' : 'chat-embed-image'}>{href ? <a data-chat-external href={href} target="_blank" rel="noreferrer noopener" aria-label={`Open ${name}`}>{image}</a> : image}</div>
}

export function embedLink(value?: string) { return safeLink(value) }
