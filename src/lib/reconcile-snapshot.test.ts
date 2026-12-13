import { expect, it } from 'vitest'
import { snapshotSchema, type Session } from '../../shared/model'
import { reconcileSnapshot } from './reconcile-snapshot'

const session: Session = { id: 'one', title: 'First', projectId: 'project', threadId: '100000000000000001', guildId: null, status: 'idle', updatedAt: 100, agentCount: 0, model: { id: 'model', providerID: 'provider', variant: 'high' } }
const snapshot = () => snapshotSchema.parse({ health: 'connected', checkedAt: 123, lastSuccessAt: 123, attentionAvailable: true, inventoryLimited: false, message: null, projects: [{ id: 'project', name: 'Project', directory: '/fixture', sessions: [session, { ...session, id: 'two' }] }, { id: 'other', name: 'Other', directory: '/other', sessions: [] }] })

it('reuses a completely unchanged validated snapshot and does not mutate inputs', () => {
  const before = snapshot(), next = snapshot(), pristine = structuredClone(next)
  expect(reconcileSnapshot(null, next)).toBe(next)
  expect(reconcileSnapshot(before, next)).toBe(before)
  expect(next).toEqual(pristine)
})

it('preserves freshness and health metadata while retaining inventory', () => {
  const before = snapshot(), after = { ...snapshot(), checkedAt: 456, lastSuccessAt: 456, health: 'stale' as const, message: 'Offline' }
  const result = reconcileSnapshot(before, after)
  expect(result).toEqual(after)
  expect(result.projects).toBe(before.projects)
})

it.each<Partial<Session>>([
  { title: 'Renamed' }, { status: 'working' }, { agentCount: 2 }, { responseAt: 234 }, { guildId: '100000000000000002' },
  { threadId: '100000000000000003' }, { updatedAt: 999 }, { projectId: 'different' },
  { model: { id: 'other', providerID: 'provider', variant: 'high' } },
  { model: { id: 'model', providerID: 'other', variant: 'high' } },
  { model: { id: 'model', providerID: 'provider', variant: 'low' } }, { model: undefined },
])('detects a session change without relying on updatedAt: %j', patch => {
  const before = snapshot(), after = snapshot()
  after.projects[0].sessions[0] = { ...after.projects[0].sessions[0], ...patch }
  const result = reconcileSnapshot(before, after)
  expect(result).toEqual(after)
  expect(result.projects[0].sessions[0]).not.toBe(before.projects[0].sessions[0])
  expect(result.projects[0].sessions[1]).toBe(before.projects[0].sessions[1])
  expect(result.projects[1]).toBe(before.projects[1])
})

it('keeps authoritative order, additions, deletions and project metadata changes', () => {
  const before = snapshot(), after = snapshot()
  after.projects.reverse()
  after.projects[1].sessions.reverse()
  after.projects[1].name = 'Renamed project'
  after.projects[1].directory = '/moved'
  after.projects[1].sessions.push({ ...session, id: 'new' })
  let result = reconcileSnapshot(before, after)
  expect(result).toEqual(after)
  expect(result.projects[0]).toBe(before.projects[1])
  expect(result.projects[1].sessions[0]).toBe(before.projects[0].sessions[1])
  const deleted = structuredClone(after)
  deleted.projects.splice(0, 1)
  deleted.projects[0].sessions.splice(0, 2)
  result = reconcileSnapshot(result, deleted)
  expect(result.projects).toHaveLength(1)
  expect(result.projects[0].sessions.map(s => s.id)).toEqual(['new'])
})
