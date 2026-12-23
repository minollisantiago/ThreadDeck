import { z } from 'zod'
import type { Session, Snapshot } from '../../shared/model'
import { snapshotStaleAfterMs } from '../../shared/update-timing'

export const dayMs = 86_400_000
export const cleanupSettingsSchema = z.object({ enabled: z.boolean(), days: z.number().int().min(1).max(36500) })
export const cleanupStateSchema = z.object({
  settings: cleanupSettingsSchema,
  hidden: z.record(z.string(), z.object({ activityAt: z.number(), hiddenAt: z.number() })),
  restored: z.record(z.string(), z.number()),
})
export type CleanupSettings = z.infer<typeof cleanupSettingsSchema>
export type CleanupState = z.infer<typeof cleanupStateSchema>
export const defaultCleanupState = (): CleanupState => ({ settings: { enabled: true, days: 30 }, hidden: {}, restored: {} })
export const cleanupKey = (session: Session) => `${session.projectId}:${session.threadId}`

export function protectedSession(session: Session, pinned: ReadonlySet<string>, later: ReadonlySet<string>, local: ReadonlySet<string>) {
  return pinned.has(session.id) || later.has(session.id) || local.has(session.id)
    || session.status !== 'idle' || session.agentCount > 0
}

export function reconcileCleanup(state: CleanupState, snapshot: Snapshot | null, now: number, pinned: ReadonlySet<string>, later: ReadonlySet<string>, local: ReadonlySet<string>, transportError = false): CleanupState {
  if (!snapshot) return state
  const hidden = { ...state.hidden }
  const reliable = !transportError && snapshot.health === 'connected' && snapshot.attentionAvailable && !snapshot.inventoryLimited
    && snapshot.lastSuccessAt !== null && now - snapshot.lastSuccessAt <= snapshotStaleAfterMs
  const cutoff = now - state.settings.days * dayMs
  for (const session of snapshot.projects.flatMap(project => project.sessions)) {
    const key = cleanupKey(session), activity = session.activityAt
    const protectedWork = protectedSession(session, pinned, later, local)
    const previous = hidden[key]
    // Known new work/attention and saved threads immediately resurface, even if
    // a later source check fails. Reading alone never changes the clock.
    if (protectedWork || session.cleanupProtected === true || previous && activity != null && activity > previous.activityAt) {
      delete hidden[key]; continue
    }
    const checked = session.cleanupCheckedAt
    const eligible = reliable && session.cleanupProtected === false && checked !== undefined
      && checked <= now && now - checked <= snapshotStaleAfterMs
      && activity != null && Number.isFinite(activity) && activity > 0 && activity <= now
    if (!previous && state.settings.enabled && eligible && Math.max(activity, state.restored[key] ?? 0) < cutoff) {
      hidden[key] = { activityAt: activity, hiddenAt: now }
    }
  }
  return JSON.stringify(hidden) === JSON.stringify(state.hidden) ? state : { ...state, hidden }
}

export function restoreSession(state: CleanupState, session: Session, now: number): CleanupState {
  const hidden = { ...state.hidden }, key = cleanupKey(session)
  delete hidden[key]
  return { ...state, hidden, restored: { ...state.restored, [key]: now } }
}
