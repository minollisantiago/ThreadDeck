import { expect, it } from 'vitest'
import type { Session } from '../../shared/model'
import { allThreadWindow } from './thread-window'

const rows = (count: number): Session[] => Array.from({ length: count }, (_, i) => ({ id: `s-${String(i).padStart(4, '0')}`, title: `Thread ${i}`, projectId: 'p', threadId: String(100000000000000001n + BigInt(i)), guildId: null, status: 'idle', agentCount: 0, updatedAt: count - i }))
const none = new Set<string>()

it('keeps 35 protected and the newest 15 ordinary rows, not 60 rows', () => {
  const sessions = rows(65), protectedIds = new Set(sessions.slice(30).map(row => row.id))
  const result = allThreadWindow(sessions, protectedIds, none)
  expect(result).toHaveLength(50)
  expect(result.filter(row => protectedIds.has(row.id))).toHaveLength(35)
  expect(result.filter(row => !protectedIds.has(row.id))).toEqual(sessions.slice(0, 15))
})

it.each([50, 51, 55, 60, 65])('allows only protected overflow for %i protected threads', count => {
  const sessions = rows(count + 30), protectedRows = sessions.slice(30)
  const result = allThreadWindow(sessions, none, new Set(protectedRows.map(row => row.id)))
  expect(result).toEqual(protectedRows.slice(0, 60))
})

it('deduplicates overlapping flags and never mutates saved state or the inventory', () => {
  const sessions = rows(80), original = [...sessions]
  const pinned = new Set(sessions.slice(40, 75).map(row => row.id)), later = new Set(sessions.slice(50).map(row => row.id))
  const result = allThreadWindow(sessions, pinned, later)
  expect(result).toHaveLength(50)
  expect(new Set(result.map(row => row.id)).size).toBe(50)
  expect(result.filter(row => pinned.has(row.id) || later.has(row.id))).toHaveLength(40)
  expect(sessions).toEqual(original)
  expect(pinned.size).toBe(35)
  expect(later.size).toBe(30)
})

it('does not protect unread or working rows, and uses updated time rather than creation ID', () => {
  const sessions = rows(65).map(row => ({ ...row, responseAt: 100 }))
  sessions[64] = { ...sessions[64], status: 'working', agentCount: 1 }
  expect(allThreadWindow(sessions, none, none)).toEqual(sessions.slice(0, 50))
  const resumed = { ...sessions[64], updatedAt: 1_000 }
  const result = allThreadWindow([...sessions.slice(0, 64), resumed], none, none)
  expect(result[0]).toBe(resumed)
  expect(result).toHaveLength(50)
})

it('uses a stable tie-breaker and leaves short projects complete', () => {
  const sessions = rows(60).map(row => ({ ...row, updatedAt: 10 })).reverse()
  expect(allThreadWindow(sessions, none, none).map(row => row.id)).toEqual(rows(50).map(row => row.id))
  expect(allThreadWindow(rows(20), none, none)).toEqual(rows(20))
})

it('bounds membership for a 100k-row project without dropping saved flags', () => {
  const sessions = rows(100_000), pinned = new Set(sessions.slice(-65).map(row => row.id))
  const result = allThreadWindow(sessions, pinned, pinned)
  expect(result).toHaveLength(60)
  expect(result).toEqual(sessions.slice(-65, -5))
  expect(pinned.size).toBe(65)
})
