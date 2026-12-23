import { describe, expect, it } from 'vitest'
import type { Session, Snapshot } from '../../shared/model'
import { cleanupKey, cleanupSettingsSchema, dayMs, defaultCleanupState, reconcileCleanup, restoreSession } from './session-cleanup'

const now = 100 * dayMs
const row = (patch: Partial<Session> = {}): Session => ({ id: 'one', projectId: 'p', threadId: 't', guildId: null, title: 'Old thread', updatedAt: dayMs, activityAt: dayMs, cleanupProtected: false, cleanupCheckedAt: now, status: 'idle', agentCount: 0, ...patch })
const snapshot = (session = row(), patch: Partial<Snapshot> = {}): Snapshot => ({ projects: [{ id: 'p', name: 'Project', directory: '/p', sessions: [session] }], health: 'connected', checkedAt: now, lastSuccessAt: now, attentionAvailable: true, inventoryLimited: false, message: null, ...patch })
const empty = new Set<string>()
const run = (session = row(), state = defaultCleanupState(), patch: Partial<Snapshot> = {}, pinned = empty, later = empty, local = empty, time = now) => reconcileCleanup(state, snapshot(session, patch), time, pinned, later, local)

describe('automatic conversation cleanup', () => {
  it('defaults to automatic hiding after 30 elapsed days, with a strict cutoff', () => {
    expect(defaultCleanupState().settings).toEqual({ enabled: true, days: 30 })
    expect(run(row({ activityAt: now - 30 * dayMs })).hidden).toEqual({})
    expect(run(row({ activityAt: now - 30 * dayMs - 1 })).hidden[cleanupKey(row())]).toBeTruthy()
    expect(run(row({ activityAt: now - 30 * dayMs + 1 })).hidden).toEqual({})
  })
  it.each(['working', 'input', 'permission', 'error'] as const)('protects %s regardless of age', status => {
    expect(run(row({ status })).hidden).toEqual({})
  })
  it('exempts pins, Later, selected sessions, drafts and pending local submissions', () => {
    const saved = new Set(['one'])
    expect(run(row(), undefined, {}, saved).hidden).toEqual({})
    expect(run(row(), undefined, {}, empty, saved).hidden).toEqual({})
    expect(run(row(), undefined, {}, empty, empty, saved).hidden).toEqual({})
    expect(run(row({ agentCount: 1 })).hidden).toEqual({})
    expect(run(row({ cleanupProtected: true })).hidden).toEqual({})
  })
  it.each([null, undefined, NaN, Infinity, 0, -1, now + 1])('fails closed on invalid/unknown activity %s', activityAt => {
    expect(run(row({ activityAt })).hidden).toEqual({})
  })
  it('fails closed on missing, stale or future work checks and degraded inventories', () => {
    for (const cleanupCheckedAt of [undefined, 0, now + 1]) expect(run(row({ cleanupCheckedAt })).hidden).toEqual({})
    expect(run(row({ cleanupProtected: undefined })).hidden).toEqual({})
    for (const patch of [{ health: 'stale' as const }, { health: 'disconnected' as const }, { attentionAvailable: false }, { inventoryLimited: true }, { lastSuccessAt: 0 }]) expect(run(row(), undefined, patch).hidden).toEqual({})
    expect(reconcileCleanup(defaultCleanupState(), snapshot(), now, empty, empty, empty, true).hidden).toEqual({})
  })
  it('hides reversibly without changing the snapshot, and reads do not extend the clock', () => {
    const source = snapshot(), original = structuredClone(source)
    const hidden = reconcileCleanup(defaultCleanupState(), source, now, empty, empty, empty)
    expect(source).toEqual(original)
    expect(run(row(), hidden)).toBe(hidden)
    const restored = restoreSession(hidden, row(), now)
    expect(restored.hidden).toEqual({})
    expect(run(row(), restored).hidden).toEqual({})
    expect(run(row({ cleanupCheckedAt: now + 30 * dayMs }), restored, { lastSuccessAt: now + 30 * dayMs }, empty, empty, empty, now + 30 * dayMs).hidden).toEqual({})
    expect(run(row({ cleanupCheckedAt: now + 30 * dayMs + 1 }), restored, { lastSuccessAt: now + 30 * dayMs + 1 }, empty, empty, empty, now + 30 * dayMs + 1).hidden[cleanupKey(row())]).toBeTruthy()
  })
  it('resurfaces new work, pending work and newly saved conversations', () => {
    const hidden = run()
    expect(run(row({ activityAt: now }), hidden).hidden).toEqual({})
    expect(run(row({ cleanupProtected: true }), hidden).hidden).toEqual({})
    expect(run(row(), hidden, {}, new Set(['one'])).hidden).toEqual({})
  })
  it('supports disabling, preserves existing hidden records, and changes the threshold', () => {
    const disabled = { ...defaultCleanupState(), settings: { enabled: false, days: 30 } }
    expect(run(row(), disabled).hidden).toEqual({})
    const hidden = run()
    expect(run(row(), { ...hidden, settings: disabled.settings }).hidden).toEqual(hidden.hidden)
    expect(run(row({ activityAt: now - 10 * dayMs }), { ...defaultCleanupState(), settings: { enabled: true, days: 5 } }).hidden[cleanupKey(row())]).toBeTruthy()
    for (const days of [0, -1, 1.5, NaN, Infinity, 36501, '30']) expect(cleanupSettingsSchema.safeParse({ enabled: true, days }).success).toBe(false)
    expect(cleanupSettingsSchema.safeParse({ enabled: true, days: 1 }).success).toBe(true)
  })
})
