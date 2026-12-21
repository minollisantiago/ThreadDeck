import { createContext, useCallback, useEffect, useMemo, useReducer, useRef } from 'react'
import type { Project, Session } from '../../shared/model'
import { pinnedThreadLimit } from '../lib/thread-window'

const storageKey = 'threaddeck:pinned-threads'
const eventName = 'threaddeck:pins-changed'
const key = (session: Session) => `${session.projectId}:${session.threadId}`
function load(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(storageKey) || '[]')
    if (Array.isArray(value) && value.every(item => typeof item === 'string')) return [...new Set(value)]
  } catch { /* Pinning remains available in memory if storage is unavailable. */ }
  return []
}
export const PinnedSessions = createContext<{ pinned: ReadonlySet<string>; togglePin: (session: Session) => void } | null>(null)

type PinState = { keys: string[]; pinLimitReached: boolean }
type PinAction = { type: 'toggle'; key: string; projectId: string } | { type: 'sync'; keys: string[] } | { type: 'dismiss' }
function reducePins(state: PinState, action: PinAction): PinState {
  if (action.type === 'dismiss') return { ...state, pinLimitReached: false }
  if (action.type === 'sync') return JSON.stringify(state.keys) === JSON.stringify(action.keys) ? state : { ...state, keys: action.keys }
  if (state.keys.includes(action.key)) return { ...state, keys: state.keys.filter(item => item !== action.key) }
  const projectPins = state.keys.filter(item => item.startsWith(`${action.projectId}:`)).length
  if (projectPins >= pinnedThreadLimit) return { ...state, pinLimitReached: true }
  return { ...state, keys: [...state.keys, action.key] }
}

export function usePinned(projects: Project[]) {
  const [{ keys, pinLimitReached }, dispatch] = useReducer(reducePins, undefined, () => ({ keys: load(), pinLimitReached: false }))
  useEffect(() => {
    const sync = () => dispatch({ type: 'sync', keys: load() })
    const storage = (event: StorageEvent) => { if (event.key === storageKey || event.key === null) sync() }
    window.addEventListener(eventName, sync); window.addEventListener('storage', storage)
    return () => { window.removeEventListener(eventName, sync); window.removeEventListener('storage', storage) }
  }, [])
  const togglePin = useCallback((session: Session) => {
    dispatch({ type: 'toggle', key: key(session), projectId: session.projectId })
  }, [])
  const dismissPinLimit = useCallback(() => dispatch({ type: 'dismiss' }), [])
  useEffect(() => {
    try { localStorage.setItem(storageKey, JSON.stringify(keys)); window.dispatchEvent(new Event(eventName)) } catch { /* Optional local preference. */ }
  }, [keys])
  const candidate = useMemo(() => {
    const stored = new Set(keys)
    return new Set(projects.flatMap(project => project.sessions.filter(session => stored.has(key(session))).map(session => session.id)))
  }, [projects, keys])
  const previous = useRef(candidate)
  const pinned = previous.current.size === candidate.size && [...candidate].every(id => previous.current.has(id)) ? previous.current : candidate
  previous.current = pinned
  return useMemo(() => ({ pinned, togglePin, pinLimitReached, dismissPinLimit }), [pinned, togglePin, pinLimitReached, dismissPinLimit])
}
