import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Snapshot } from '../../shared/model'
import type { RetentionCommand, RetentionView } from '../../shared/retention'
import { cleanupKey, cleanupStateSchema } from '../lib/session-cleanup'

// Shared by this window's retention heartbeat and its thread actions only.
export const retentionWindow = crypto.randomUUID()

export function hasLocalWork(id: string) {
  const draft = JSON.parse(localStorage.getItem(`threaddeck:chat-draft:v1:${id}`) || 'null')
  return Boolean(draft?.text?.trim() || draft?.files?.length || localStorage.getItem(`threaddeck:chat-operation:${id}`))
}

export async function retentionRequest<T>(command: RetentionCommand): Promise<T> {
  const response = await fetch('/api/retention', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(command),
  })
  const value = await response.json()
  if (!response.ok) throw new Error(value.error || 'Retention service unavailable')
  return value
}

export function useRetention(
  snapshot: Snapshot | null,
  selected: string | null,
  pinned: ReadonlySet<string>,
  later: ReadonlySet<string>,
  unread: ReadonlySet<string>,
  offline: boolean,
  detached = false,
) {
  const [view, setView] = useState<RetentionView>()
  const [error, setError] = useState('')
  const serial = useRef(0)
  const update = useCallback(async (command: RetentionCommand) => {
    const ticket = ++serial.current
    const response = await retentionRequest<RetentionView>(command)
    if (ticket === serial.current) {
      setView(response)
      setError('')
    }
  }, [])
  useEffect(() => {
    if (!snapshot?.retentionAvailable || offline || snapshot.health !== 'connected' || snapshot.inventoryLimited)
      return
    async function sync() {
      try {
        const key = 'threaddeck:retention-profile'
        const profile = localStorage.getItem(key) ?? crypto.randomUUID()
        if (!localStorage.getItem(key)) localStorage.setItem(key, profile)
        const protectedIds = new Set([...pinned, ...later, ...unread])
        const sessions = snapshot!.projects.flatMap((p) => p.sessions)
        for (const session of sessions) if (hasLocalWork(session.id)) protectedIds.add(session.id)
        const legacy = localStorage.getItem('threaddeck:session-cleanup:v1')
        const old = legacy && cleanupStateSchema.parse(JSON.parse(legacy))
        await update({
          action: 'sync',
          profile,
          window: retentionWindow,
          protected: [...protectedIds],
          selected,
          detached,
          migration:
            old && !detached
              ? {
                  ...old.settings,
                  restored: old.restored,
                  hidden: sessions
                    .filter((s) => old.hidden[cleanupKey(s)]?.activityAt === s.activityAt)
                    .map((s) => s.id),
                }
              : undefined,
        })
      } catch {
        setError('Cannot sync local protections. Check storage and the ThreadDeck connection.')
      }
    }
    void sync()
    const timer = setInterval(sync, 30_000)
    return () => clearInterval(timer)
  }, [snapshot, pinned, later, unread, selected, offline, update, detached])
  const hidden = useMemo(
    () =>
      new Set(
        view?.hidden.filter((id) => !pinned.has(id) && !later.has(id) && !unread.has(id) && id !== selected),
      ),
    [view, pinned, later, unread, selected],
  )
  return { view, hidden, update, error }
}
