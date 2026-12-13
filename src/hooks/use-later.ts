import { createContext, useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { Project, Session } from '../../shared/model'

const storageKey = 'threaddeck:later-threads'
const eventName = 'threaddeck:later-changed'
const key = (session: Session) => `${session.projectId}:${session.threadId ?? session.id}`
function load(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(storageKey) || '[]')
    if (Array.isArray(value) && value.every(item => typeof item === 'string')) return value
  } catch { /* Saving for later remains available in memory. */ }
  return []
}
export const LaterSessions = createContext<{ later: ReadonlySet<string>; toggleLater: (session: Session) => void } | null>(null)

export function useLater(projects: Project[]) {
  const [keys, setKeys] = useState(load)
  useEffect(() => {
    const sync = () => { const next = load(); setKeys(previous => JSON.stringify(previous) === JSON.stringify(next) ? previous : next) }
    const storage = (event: StorageEvent) => { if (event.key === storageKey || event.key === null) sync() }
    window.addEventListener(eventName, sync); window.addEventListener('storage', storage)
    return () => { window.removeEventListener(eventName, sync); window.removeEventListener('storage', storage) }
  }, [])
  const toggleLater = useCallback((session: Session) => {
    setKeys(previous => {
      const next = previous.includes(key(session)) ? previous.filter(item => item !== key(session)) : [...previous, key(session)]
      return next
    })
  }, [])
  const previousKeys = useRef(keys)
  useEffect(() => {
    if (previousKeys.current === keys) return
    previousKeys.current = keys
    try { localStorage.setItem(storageKey, JSON.stringify(keys)); window.dispatchEvent(new Event(eventName)) } catch { /* Optional local preference. */ }
  }, [keys, previousKeys])
  const candidate = useMemo(() => {
    const stored = new Set(keys)
    return new Set(projects.flatMap(project => project.sessions.filter(session => stored.has(key(session))).map(session => session.id)))
  }, [projects, keys])
  const previous = useRef(candidate)
  const later = previous.current.size === candidate.size && [...candidate].every(id => previous.current.has(id)) ? previous.current : candidate
  previous.current = later
  return useMemo(() => ({ later, toggleLater }), [later, toggleLater])
}
