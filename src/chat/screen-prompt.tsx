import { useEffect, useSyncExternalStore, useState } from 'react'
import { MonitorDot } from 'lucide-react'
import { TooltipHint } from '../components/ui/tooltip'
import { chatFileSchema } from '../../shared/chat'
import { chatRequest } from './api'
import type { Draft } from './drafts'

type Result = { v: 1; text: string; files: { name: string; data: string }[] }
type Entry = { result?: Result; uploaded: Draft['files']; error?: string; sending?: boolean }
const local = new Map<string, Entry>()
const listeners = new Set<() => void>()
const subscribe = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f) } }
function update(key: string, entry?: Entry) {
  if (entry) local.set(key, entry); else local.delete(key)
  listeners.forEach(f => f())
}
export function screenDraft(key: string) { return local.get(key) }

// Only a Send/Queue action can cross the local boundary. Retain acknowledged
// files on failure so retry does not upload the same screenshot twice.
export async function prepareScreen(key: string, draft: Draft) {
  const entry = local.get(key)
  if (!entry?.result || entry.sending) throw new Error('Finish reviewing the recording first.')
  const { files, text } = entry.result
  const combined = [draft.text, text].filter(Boolean).join('\n\n')
  if (combined.length > 50_000 || draft.files.length + files.length > 10) throw new Error('Shorten the prompt or remove attachments.')
  if (draft.files.some(f => f.audioPrompt) || draft.text.trimStart().startsWith('/')) throw new Error('Send screen prompts separately from commands and audio prompts.')
  const pending = { ...entry, sending: true }
  update(key, pending)
  try {
    for (const image of files.slice(entry.uploaded.length)) {
      const bytes = Uint8Array.from(atob(image.data), c => c.charCodeAt(0))
      if (bytes.length > 10 * 1024 * 1024 || bytes[0] !== 255 || bytes[1] !== 216 || !/^screen-\d{2}-\d{6}ms\.jpg$/.test(image.name)) throw new Error('Invalid screen image')
      const file = await chatRequest(`files?name=${encodeURIComponent(image.name)}&owner=${encodeURIComponent(key)}`, chatFileSchema,
        { method: 'POST', headers: { 'Content-Type': 'application/octet-stream' }, body: bytes })
      entry.uploaded.push({ ...file, available: true, size: bytes.length })
    }
    return { text: combined, files: [...draft.files, ...entry.uploaded] }
  } finally { update(key, entry) }
}
export function clearScreen(key: string) { update(key) }

export function useScreenPrompt(owner: string | undefined, disabled: boolean, slots: number) {
  const key = owner || ''
  const entry = useSyncExternalStore(subscribe, () => local.get(key))
  const [available, setAvailable] = useState(false)
  useEffect(() => { void window.threaddeckDesktop?.screenPromptAvailable?.().then(setAvailable).catch(() => {}) }, [])
  const blocked = disabled || !available || !key || Boolean(entry && !entry.error)
  async function start() {
    const record = window.threaddeckDesktop?.screenPrompt
    if (!record || blocked || (local.has(key) && !local.get(key)?.error)) return
    if (document.body.dataset.voiceCall || document.querySelector('.chat-capture')) {
      update(key, { uploaded: [], error: 'Microphone in use.' }); return
    }
    document.body.dataset.screenRecording = 'true'
    update(key, { uploaded: [] })
    try {
      const result = await record({ slots, accent: getComputedStyle(document.documentElement).getPropertyValue('--accent').trim() })
      if (result && (result.v !== 1 || !result.text || !Array.isArray(result.files) || result.files.length > Math.min(8, slots))) throw new Error('Invalid screen recording')
      update(key, result ? { result, uploaded: [] } : undefined)
    } catch { update(key, { uploaded: [], error: 'Something went wrong.' }) }
    finally { delete document.body.dataset.screenRecording }
  }
  useEffect(() => {
    const shortcut = (e: KeyboardEvent) => {
      if (!blocked && !e.repeat && !e.isComposing && !e.defaultPrevented && e.ctrlKey && e.altKey && !e.shiftKey && !e.metaKey && !e.getModifierState('AltGraph') && e.code === 'KeyR') {
        e.preventDefault(); void start()
      }
    }
    window.addEventListener('keydown', shortcut)
    return () => window.removeEventListener('keydown', shortcut)
  })
  const button = available && key && <TooltipHint label="Record screen · Ctrl+Alt+R"><button className="chat-record-button" aria-label="Record screen" aria-keyshortcuts="Control+Alt+R" type="button" disabled={blocked} onClick={start}><MonitorDot size={17} aria-hidden="true" /></button></TooltipHint>
  const card = entry && !entry.error && <div className="chat-audio-notice" role="status">
    {entry.result ? <details><summary>Screen recording · {entry.result.files.length} images · Local until sent</summary><pre style={{ whiteSpace: 'pre-wrap', maxHeight: 160, overflow: 'auto' }}>{entry.result.text}</pre></details> : 'Recording or reviewing locally…'}
    {entry.result && <button type="button" disabled={entry.sending} onClick={() => update(key)}>Remove</button>}
  </div>
  return { button, card, error: entry?.error, dismiss: () => update(key), busy: Boolean(entry && !entry.result && !entry.error || entry?.sending), ready: Boolean(entry?.result) }
}
