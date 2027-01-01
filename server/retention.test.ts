import { afterEach, expect, it, vi } from 'vitest'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { randomUUID } from 'node:crypto'
import type { SessionTransferData } from '@opencode/client'
import type { RawSession, Source, Connection } from './source.ts'
import type { Session, Snapshot } from '../shared/model.ts'
import { defaultPolicy, policySchema, type Backup, type RetentionView } from '../shared/retention.ts'
import { Retention } from './retention.ts'

const clean: (() => void)[] = []
afterEach(() => { while (clean.length) clean.pop()!() })
const day = 86400000
function setup(overrides: Partial<Session> = {}) {
  const dir = mkdtempSync(path.join(tmpdir(),'td-cleanup-'))
  let now = 32 * day
  const root = { id: 'root', location: { directory: '/demo' }, time: { updated: day } }
  const child = { ...root, id: 'child', parentID: 'root' }
  const family = new Map<string,RawSession>([ ['root',root], ['child',child] ])
  const remove = vi.fn(async () => family.clear())
  const restored: string[] = [], blocked: string[] = []
  const connection: Connection = {
    recent: async () => ({ sessions: [...family.values()], limited:false }), active: async () => [], response:async () => null,
    get: async id => family.get(id) ?? null, children:async id => [...family.values()].filter(r => r.parentID === id),
    pending:async () => false, attention:async () => ({ input: [], permission: [] }),
    removeSession:remove, exportSession:async id => ({ info:family.get(id), messages:[] }) as unknown as SessionTransferData,
    importSession:async ({ info }) => { restored.push(info.id); return info.id },
  }
  const source:Source = { projects:async () => [{ directory:'/demo', guildId:null, channelId:'p' }], guild:async () => null,
    threads:async () => [{ sessionId:'root', threadId:'t' }], pendingThreads:async () => [], connect:async () => connection, async *events() {} }
  const read = ():Snapshot => ({ health:'connected', lastSuccessAt:now, checkedAt:now, attentionAvailable:true, inventoryLimited:false, message:null, cleanupAvailable:true,
    projects:[{ id:'p', name:'Project', directory:'/demo', sessions:[{ id:'root', threadId:'t', projectId:'p', title:'Hello', guildId:null, status:'idle', updatedAt:day, activityAt:day, agentCount:0, cleanupProtected:false, cleanupCheckedAt:now, ...overrides }] }] })
  const manager = new Retention(dir,source,{ read, refresh:async () => read() }, () => blocked, () => now)
  clean.push(() => { manager.close(); rmSync(dir,{recursive:true}) })
  const profile = randomUUID(), window = randomUUID()
  const sync = (protect: string[] = [], selected: string | null = null) => manager.run({ action:'sync', profile, window, selected, protected:protect }) as Promise<RetentionView>
  const direct = () => manager.run({ action:'previewThread', id:'root', projectId:'p', threadId:'t', window }) as Promise<{token:string;count:number}>
  const preview = () => manager.run({ action:'preview', id:'root', projectId:'p' }) as Promise<{token:string;count:number}>
  const execute = (token:string) => manager.run({action:'delete', token, confirmation:'DELETE'})
  return { manager, sync, preview, direct, execute, remove, family, restored, connection, blocked, advance:(days:number) => { now += days*day } }
}

