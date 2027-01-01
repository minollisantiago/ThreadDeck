import { afterEach, describe, expect, it, vi } from 'vitest'
import { Monitor, groupSessions, projectFor } from './monitor.ts'
import type { Connection, RawSession, Registration, Source, SourceEvent } from './source.ts'
import { rawSessionSchema } from './source.ts'
import { discordLinks } from '../shared/model.ts'

const project: Registration = { directory: '/projects/deck', channelId: '1561737628280164432', guildId: '1526236793048141935' }
const raw = (overrides: Partial<RawSession> = {}): RawSession => ({
  id: 'ses_root', title: 'A conversation', location: { directory: project.directory },
  time: { updated: 100 }, metadata: { kimaki: { channelId: project.channelId, threadId: '1561737719133114458' } },
  ...overrides,
})

describe('conversation grouping', () => {
  it('uses latest family work/idle time, including separately linked descendants, but never viewed time', () => {
    const root = rawSessionSchema.parse({ ...raw(), time: { updated: 100, idle: 150, viewed: 999 } })
    const child = raw({ id: 'child', parentID: root.id, time: { updated: 200, idle: 250 }, metadata: { kimaki: { threadId: '1561737719133114459' } } })
    const work = new Map([root, child].map(row => [row.id, { pending: false, checkedAt: 300 }]))
    const grouped = groupSessions([project], [child, root], new Set(), new Set(), new Set(), work)
    expect(grouped[0].sessions.find(row => row.id === root.id)).toMatchObject({ updatedAt: 100, activityAt: 250, cleanupProtected: false, cleanupCheckedAt: 300 })
    work.set(child.id, { pending: true, checkedAt: 300 })
    expect(groupSessions([project], [root, child], new Set(), new Set(), new Set(), work)[0].sessions.every(row => row.cleanupProtected)).toBe(true)
    work.set(child.id, { pending: false, checkedAt: 300 })
    expect(groupSessions([project], [root, child], new Set([child.id]), new Set(), new Set(), work)[0].sessions.every(row => row.cleanupProtected)).toBe(true)
  })
  it('fails closed on unknown inbox, missing ancestry, ambiguous owners and invalid activity', () => {
    expect(groupSessions([project], [raw()], new Set(), new Set(), new Set())[0].sessions[0]).toMatchObject({ cleanupProtected: true, cleanupNeedsCheck: true })
    const work = new Map([['ses_root', { pending: false, checkedAt: 300 }]])
    expect(groupSessions([project], [raw({ parentID: 'missing' })], new Set(), new Set(), new Set(), work)[0].sessions[0].cleanupProtected).toBe(true)
    expect(groupSessions([project], [raw({ time: { updated: NaN } })], new Set(), new Set(), new Set(), work)[0].sessions[0].activityAt).toBeNull()
    const ambiguous = groupSessions([project], [raw(), raw({ id: 'other' })], new Set(), new Set(), new Set(), work)[0].sessions[0]
    expect(ambiguous.cleanupProtected).toBe(true)
    expect(ambiguous.cleanupNeedsCheck).toBeFalsy()
  })
  it('exposes the root session model without substituting a delegated agent model', () => {
    const model = { id: 'fixture-model', providerID: 'provider', variant: 'high' }
    const child = raw({ id: 'ses_child', parentID: 'ses_root', metadata: undefined, model: { id: 'child-model', providerID: 'provider' } })
    expect(groupSessions([project], [raw({ model }), child], new Set(['ses_child']), new Set(), new Set())[0].sessions[0].model).toEqual(model)
  })
  it('does not mistake the previous successful outcome for completion while working', () => {
    const groups = groupSessions([project], [raw({ outcome: 'succeeded' })], new Set(['ses_root']), new Set(), new Set())
    expect(groups[0].sessions[0].status).toBe('working')
  })
  it('rolls active child agents into their parent thread without duplicate sessions', () => {
    const child = raw({ id: 'ses_child', parentID: 'ses_root', metadata: undefined })
    const groups = groupSessions([project], [raw(), child], new Set(['ses_child']), new Set(), new Set())
    expect(groups[0].sessions).toHaveLength(1)
    expect(groups[0].sessions[0]).toMatchObject({ id: 'ses_root', status: 'working', agentCount: 1 })
  })
  it('propagates confirmed child permission requests to the thread', () => {
    const child = raw({ id: 'ses_child', parentID: 'ses_root', metadata: undefined })
    expect(groupSessions([project], [raw(), child], new Set(['ses_child']), new Set(), new Set(['ses_child']))[0].sessions[0].status).toBe('permission')
  })
  it('keeps a fork with its own thread independent', () => {
    const fork = raw({ id: 'ses_fork', parentID: 'ses_root', metadata: { kimaki: { threadId: '1561737719133114459' } } })
    expect(groupSessions([project], [raw(), fork], new Set(['ses_fork']), new Set(), new Set())[0].sessions).toHaveLength(2)
  })
  it('uses channel association for worktrees outside the project directory', () => {
    expect(projectFor(raw({ location: { directory: '/elsewhere/worktree' } }), [project])).toEqual(project)
    expect(projectFor(raw({ metadata: undefined, location: { directory: '/projects/deck-other' } }), [project])).toBeUndefined()
  })
  it('hides archived conversations unless an agent is still running', () => {
    const archived = raw({ time: { updated: 100, archived: 90 } })
    expect(groupSessions([project], [archived], new Set(), new Set(), new Set())[0].sessions).toHaveLength(0)
    expect(groupSessions([project], [archived], new Set(['ses_root']), new Set(), new Set())[0].sessions).toHaveLength(1)
  })
  it('validates IDs before generating app and browser links', () => {
    expect(discordLinks({ guildId: project.guildId, threadId: '1561737719133114458' })?.app).toBe('discord://-/channels/1526236793048141935/1561737719133114458')
    expect(discordLinks({ guildId: 'javascript:bad', threadId: 'x' })).toBeNull()
  })
})

