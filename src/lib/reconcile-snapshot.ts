import type { Snapshot } from '../../shared/model'

function shallowEqual<T extends object>(before: T, after: T) {
  const keys = Object.keys(before) as (keyof T)[]
  return keys.length === Object.keys(after).length && keys.every(key => Object.is(before[key], after[key]))
}
function retainArray<T>(before: T[], after: T[]) {
  return before.length === after.length && before.every((item, index) => item === after[index]) ? before : after
}

// Call only after schema validation. Compare every validated field, not just
// timestamps: titles, model changes and deletions can arrive without a new time.
export function reconcileSnapshot(before: Snapshot | null, after: Snapshot): Snapshot {
  if (!before) return after
  const previousProjects = new Map(before.projects.map(project => [project.id, project]))
  const projects = retainArray(before.projects, after.projects.map(project => {
    const previous = previousProjects.get(project.id)
    if (!previous) return project
    const previousSessions = new Map(previous.sessions.map(session => [session.id, session]))
    const sessions = retainArray(previous.sessions, project.sessions.map(session => {
      const old = previousSessions.get(session.id)
      if (!old) return session
      const model = old.model && session.model && shallowEqual(old.model, session.model) ? old.model : session.model
      const next = model === session.model ? session : { ...session, model }
      return shallowEqual(old, next) ? old : next
    }))
    const next = { ...project, sessions }
    return shallowEqual(previous, next) ? previous : next
  }))
  const next = { ...after, projects }
  return shallowEqual(before, next) ? before : next
}