it('deletes a visible, selected recent thread only after live checks and confirmation', async () => {
  const f = setup({ activityAt:32*day, cleanupProtected:true, cleanupNeedsCheck:true, cleanupCheckedAt:0 })
  expect((await f.sync([], 'root')).hidden).toEqual([])
  await expect(f.preview()).rejects.toThrow(/Hide/)
  const plan = await f.direct()
  expect(plan.count).toBe(2)
  expect(f.remove).not.toHaveBeenCalled()
  await f.execute(plan.token)
  expect(f.remove).toHaveBeenCalledWith('root')
  expect((await f.manager.run({action:'backups'}) as Backup[])[0].status).toBe('Deleted')
  await expect(f.execute(plan.token)).rejects.toThrow(/expired/)
})
it('keeps other windows, profile protections and queued work effective during direct removal', async () => {
  const f = setup()
  await f.sync(['root'], 'root')
  await expect(f.direct()).rejects.toThrow(/protected/)
  await f.sync([], 'root')
  const first = await f.direct()
  f.connection.pending = async id => id === 'child'
  await expect(f.execute(first.token)).rejects.toThrow(/queued/)
  f.connection.pending = async () => false
  const second = await f.direct()
  await f.manager.run({ action:'sync', window:randomUUID(), profile:randomUUID(), protected:[], selected:'root', detached:true })
  await expect(f.execute(second.token)).rejects.toThrow(/protected/)
  expect(f.remove).not.toHaveBeenCalled()
})
it('hides after 30 days, but never auto-removes without a project opt-in', async () => {
  const f = setup()
  expect((await f.sync()).hidden).toEqual(['root'])
  f.advance(50); expect((await f.sync()).due).toEqual(['root'])
  expect(f.remove).not.toHaveBeenCalled()
  expect(policySchema.safeParse({...defaultPolicy, deleteDays:30}).success).toBe(false)
  await f.manager.run({ action:'restore',ids:['root'] }); expect((await f.sync()).hidden).toEqual([])
})
it('respects the same inactivity clock and automatic project scope',async () => {
  const f = setup(); await f.sync()
  const policy = {...defaultPolicy, projectId:'p'}
  await expect(f.manager.run({ action:'policy', policy, revision:0, confirmation:'' })).rejects.toThrow()
  await f.manager.run({ action:'policy', policy, revision:0, confirmation:'DELETE' })
  f.advance(29); expect((await f.sync()).due).toEqual([])
  f.advance(0.1); await f.sync()
  await vi.waitFor(() => expect(f.remove).toHaveBeenCalledOnce())
  expect((await f.manager.run({action:'backups'}) as Backup[])[0].status).toBe('Deleted')
})
it('rechecks changed children, work and proposal protection after a frozen preview',async () => {
  const f = setup(); await f.sync()
  const first = await f.preview()
  f.family.set('child',{ ...f.family.get('child')!, metadata:{kimaki:{threadId:'other'}} })
  await expect(f.execute(first.token)).rejects.toThrow()
  f.family.delete('child'); const second = await f.preview()
  f.connection.pending = async () => true
  await expect(f.execute(second.token)).rejects.toThrow()
  f.blocked.push('root'); await expect(f.preview()).rejects.toThrow()
  expect(f.remove).not.toHaveBeenCalled()
})
it('exports all children before removal and recovers parent first, once',async () => {
  const f = setup(); await f.sync(); const plan = await f.preview()
  expect(plan.count).toBe(2); await f.execute(plan.token)
  await expect(f.execute(plan.token)).rejects.toThrow()
  const [copy] = await f.manager.run({action:'backups'}) as Backup[]
  expect(copy.status).toBe('Deleted')
  await f.manager.run({action:'recover',backup:copy.id})
  expect(f.restored).toEqual(['root','child'])
  await expect(f.manager.run({action:'recover',backup:copy.id})).rejects.toThrow()
})
it('rejects damaged exports and refuses to retry unknown delivery',async () => {
  const f = setup(); await f.sync(); const plan = await f.preview()
  f.remove.mockRejectedValueOnce(new Error('Timeout'))
  await expect(f.execute(plan.token)).rejects.toThrow(/uncertain/)
  await expect(f.preview()).rejects.toThrow()
  const [copy] = await f.manager.run({action:'backups'}) as Backup[]
  writeFileSync(copy.filename,'[]')
  await expect(f.manager.run({action:'recover',backup:copy.id})).rejects.toThrow(/integrity/)
  expect(f.restored).toEqual([])
})
