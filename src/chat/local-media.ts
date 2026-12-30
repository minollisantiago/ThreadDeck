import type { Draft } from './drafts'

// The same objects move from the composer into an optimistic message. Keep
// local media tied to their lifetime, out of draft JSON and submission data.
type Item = Draft['files'][number]
type Meter = { duration: number; peaks: number[] }
const recordings = new WeakMap<File, Meter>()
const media = new WeakMap<Item, { image?: File; recording?: Meter }>()

export function rememberRecording(file: File, meter: Meter) {
  recordings.set(file, meter)
}

export function isImage(item: Item) {
  return !!media.get(item)?.image || /\.(png|jpe?g|webp|gif|bmp|avif|svg)$/i.test(item.name)
}

export function rememberMedia(item: Item, source: File) {
  const recording = recordings.get(source)
  if (recording) media.set(item, { recording })
  else if (source.type.startsWith('image/') || isImage(item)) media.set(item, { image: source })
}

export function setAudioPrompt(item: Item, audioPrompt: boolean): Item {
  if (!!item.audioPrompt === audioPrompt) return item
  const next = { ...item, audioPrompt }
  const local = media.get(item)
  if (local) media.set(next, local)
  return next
}

export const localMedia = (item: Item) => media.get(item)
