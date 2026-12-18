import type { Session } from '../../shared/model'

export const allThreadLimit = 30
export const pinnedThreadLimit = 10

// Membership is independent of display ordering and unread/live status. Saved
// Later/pinned threads occupy the normal budget, without overflow slots.
export function allThreadWindow(sessions: readonly Session[], pinned: ReadonlySet<string>, later: ReadonlySet<string>): Session[] {
  if (sessions.length <= allThreadLimit) return [...sessions]
  const newest = (a: Session, b: Session) => b.updatedAt - a.updatedAt || a.id.localeCompare(b.id)
  const protectedRows: Session[] = [], ordinary: Session[] = []
  for (const session of sessions) (pinned.has(session.id) || later.has(session.id) ? protectedRows : ordinary).push(session)
  const retained = protectedRows.sort(newest).slice(0, allThreadLimit)
  const remaining = Math.max(0, allThreadLimit - retained.length)
  return [...retained, ...ordinary.sort(newest).slice(0, remaining)]
}