function fixture() {
  let now = 100_000
  const connection: Connection = {
    active: vi.fn(async () => ['ses_root']),
    recent: vi.fn(async () => ({ sessions: [raw()], limited: false })),
    get: vi.fn(async () => raw()),
    attention: vi.fn(async () => ({ input: [], permission: [] })),
    response: vi.fn(async () => null),
  }
  const source: Source = { events: async function* () {}, projects: vi.fn(async () => [project]), connect: vi.fn(async () => connection), guild: vi.fn(async () => project.guildId) }
  return { monitor: new Monitor(source, () => now), source, connection, advance: (milliseconds = 5_000) => { now += milliseconds } }
}

describe('monitor refresh', () => {
  it('publishes new channels immediately even when a refresh was already in flight', async () => {
    const { monitor, source } = fixture()
    const first = monitor.refresh()
    vi.mocked(source.projects).mockResolvedValue([project, { ...project, channelId: 'new', directory: '/projects/Orchard' }])
    await monitor.refreshProjects()
    await first
    expect(monitor.read().projects.some(p => p.name === 'Orchard')).toBe(true)
  })
  it('bounds cleanup inbox requests and gradually verifies unknown conversations', async () => {
    const { monitor, source, connection, advance } = fixture()
    advance(100 * 86_400_000)
    const rows = Array.from({ length: 70 }, (_, index) => raw({ id: `ses_${index}`, metadata: { kimaki: { threadId: String(1561737719133114400n + BigInt(index)) } } }))
    vi.mocked(connection.active).mockResolvedValue([])
    vi.mocked(connection.recent).mockResolvedValue({ sessions: rows, limited: false })
    source.pendingThreads = vi.fn(async () => [])
    connection.pending = vi.fn(async () => false)
    const first = await monitor.refresh()
    expect(connection.pending).toHaveBeenCalledTimes(32)
    expect(first.projects[0].sessions.filter(row => !row.cleanupProtected)).toHaveLength(32)
    advance(30_000)
    const second = await monitor.refresh()
    expect(connection.pending).toHaveBeenCalledTimes(64)
    expect(second.projects[0].sessions.filter(row => !row.cleanupProtected)).toHaveLength(64)
  })
  it('checks durable inbox and bridge submissions before allowing cleanup, including failures', async () => {
    const { monitor, source, connection, advance } = fixture()
    advance(100 * 86_400_000)
    vi.mocked(connection.active).mockResolvedValue([])
    source.pendingThreads = vi.fn(async () => [])
    connection.pending = vi.fn(async () => false)
    expect((await monitor.refresh()).projects[0].sessions[0].cleanupProtected).toBe(false)
    vi.mocked(source.pendingThreads).mockResolvedValue(['1561737719133114458'])
    advance(30_000)
    expect((await monitor.refresh()).projects[0].sessions[0].cleanupProtected).toBe(true)
    vi.mocked(source.pendingThreads).mockResolvedValue([])
    vi.mocked(connection.pending).mockResolvedValue(true)
    advance(30_000)
    expect((await monitor.refresh()).projects[0].sessions[0].cleanupProtected).toBe(true)
    vi.mocked(connection.pending).mockRejectedValue(new Error('Inbox unavailable'))
    advance(30_000)
    expect((await monitor.refresh()).projects[0].sessions[0].cleanupProtected).toBe(true)
    vi.mocked(connection.pending).mockResolvedValue(false)
    vi.mocked(source.pendingThreads).mockRejectedValue(new Error('Old bridge'))
    advance(30_000)
    const unavailable = await monitor.refresh()
    expect(unavailable.cleanupAvailable).toBe(false)
    expect(unavailable.projects[0].sessions[0].cleanupProtected).toBe(true)
  })
  it('uses authoritative Kimaki links for legacy sessions without OpenCode metadata, including after hydration', async () => {
    const { monitor, source, connection, advance } = fixture()
    const legacy = raw({ metadata: undefined })
    source.threads = vi.fn(async () => [{ threadId: '1561737719133114458', sessionId: legacy.id }])
    vi.mocked(connection.recent).mockResolvedValue({ sessions: [legacy], limited: false })
    vi.mocked(connection.get).mockResolvedValue(legacy)
    vi.mocked(connection.active).mockResolvedValue([])
    expect((await monitor.refresh()).projects[0].sessions[0]).toMatchObject({ id: legacy.id, threadId: '1561737719133114458' })
    advance()
    expect((await monitor.refresh()).projects[0].sessions).toHaveLength(1)
    expect(source.threads).toHaveBeenCalledTimes(1)
    vi.mocked(source.threads).mockRejectedValue(new Error('bridge offline'))
    const degraded = await monitor.refresh(true)
    expect(degraded.projects[0].sessions).toHaveLength(1)
    expect(degraded.inventoryLimited).toBe(true)
  })
  it('fetches completion metadata for settled threads and caches it until the session changes', async () => {
    const { monitor, connection, advance } = fixture()
    vi.mocked(connection.active).mockResolvedValue([])
    vi.mocked(connection.response).mockResolvedValue(90)
    expect((await monitor.refresh()).projects[0].sessions[0].responseAt).toBe(90)
    advance(); await monitor.refresh()
    expect(connection.response).toHaveBeenCalledTimes(1)
    vi.mocked(connection.recent).mockResolvedValue({ sessions: [raw({ time: { updated: 200 } })], limited: false })
    vi.mocked(connection.response).mockResolvedValue(190)
    advance()
    expect((await monitor.refresh(true)).projects[0].sessions[0].responseAt).toBe(190)
    expect(connection.response).toHaveBeenCalledTimes(2)
  })
  it('does not fetch completion metadata while agents are working', async () => {
    const { monitor, connection } = fixture()
    await monitor.refresh()
    expect(connection.response).not.toHaveBeenCalled()
  })
  it('retries failed completion checks without losing live status', async () => {
    const { monitor, connection, advance } = fixture()
    vi.mocked(connection.active).mockResolvedValue([])
    vi.mocked(connection.response).mockRejectedValueOnce(new Error('Unavailable')).mockResolvedValue(90)
    const first = await monitor.refresh()
    expect(first.health).toBe('connected')
    expect(first.projects[0].sessions[0].responseAt).toBeNull()
    advance(30_000)
    expect((await monitor.refresh()).projects[0].sessions[0].responseAt).toBe(90)
  })
  it('resolves missing guild IDs through the supported URL lookup and caches them', async () => {
    const { monitor, source, advance } = fixture()
    vi.mocked(source.projects).mockResolvedValue([{ ...project, guildId: null }])
    expect((await monitor.refresh()).projects[0].sessions[0].guildId).toBe(project.guildId)
    advance(); await monitor.refresh()
    expect(source.guild).toHaveBeenCalledTimes(1)
  })
  it('keeps the last snapshot stale rather than converting working threads to idle on failure', async () => {
    const { monitor, connection, advance } = fixture()
    const first = await monitor.refresh()
    vi.mocked(connection.active).mockRejectedValueOnce(new Error('offline'))
    advance()
    const next = await monitor.refresh()
    expect(next.health).toBe('stale')
    expect(next.lastSuccessAt).toBe(first.lastSuccessAt)
    expect(next.projects[0].sessions[0].status).toBe('working')
  })
  it('recovers after a source failure and avoids repeating discovery and inventory every poll', async () => {
    const { monitor, source, connection, advance } = fixture()
    await monitor.refresh(); advance(); await monitor.refresh()
    expect(source.projects).toHaveBeenCalledTimes(1)
    expect(connection.recent).toHaveBeenCalledTimes(1)
    expect(connection.active).toHaveBeenCalledTimes(2)
    vi.mocked(connection.active).mockRejectedValueOnce(new Error('offline'))
    advance(); await monitor.refresh(); advance()
    expect((await monitor.refresh()).health).toBe('connected')
  })
  it('fetches working sessions independently of the bounded inventory', async () => {
    const { monitor, connection } = fixture()
    vi.mocked(connection.recent).mockResolvedValueOnce({ sessions: [], limited: true })
    expect((await monitor.refresh()).projects[0].sessions[0].status).toBe('working')
    expect(connection.get).toHaveBeenCalledWith('ses_root')
  })
  it('does not lose verified working state when optional attention checks fail', async () => {
    const { monitor, connection } = fixture()
    vi.mocked(connection.attention).mockRejectedValueOnce(new Error('not supported'))
    const result = await monitor.refresh()
    expect(result.health).toBe('connected')
    expect(result.attentionAvailable).toBe(false)
    expect(result.projects[0].sessions[0].status).toBe('working')
  })
  it('coalesces concurrent refreshes', async () => {
    const { monitor, connection } = fixture()
    await Promise.all([monitor.refresh(), monitor.refresh()])
    expect(connection.active).toHaveBeenCalledTimes(1)
  })
  it('does not drop an explicit full refresh behind in-flight work', async () => {
    const { monitor, connection } = fixture()
    let release!: (ids: string[]) => void
    vi.mocked(connection.active).mockImplementationOnce(() => new Promise(resolve => { release = resolve }))
    const current = monitor.refresh()
    const first = monitor.refresh(true), second = monitor.refresh(true)
    // Project discovery precedes the active-session request.
    await vi.waitFor(() => expect(release).toBeTypeOf('function'))
    release([])
    await Promise.all([current, first, second])
    expect(connection.active).toHaveBeenCalledTimes(2)
    expect(connection.recent).toHaveBeenCalledTimes(2)
  })
  it('refreshes a renamed session by identity without another inventory sweep', async () => {
    const { monitor, connection } = fixture()
    vi.mocked(connection.active).mockResolvedValue([])
    await monitor.refresh()
    vi.mocked(connection.get).mockResolvedValue(raw({ title: 'New title' }))
    await monitor.refreshSession('ses_root')
    expect(monitor.read().projects[0].sessions[0].title).toBe('New title')
    expect(connection.get).toHaveBeenCalledTimes(1)
    expect(connection.recent).toHaveBeenCalledTimes(1)
  })
  it('does not rehydrate idle history on quiet status refreshes', async () => {
    const { monitor, connection, advance } = fixture()
    vi.mocked(connection.active).mockResolvedValue([])
    const history = Array.from({ length: 1_000 }, (_, i) => raw({ id: `ses_${i}`, metadata: { kimaki: { channelId: project.channelId, threadId: String(1561737719133114458n + BigInt(i)) } } }))
    vi.mocked(connection.recent).mockResolvedValue({ sessions: history, limited: false })
    await monitor.refresh(); advance(); await monitor.refresh()
    expect(monitor.read().projects[0].sessions).toHaveLength(1_000)
    expect(connection.recent).toHaveBeenCalledTimes(1)
    expect(connection.get).not.toHaveBeenCalled()
    expect(connection.response).toHaveBeenCalledTimes(1_000)
    expect(connection.attention).toHaveBeenCalledTimes(1)
  })
  it('refreshes a settled session and its cached parent even without a completion event', async () => {
    const { monitor, connection, advance } = fixture()
    const child = raw({ id: 'ses_child', parentID: 'ses_root', metadata: undefined })
    vi.mocked(connection.active).mockResolvedValue(['ses_child'])
    vi.mocked(connection.get).mockImplementation(async id => id === child.id ? child : raw({ time: { updated: 200 } }))
    await monitor.refresh()
    expect(monitor.read().projects[0].sessions[0].agentCount).toBe(1)
    vi.mocked(connection.active).mockResolvedValue([])
    vi.mocked(connection.response).mockResolvedValue(190)
    vi.mocked(connection.get).mockClear()
    advance(); await monitor.refresh()
    expect(connection.get).toHaveBeenCalledWith('ses_child')
    expect(connection.get).toHaveBeenCalledWith('ses_root')
    expect(monitor.read().projects[0].sessions[0]).toMatchObject({ agentCount: 0, responseAt: 190, updatedAt: 200 })
  })
  it('treats a confirmed missing session as deletion rather than making all status stale', async () => {
    const { monitor, connection, advance } = fixture()
    await monitor.refresh()
    vi.mocked(connection.active).mockResolvedValue([])
    vi.mocked(connection.get).mockResolvedValue(null)
    advance()
    expect((await monitor.refresh()).health).toBe('connected')
    expect(monitor.read().projects[0].sessions).toHaveLength(0)
  })
})

