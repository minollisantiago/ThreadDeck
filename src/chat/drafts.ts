import { useEffect, useRef, useState } from 'react'
import { z } from 'zod'
import { chatFileSchema, modelChoiceSchema } from '../../shared/chat'
import { chatRequest, jsonRequest } from './api'

export const draftFileSchema = chatFileSchema.extend({ available: z.boolean().optional(), size: z.number().int().nonnegative().optional() })
const schema = z.object({ text: z.string(), anchor: z.number().int().nonnegative(), head: z.number().int().nonnegative(), revision: z.string(), files: z.array(draftFileSchema), initialModel: modelChoiceSchema.nullable().optional() })
export type Draft = z.infer<typeof schema> & { beforeScreen?: string }
export function localScreen(file: Draft['files'][number]) { return file.id.startsWith('local-screen:') }
// Never autosave the editable recording or submit temporary IDs to the upload lease API.
function serialize({ beforeScreen, ...draft }: Draft) {
  const text = beforeScreen ?? draft.text
  return JSON.stringify({ ...draft, text, anchor: Math.min(text.length, draft.anchor), head: Math.min(text.length, draft.head), files: draft.files.filter(file => !localScreen(file)) })
}
const cache = new Map<string, Draft>()
const syncedOwners = new Set<string>()
let sync = Promise.resolve()
function syncDraft(owner: string) {
  const work = sync.then(() => chatRequest('files/drafts', z.object({ ok: z.boolean() }), jsonRequest({ owner, ids: stored(owner).files.map(file => file.id) })))
  sync = work.then(() => {}, () => {})
  return work
}
const empty = (): Draft => ({ text: '', anchor: 0, head: 0, revision: '', files: [] })
function stored(key: string) {
  try { const parsed = schema.safeParse(JSON.parse(localStorage.getItem(key) || 'null')); return parsed.success ? parsed.data : empty() } catch { return empty() }
}
export function useDraft(id: string) {
  const key = `threaddeck:chat-draft:v1:${id}`
  const [draft, setDraft] = useState<Draft>(() => cache.get(key) || { ...stored(key), files: stored(key).files.map(file => ({ ...file, available: false })) })
  const [conflict, setConflict] = useState(false), [storageError, setStorageError] = useState(false)
  const [attachmentSyncError, setAttachmentSyncError] = useState(false)
  const current = useRef(draft), revision = useRef(draft.revision)
  const persisted = useRef(true)
  const selectionDirty = useRef(false)
  function save(patch: Partial<Draft>, force = false) {
    const next = { ...current.current, ...patch }
    if (!next.text) delete next.beforeScreen
    if (!force && Object.entries(patch).every(([field, value]) => current.current[field as keyof Draft] === value)) return
    if (!force && next.text === current.current.text && next.files === current.current.files && next.initialModel === current.current.initialModel) {
      // The DOM/editor owns the active selection. Keep it available to submit,
      // expansion and navigation without invalidating React or writing per key.
      current.current = next; cache.set(key, next); selectionDirty.current = true
      return
    }
    selectionDirty.current = false
    if (current.current.files.length || next.files.length) syncedOwners.add(key)
    if (!force && stored(key).revision !== revision.current) {
      persisted.current = false
      current.current = next; setDraft(next); cache.set(key, next); setConflict(true); return
    }
    next.revision = crypto.randomUUID()
    try { localStorage.setItem(key, serialize(next)); persisted.current = true; setStorageError(false) } catch { persisted.current = false; setStorageError(true) }
    revision.current = next.revision; current.current = next; cache.set(key, next); setDraft(next); setConflict(false)
  }
  function reload() { const next = stored(key); selectionDirty.current = false; persisted.current = true; revision.current = next.revision; current.current = next; cache.set(key, next); setDraft(next); setConflict(false) }
  useEffect(() => {
    const checkpoint = () => {
      if (!selectionDirty.current || !persisted.current || stored(key).revision !== revision.current) return
      // Selection-only persistence keeps the content revision: moving the caret
      // is not a competing content edit in another window.
      try { localStorage.setItem(key, serialize(current.current)); selectionDirty.current = false }
      catch { setStorageError(true) }
    }
    const hidden = () => { if (document.hidden) checkpoint() }
    window.addEventListener('blur', checkpoint, true)
    window.addEventListener('pagehide', checkpoint)
    document.addEventListener('visibilitychange', hidden)
    return () => { checkpoint(); window.removeEventListener('blur', checkpoint, true); window.removeEventListener('pagehide', checkpoint); document.removeEventListener('visibilitychange', hidden) }
  }, [key])
  useEffect(() => {
    const changed = (event: StorageEvent) => { if (event.key === key || event.key === null) setConflict(stored(key).revision !== revision.current) }
    window.addEventListener('storage', changed); return () => window.removeEventListener('storage', changed)
  }, [key])
  useEffect(() => {
    if (stored(key).files.length) syncedOwners.add(key)
    if (!syncedOwners.has(key)) return
    let active = true
    const update = async () => {
      if (!persisted.current || conflict) return
      try {
        await syncDraft(key)
        if (!active) return
        setAttachmentSyncError(false)
        // Once the server releases the last file, there's nothing left to refresh.
        if (!draft.files.length) {
          syncedOwners.delete(key)
          clearInterval(timer)
        }
      } catch { if (active) setAttachmentSyncError(true) }
    }
    const timer = setInterval(update, 30_000)
    void update()
    return () => { active = false; clearInterval(timer) }
  }, [key, draft.files, conflict])
  return { draft: current.current, owner: key, current, save, conflict, storageError, attachmentSyncError, keep: () => save({}, true), reload }
}
