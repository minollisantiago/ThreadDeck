import { useEffect, useSyncExternalStore, useState } from 'react'
import { MonitorDot } from 'lucide-react'
import { TooltipHint } from '../components/ui/tooltip'
import { chatFileSchema } from '../../shared/chat'
import { chatRequest } from './api'
import { localScreen, type Draft } from './drafts'
import { localMedia, rememberMedia } from './local-media'
import { useRecordingShortcut } from './recording-shortcut'

type Result = { v: 1; text: string; files: { name: string; data: string }[] }
type Entry = { result?: Result; error?: string; sending?: boolean }
const local = new Map<string, Entry>()
const listeners = new Set<() => void>()
const subscribe = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f) } }
function update(key: string, entry?: Entry) {
  if (entry) local.set(key, entry); else local.delete(key)
  listeners.forEach(f => f())
}
function stage(draft: Draft, result: Result): Partial<Draft> {
  const text = [draft.text, result.text].filter(Boolean).join('\n\n')
  const images = result.files.map(image => {
    const bytes = Uint8Array.from(atob(image.data), c => c.charCodeAt(0))
    if (bytes.length > 10 * 1024 * 1024 || bytes[0] !== 255 || bytes[1] !== 216 || !/^screen-\d{2}-\d{6}ms\.jpg$/.test(image.name)) throw new Error('Invalid screen image')
    const item = { id: `local-screen:${crypto.randomUUID()}`, name: image.name, size: bytes.length, available: true }
    rememberMedia(item, new File([bytes], item.name, { type: 'image/jpeg' }))
    return item
  })
  return { text, beforeScreen: draft.beforeScreen ?? draft.text, anchor: text.length, head: text.length, files: [...draft.files, ...images] }
}

// Only a Send/Queue action can cross the local boundary. Retain acknowledged
// files on failure so retry does not upload the same screenshot twice.
const receipts = new WeakMap<File, Draft['files'][number]>()
export async function prepareScreen(key: string, draft: Draft) {
  if (draft.text.trimStart().startsWith('/')) throw new Error('Send screenshots separately from commands.')
  const files = [] as Draft['files']
  update(key, { sending: true })
  try {
    for (const item of draft.files) {
      if (!localScreen(item)) { files.push(item); continue }
      const image = localMedia(item)?.image
      if (!image) throw new Error('Reattach the missing screenshot.')
      let receipt = receipts.get(image)
      if (!receipt) {
        const file = await chatRequest(`files?name=${encodeURIComponent(image.name)}&owner=${encodeURIComponent(key)}`, chatFileSchema,
          { method: 'POST', headers: { 'Content-Type': 'application/octet-stream' }, body: image })
        if (file.name !== image.name) throw new Error('Invalid screenshot receipt')
        receipt = { id: file.id, name: file.name, available: true, size: image.size }
        rememberMedia(receipt, image)
        receipts.set(image, receipt)
      }
      files.push(receipt)
    }
    return files
  } finally { update(key) }
}

export function useScreenPrompt(owner: string | undefined, disabled: boolean, draft: Draft, change: (patch: Partial<Draft>) => void) {
  const key = owner || ''
  const slots = 10 - draft.files.length
  const entry = useSyncExternalStore(subscribe, () => local.get(key))
  const [available, setAvailable] = useState(false)
  useEffect(() => { void window.threaddeckDesktop?.screenPromptAvailable?.().then(setAvailable).catch(() => {}) }, [])
  // Consume once, and only in the originating editor, even if it was unmounted during review.
  useEffect(() => {
    if (!entry?.result || local.get(key) !== entry || slots < entry.result.files.length) return
    try {
      const patch = stage(draft, entry.result)
      update(key)
      change(patch)
      window.dispatchEvent(new Event('threaddeck:composer-focus'))
    } catch { update(key, { error: 'Something went wrong.' }) }
  }, [entry, key, slots, draft, change])
  const blocked = disabled || !available || !key || slots <= 0 || Boolean(entry && !entry.error)
  async function start() {
    const record = window.threaddeckDesktop?.screenPrompt
    if (!record || blocked || (local.has(key) && !local.get(key)?.error)) return
    if (document.body.dataset.voiceCall || document.querySelector('.chat-capture')) {
      update(key, { error: 'Microphone in use.' }); return
    }
    document.body.dataset.screenRecording = 'true'
    update(key, {})
    try {
      const result = await record({ slots, accent: getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() })
      if (result && (result.v !== 1 || !result.text || !Array.isArray(result.files) || result.files.length > Math.min(8, slots))) throw new Error('Invalid screen recording')
      update(key, result ? { result } : undefined)
    } catch { update(key, { error: 'Something went wrong.' }) }
    finally { delete document.body.dataset.screenRecording }
  }
  useRecordingShortcut('screen', start)
  const button = available && key && <TooltipHint label="Record screen · Ctrl+Shift+R"><button className="chat-record-button" aria-label="Record screen" aria-keyshortcuts="Control+Shift+R" type="button" disabled={blocked} onClick={start}><MonitorDot size={17} aria-hidden="true" /></button></TooltipHint>
  const busy = Boolean(entry && !entry.error)
  const full = entry?.result && entry.result.files.length > slots
  const card = busy && <div className="chat-audio-notice" role="status">{full ? 'Remove attachments to fit the screenshots.' : entry?.sending ? 'Uploading screenshots…' : 'Recording or reviewing locally…'}</div>
  return { button, card, error: entry?.error, dismiss: () => update(key), busy }
}