describe('live monitoring', () => {
  let monitor: Monitor | undefined
  afterEach(() => { monitor?.stop(); vi.useRealTimers() })

  function liveFixture() {
    const fixtureValue = fixture()
    monitor = fixtureValue.monitor
    let emit: ((event: SourceEvent) => void) | undefined
    fixtureValue.source.events = async function* (signal) {
      yield { type: 'server.connected' }
      while (!signal.aborted) {
        const event = await new Promise<SourceEvent | null>(resolve => {
          const abort = () => resolve(null)
          signal.addEventListener('abort', abort, { once: true })
          emit = event => { signal.removeEventListener('abort', abort); resolve(event) }
        })
        if (!event) break
        yield event
      }
    }
    return { ...fixtureValue, emit: async (type: string, sessionID?: string) => { emit?.({ type, ...(sessionID && { data: { sessionID } }) }); await Promise.resolve(); await Promise.resolve() } }
  }

  it('publishes refreshes and supports unsubscribing', async () => {
    const { monitor } = fixture()
    const listener = vi.fn(), unsubscribe = monitor.subscribe(listener)
    await monitor.refresh()
    expect(listener).toHaveBeenCalledWith(monitor.read())
    unsubscribe(); await monitor.refresh()
    expect(listener).toHaveBeenCalledTimes(1)
  })

  it('coalesces lifecycle bursts, ignores token deltas and immediately rediscovers new idle threads', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    monitor.start(); monitor.start()
    await vi.advanceTimersByTimeAsync(150)
    expect(connection.active).toHaveBeenCalledTimes(1)
    await emit('session.text.delta'); await emit('session.step.streamed')
    await vi.advanceTimersByTimeAsync(200)
    expect(connection.active).toHaveBeenCalledTimes(1)
    await emit('session.created'); await emit('session.renamed'); await emit('permission.asked')
    await vi.advanceTimersByTimeAsync(150)
    expect(connection.active).toHaveBeenCalledTimes(2)
    expect(connection.recent).toHaveBeenCalledTimes(2)
    monitor.stop()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(connection.active).toHaveBeenCalledTimes(2)
  })

  it('publishes an agent rename immediately without changing response/read identity', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    vi.mocked(connection.active).mockResolvedValue([])
    vi.mocked(connection.response).mockResolvedValue(90)
    monitor.start()
    await vi.advanceTimersByTimeAsync(150)
    const before = monitor.read().projects[0].sessions[0]
    vi.mocked(connection.get).mockResolvedValue(raw({ title: 'Agent renamed this', time: { updated: 200 } }))
    const listener = vi.fn()
    monitor.subscribe(listener)
    await emit('session.renamed', 'ses_root')
    await vi.advanceTimersByTimeAsync(150)
    const after = monitor.read().projects[0].sessions[0]
    expect(after.title).toBe('Agent renamed this')
    expect(after.id).toBe(before.id)
    expect(after.threadId).toBe(before.threadId)
    expect(after.responseAt).toBe(before.responseAt)
    expect(listener).toHaveBeenCalledWith(monitor.read())
  })

  it('refreshes the model indicator immediately when a session model is selected', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    vi.mocked(connection.get).mockResolvedValue(raw({ model: { id: 'first-model', providerID: 'provider' } }))
    monitor.start()
    await vi.advanceTimersByTimeAsync(150)
    expect(monitor.read().projects[0].sessions[0].model?.id).toBe('first-model')
    vi.mocked(connection.get).mockResolvedValue(raw({ model: { id: 'second-model', providerID: 'provider' } }))
    await emit('session.model.selected')
    await vi.advanceTimersByTimeAsync(150)
    expect(monitor.read().projects[0].sessions[0].model?.id).toBe('second-model')
  })
  it('reconciles periodically even with no events', async () => {
    vi.useFakeTimers()
    const { monitor, connection, advance } = liveFixture()
    monitor.start()
    await vi.advanceTimersByTimeAsync(30_150)
    expect(connection.active).toHaveBeenCalledTimes(2)
    expect(connection.recent).toHaveBeenCalledTimes(1)
    advance(300_000)
    await vi.advanceTimersByTimeAsync(30_000)
    expect(connection.recent).toHaveBeenCalledTimes(2)
  })

  it('refreshes only an identified event target instead of sweeping idle history', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    vi.mocked(connection.active).mockResolvedValue([])
    const other = raw({ id: 'ses_other', metadata: { kimaki: { channelId: project.channelId, threadId: '1561737719133114459' } } })
    vi.mocked(connection.recent).mockResolvedValue({ sessions: [raw(), other], limited: false })
    monitor.start(); await vi.advanceTimersByTimeAsync(150)
    vi.mocked(connection.get).mockResolvedValue({ ...other, title: 'Updated old thread' })
    await emit('session.renamed', 'ses_other')
    await vi.advanceTimersByTimeAsync(150)
    expect(connection.recent).toHaveBeenCalledTimes(1)
    expect(connection.get).toHaveBeenCalledTimes(1)
    expect(connection.get).toHaveBeenCalledWith('ses_other')
    expect(monitor.read().projects[0].sessions.find(session => session.id === other.id)?.title).toBe('Updated old thread')
  })

  it('removes identified deletions without fetching the deleted session or rescanning inventory', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    vi.mocked(connection.active).mockResolvedValue([])
    monitor.start(); await vi.advanceTimersByTimeAsync(150)
    await emit('session.deleted', 'ses_root'); await vi.advanceTimersByTimeAsync(150)
    expect(monitor.read().projects[0].sessions).toHaveLength(0)
    expect(connection.get).not.toHaveBeenCalled()
    expect(connection.recent).toHaveBeenCalledTimes(1)
  })
  it('restores an unarchived conversation by identity rather than waiting for a full sweep', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    vi.mocked(connection.active).mockResolvedValue([])
    vi.mocked(connection.recent).mockResolvedValue({ sessions: [raw({ time: { updated: 100, archived: 90 } })], limited: false })
    monitor.start(); await vi.advanceTimersByTimeAsync(150)
    expect(monitor.read().projects[0].sessions).toHaveLength(0)
    vi.mocked(connection.get).mockResolvedValue(raw({ time: { updated: 200 } }))
    await emit('session.unarchived', 'ses_root'); await vi.advanceTimersByTimeAsync(150)
    expect(monitor.read().projects[0].sessions).toHaveLength(1)
    expect(connection.get).toHaveBeenCalledTimes(1)
    expect(connection.recent).toHaveBeenCalledTimes(1)
  })

  it('does not lose event targets received during an in-flight refresh', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    vi.mocked(connection.active).mockResolvedValue([])
    monitor.start(); await vi.advanceTimersByTimeAsync(150)
    let release!: (row: RawSession) => void
    vi.mocked(connection.get).mockImplementationOnce(() => new Promise(resolve => { release = resolve }))
      .mockResolvedValue(raw({ title: 'Newer rename' }))
    await emit('session.renamed', 'ses_root'); await vi.advanceTimersByTimeAsync(150)
    await emit('session.renamed', 'ses_root')
    release(raw({ title: 'Older rename' })); await vi.advanceTimersByTimeAsync(200)
    expect(monitor.read().projects[0].sessions[0].title).toBe('Newer rename')
    expect(connection.recent).toHaveBeenCalledTimes(1)
  })

  it('runs a follow-up refresh when events arrive during an in-flight refresh', async () => {
    vi.useFakeTimers()
    const { monitor, connection, emit } = liveFixture()
    let release!: (ids: string[]) => void
    vi.mocked(connection.active).mockImplementationOnce(() => new Promise(resolve => { release = resolve }))
    monitor.start()
    await vi.advanceTimersByTimeAsync(150)
    await emit('session.created')
    release(['ses_root'])
    await vi.advanceTimersByTimeAsync(200)
    expect(connection.active).toHaveBeenCalledTimes(2)
    expect(connection.recent).toHaveBeenCalledTimes(2)
  })

  it('rediscovers and resubscribes after stream failures', async () => {
    vi.useFakeTimers()
    const { monitor, source, connection } = fixture()
    const events = vi.fn(async function* () { throw new Error('offline') })
    source.events = events
    // Ensure cleanup also covers this fixture.
    try {
      monitor.start()
      await vi.advanceTimersByTimeAsync(3_200)
      expect(events).toHaveBeenCalledTimes(3)
      expect(connection.active).toHaveBeenCalledTimes(3)
    } finally { monitor.stop() }
  })
})
