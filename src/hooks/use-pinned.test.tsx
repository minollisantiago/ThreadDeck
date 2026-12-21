// @vitest-environment jsdom
import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it } from 'vitest'
import type { Project } from '../../shared/model'
import { usePinned } from './use-pinned'
import { StrictMode } from 'react'

afterEach(() => { cleanup(); localStorage.clear() })
const project: Project = { id: 'project', name: 'Project', directory: '/project', sessions: [{ id: 'session', projectId: 'project', threadId: 'thread', guildId: null, title: 'Idle thread', status: 'idle', agentCount: 0, updatedAt: 1 }] }
it('persists pins by project and thread and restores them after remount', () => {
  const first = renderHook(() => usePinned([project]))
  act(() => first.result.current.togglePin(project.sessions[0]))
  expect(first.result.current.pinned.has('session')).toBe(true)
  first.unmount()
  const next = renderHook(() => usePinned([{ ...project, sessions: [{ ...project.sessions[0], id: 'restored-session' }] }]))
  expect(next.result.current.pinned.has('restored-session')).toBe(true)
  act(() => next.result.current.togglePin({ ...project.sessions[0], id: 'restored-session' }))
  expect(next.result.current.pinned.size).toBe(0)
  expect(JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!)).toEqual([])
})
it('syncs pin changes from another tab and tolerates malformed storage', () => {
  localStorage.setItem('threaddeck:pinned-threads', 'invalid')
  const hook = renderHook(() => usePinned([project]))
  expect(hook.result.current.pinned.size).toBe(0)
  act(() => {
    localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(['project:thread']))
    window.dispatchEvent(new StorageEvent('storage', { key: 'threaddeck:pinned-threads' }))
  })
  expect(hook.result.current.pinned.has('session')).toBe(true)
})

const sessions = Array.from({ length: 24 }, (_, i) => ({ ...project.sessions[0], id: `session-${i}`, threadId: `thread-${i}`, projectId: i < 12 ? 'project' : 'other' }))
const projects = [project, { ...project, id: 'other' }].map(p => ({ ...p, sessions: sessions.filter(s => s.projectId === p.id) }))
it('limits pins to ten per project, including rapid batched additions in StrictMode', () => {
  const hook = renderHook(() => usePinned(projects), { wrapper: StrictMode })
  act(() => { for (const session of sessions) hook.result.current.togglePin(session) })
  expect(hook.result.current.pinned.size).toBe(20)
  expect(hook.result.current.pinned.has('session-10')).toBe(false)
  expect(hook.result.current.pinned.has('session-22')).toBe(false)
  for (const p of projects) expect(p.sessions.filter(s => hook.result.current.pinned.has(s.id))).toHaveLength(10)
  expect(hook.result.current.pinLimitReached).toBe(true)
  expect(JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!)).toHaveLength(20)
  act(() => hook.result.current.dismissPinLimit())
  expect(hook.result.current.pinLimitReached).toBe(false)
  act(() => hook.result.current.togglePin(sessions[0]))
  act(() => hook.result.current.togglePin(sessions[10]))
  expect(hook.result.current.pinned.size).toBe(20)
  expect(hook.result.current.pinned.has('session-10')).toBe(true)
  expect(hook.result.current.pinLimitReached).toBe(false)
})

it('counts unresolved saved pins, deduplicates storage and preserves legacy pins while blocking additions', () => {
  const keys = sessions.map(s => `${s.projectId}:${s.threadId}`)
  localStorage.setItem('threaddeck:pinned-threads', JSON.stringify([...keys, keys[0]]))
  const hook = renderHook(() => usePinned([project]))
  act(() => hook.result.current.togglePin(project.sessions[0]))
  expect(hook.result.current.pinLimitReached).toBe(true)
  expect(JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!)).toEqual(keys)
  act(() => hook.result.current.togglePin(sessions[0]))
  expect(JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!)).toHaveLength(23)
})

it('enforces the limit after another window synchronizes its saved pins', () => {
  const hook = renderHook(() => usePinned(projects))
  act(() => {
    localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(sessions.slice(0, 10).map(s => `${s.projectId}:${s.threadId}`)))
    window.dispatchEvent(new StorageEvent('storage', { key: 'threaddeck:pinned-threads' }))
  })
  act(() => hook.result.current.togglePin(sessions[10]))
  expect(hook.result.current.pinned.size).toBe(10)
  expect(hook.result.current.pinLimitReached).toBe(true)
  act(() => hook.result.current.dismissPinLimit())
  act(() => hook.result.current.togglePin(sessions[12]))
  expect(hook.result.current.pinned.size).toBe(11)
  expect(hook.result.current.pinned.has('session-12')).toBe(true)
  expect(hook.result.current.pinLimitReached).toBe(false)
})

it('does not count another project with a similar ID toward the limit', () => {
  localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(Array.from({ length: 10 }, (_, i) => `project-other:thread-${i}`)))
  const hook = renderHook(() => usePinned([project]))
  act(() => hook.result.current.togglePin(project.sessions[0]))
  expect(hook.result.current.pinned.has('session')).toBe(true)
  expect(hook.result.current.pinLimitReached).toBe(false)
  expect(JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!)).toHaveLength(11)
})
