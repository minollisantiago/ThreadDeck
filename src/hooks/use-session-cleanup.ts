import { useCallback, useEffect, useMemo, useState } from 'react'
import type { Session, Snapshot } from '../../shared/model'
import { cleanupKey, cleanupSettingsSchema, cleanupStateSchema, defaultCleanupState, reconcileCleanup, restoreSession, type CleanupSettings, type CleanupState } from '../lib/session-cleanup'

const storageKey = 'threaddeck:session-cleanup:v1', eventName = 'threaddeck:cleanup-changed'
function load(): CleanupState {
  const raw = localStorage.getItem(storageKey)
  return raw === null ? defaultCleanupState() : cleanupStateSchema.parse(JSON.parse(raw))
}

export function useSessionCleanup(snapshot: Snapshot | null, now: number, pinned: ReadonlySet<string>, later: ReadonlySet<string>, selected: string | null, transportError: boolean) {
  const [error, setError] = useState('')
  const [state, setState] = useState(() => {
    try { return load() } catch { return { ...defaultCleanupState(), settings: { enabled: false, days: 30 } } }
  })
  const save = useCallback((change: (value: CleanupState) => CleanupState) => {
    try {
      // Read at the write boundary so another window's restores/settings survive.
      const previous = load(), next = change(previous)
      if (next !== previous) localStorage.setItem(storageKey, JSON.stringify(next))
      setState(current => JSON.stringify(current) === JSON.stringify(next) ? current : next); setError('')
      if (next !== previous) window.dispatchEvent(new Event(eventName))
    } catch { setError('Cleanup is paused because local preferences could not be saved. Enable local storage and try again.') }
  }, [])
  useEffect(() => {
    const sync = () => { try { setState(load()) } catch { setError('Cleanup preferences are unavailable. Automatic cleanup is paused.') } }
    const storage = (event: StorageEvent) => { if (event.key === storageKey || event.key === null) sync() }
    window.addEventListener(eventName, sync); window.addEventListener('storage', storage)
    return () => { window.removeEventListener(eventName, sync); window.removeEventListener('storage', storage) }
  }, [])
  const minute = Math.floor(now / 60_000)
  useEffect(() => {
    if (error) return
    const local = new Set<string>(selected ? [selected] : [])
    try {
      for (const session of snapshot?.projects.flatMap(project => project.sessions) ?? []) {
        const draft = JSON.parse(localStorage.getItem(`threaddeck:chat-draft:v1:${session.id}`) || 'null')
        if (draft?.text?.trim() || draft?.files?.length || localStorage.getItem(`threaddeck:chat-operation:${session.id}`)) local.add(session.id)
      }
    } catch { setError('Cleanup is paused because draft or pending-work protections could not be read.'); return }
    save(previous => reconcileCleanup(previous, snapshot, now, pinned, later, local, transportError))
  }, [snapshot, minute, pinned, later, selected, state.settings.enabled, state.settings.days, transportError, error, save])
  const hidden = useMemo(() => new Set((snapshot?.projects.flatMap(project => project.sessions) ?? [])
    .filter(session => state.hidden[cleanupKey(session)] && !pinned.has(session.id) && !later.has(session.id)
      && session.id !== selected && session.status === 'idle' && session.agentCount === 0 && session.cleanupProtected !== true
      && !(session.activityAt != null && session.activityAt > state.hidden[cleanupKey(session)].activityAt))
    .map(session => session.id)), [snapshot, state.hidden, pinned, later, selected])
  const settings = useCallback((value: CleanupSettings) => save(previous => ({ ...previous, settings: cleanupSettingsSchema.parse(value) })), [save])
  const restore = useCallback((session: Session) => save(previous => restoreSession(previous, session, Date.now())), [save])
  return { hidden, settings: state.settings, setSettings: settings, restore, error }
}
