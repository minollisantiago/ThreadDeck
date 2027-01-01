import path from 'node:path'
import { inventoryReconciliationIntervalMs, reconciliationIntervalMs } from '../shared/update-timing.ts'
import type { Project, Session, Snapshot } from '../shared/model.ts'
import type { Connection, RawSession, Registration, Source, SourceEvent } from './source.ts'

function relevantEvent(type: string) {
  return type.startsWith('form.') || type.startsWith('permission.')
    || /^session\.(created|deleted|forked|moved|renamed|archived|unarchived|metadata\.updated|model\.selected|agent\.selected|status|idle|inbox\..+|execution\.(started|succeeded|failed|interrupted))$/.test(type)
}

// Limit simultaneous requests without dropping active sessions from the result.
async function mapLimit<T, R>(items: T[], fn: (item: T) => Promise<R>): Promise<R[]> {
  const result: R[] = new Array(items.length)
  let index = 0
  await Promise.all(Array.from({ length: Math.min(4, items.length) }, async () => {
    for (;;) {
      const current = index++
      if (current >= items.length) return
      result[current] = await fn(items[current])
    }
  }))
  return result
}

function projectResolver(projects: Registration[]) {
  const channels = new Map(projects.map(project => [project.channelId, project]))
  const roots = projects.map(project => ({ project, root: path.resolve(project.directory) })).sort((a, b) => b.root.length - a.root.length)
  const directories = new Map<string, Registration | undefined>()
  return (session: RawSession) => {
    const channel = session.metadata?.kimaki?.channelId
    if (channel) return channels.get(channel)
    const directory = path.resolve(session.location.directory)
    if (!directories.has(directory)) directories.set(directory, roots.find(({ root }) => directory === root || directory.startsWith(root + path.sep))?.project)
    return directories.get(directory)
  }
}

export function projectFor(session: RawSession, projects: Registration[]) { return projectResolver(projects)(session) }

export function groupSessions(
  registrations: Registration[], sessions: RawSession[], active: Set<string>,
  inputs: Set<string>, permissions: Set<string>,
  work?: Map<string, { pending: boolean; checkedAt: number }>,
): Project[] {
  const groups = registrations.map(p => ({
    id: p.channelId, name: path.basename(p.directory), directory: p.directory, sessions: [] as Session[],
  }))
  const resolveProject = projectResolver(registrations)
  const groupsById = new Map(groups.map(group => [group.id, group]))
  const byId = new Map(sessions.map(s => [s.id, s]))
  const threads = new Map<string, { session: RawSession; agents: Set<string>; input: boolean; permission: boolean; activity: number | null; protected: boolean; checkedAt: number }>()
  function owner(raw: RawSession) {
    let current = raw
    const seen = new Set<string>()
    // Native child agents belong to their conversation; btw forks have their own thread.
    while (current.parentID && byId.has(current.parentID) && !seen.has(current.id)) {
      seen.add(current.id)
      const parent = byId.get(current.parentID)!
      const ownThread = current.metadata?.kimaki?.threadId
      if (ownThread && ownThread !== parent.metadata?.kimaki?.threadId) break
      current = parent
    }
    return current
  }
  for (const raw of sessions) {
    const root = owner(raw), thread = root.metadata?.kimaki?.threadId
    if (!thread || !/^\d{17,20}$/.test(thread)) continue
    if (!threads.has(thread)) threads.set(thread, { session: root, agents: new Set(), input: false, permission: false, activity: 0, protected: false, checkedAt: Infinity })
    const entry = threads.get(thread)!
    const evidence = work?.get(raw.id)
    entry.activity = entry.activity !== null && Number.isFinite(raw.time.updated) && raw.time.updated > 0 ? Math.max(entry.activity, raw.time.updated, raw.time.idle ?? 0) : null
    entry.protected ||= entry.session.id !== root.id || !!evidence?.pending || raw.outcome === 'failed' || Boolean(raw.parentID && !byId.has(raw.parentID))
    entry.checkedAt = Math.min(entry.checkedAt, evidence?.checkedAt ?? 0)
    if (active.has(raw.id)) entry.agents.add(raw.id)
    entry.input ||= inputs.has(raw.id)
    entry.permission ||= permissions.has(raw.id)
  }
  // Separately linked descendants keep their own row, but their work still
  // protects an ancestor conversation. Fold independently of inventory order.
  const byRoot = new Map([...threads.values()].map(entry => [entry.session.id, entry]))
  for (const raw of sessions) {
    let current: RawSession | undefined = raw
    const seen = new Set<string>()
    while (current?.parentID && !seen.has(current.id)) {
      seen.add(current.id)
      current = byId.get(current.parentID)
      if (!current) break
      const entry = byRoot.get(current.id), evidence = work?.get(raw.id)
      if (!entry) continue
      entry.activity = entry.activity !== null && Number.isFinite(raw.time.updated) && raw.time.updated > 0 ? Math.max(entry.activity, raw.time.updated, raw.time.idle ?? 0) : null
      entry.protected ||= !!evidence?.pending || active.has(raw.id) || inputs.has(raw.id) || permissions.has(raw.id) || raw.outcome === 'failed' || seen.has(current.id)
      entry.checkedAt = Math.min(entry.checkedAt, evidence?.checkedAt ?? 0)
    }
  }
  for (const { session: raw, agents, input, permission, activity, protected: protectedWork, checkedAt } of threads.values()) {
    if (raw.time.archived && !agents.size) continue
    const project = resolveProject(raw)
    const group = project && groupsById.get(project.channelId)
    if (!group || !project) continue
    const blocked = protectedWork || agents.size > 0 || input || permission
    group.sessions.push({
      id: raw.id, projectId: group.id, title: raw.title || 'Untitled session',
      threadId: raw.metadata!.kimaki!.threadId!, guildId: project.guildId,
      updatedAt: raw.time.updated, agentCount: agents.size,
      activityAt: activity, cleanupProtected: blocked || !checkedAt,
      // Recent sessions skip background inbox checks. Only this case can be
      // resolved by an on-demand check; never override a known protection.
      ...(!checkedAt && !blocked && { cleanupNeedsCheck: true }),
      cleanupCheckedAt: Number.isFinite(checkedAt) ? checkedAt : 0,
      ...(raw.model && { model: raw.model }),
      status: permission ? 'permission' : input ? 'input'
        : agents.size ? 'working' : raw.outcome === 'failed' ? 'error' : 'idle',
    })
  }
  // Stable by creation ID, not continually changing activity timestamps.
  for (const group of groups) group.sessions.sort((a, b) => b.id.localeCompare(a.id))
  return groups.sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id))
}

export class Monitor {
  private listeners = new Set<(snapshot: Snapshot) => void>()
  private stopWatching: (() => void) | undefined
  private registrations: Registration[] = []
  private registrationTime = -Infinity
  private inventory = new Map<string, RawSession>()
  private recentTime = -Infinity
  private changed = new Set<string>()
  private deleted = new Set<string>()
  private activeIds = new Set<string>()
  private attention = new Map<string, { checkedAt: number; input: string[]; permission: string[] }>()
  private limited = false
  private links = new Map<string, string>()
  private guilds = new Map<string, { guildId: string | null; checkedAt: number }>()
  private endpoint: Connection | undefined
  private responses = new Map<string, { updatedAt: number; responseAt: number | null }>()
  private work = new Map<string, { pending: boolean; checkedAt: number }>()
  private pending: Promise<Snapshot> | undefined
  private fullRequested = false
  private snapshot: Snapshot = {
    projects: [], health: 'disconnected', checkedAt: 0, lastSuccessAt: null,
    attentionAvailable: false, inventoryLimited: false, message: 'Connecting to local services…',
  }
  constructor(private source: Source, private clock = Date.now) {}

  read() { return this.snapshot }
  subscribe(listener: (snapshot: Snapshot) => void) {
    this.listeners.add(listener)
    return () => { this.listeners.delete(listener) }
  }

  // One shared upstream subscription, independent of the number of dashboard windows.
  start() {
    if (this.stopWatching) return
    const controller = new AbortController()
    let timer: ReturnType<typeof setTimeout> | undefined
    let running = false, dirty = false, inventory = false
    const schedule = (full = false, wait = 150) => {
      if (controller.signal.aborted) return
      dirty = true; inventory ||= full
      if (timer || running) return
      timer = setTimeout(() => { timer = undefined; void run() }, wait)
    }
    const run = async () => {
      running = true; dirty = false
      const full = inventory; inventory = false
      // A manual refresh may already be in progress. Do not lose invalidation behind it.
      if (this.pending) await this.pending
      if (!controller.signal.aborted) await this.refresh(full)
      running = false
      if (dirty) schedule()
    }
    const reconcile = setInterval(() => schedule(), reconciliationIntervalMs)
    const watch = async () => {
      let backoff = 1_000
      while (!controller.signal.aborted) {
        try {
          for await (const event of this.source.events(controller.signal)) {
            if (controller.signal.aborted) break
            if (event.type === 'server.connected') { backoff = 1_000; schedule(true) }
            else if (relevantEvent(event.type)) schedule(this.invalidate(event))
          }
        } catch { /* Rediscover the service and credentials on the next attempt. */ }
        if (controller.signal.aborted) break
        schedule(true)
        await new Promise<void>(resolve => {
          const finish = () => {
            clearTimeout(retry)
            controller.signal.removeEventListener('abort', finish)
            resolve()
          }
          const retry = setTimeout(finish, backoff)
          controller.signal.addEventListener('abort', finish, { once: true })
        })
        backoff = Math.min(backoff * 2, 30_000)
      }
    }
    this.stopWatching = () => {
      controller.abort(); clearTimeout(timer); clearInterval(reconcile)
    }
    schedule(true, 0)
    void watch()
  }

  stop() { this.stopWatching?.(); this.stopWatching = undefined }

  // Return true only when the event cannot be reconciled by session identity.
  private invalidate(event: SourceEvent) {
    const id = event.data?.sessionID
    if (!id) return true
    if (event.type === 'session.deleted') { this.changed.delete(id); this.deleted.add(id) }
    else { this.deleted.delete(id); this.changed.add(id) }
    return false
  }

  refresh(full = false): Promise<Snapshot> {
    if (this.pending) {
      if (!full) return this.pending
      this.fullRequested = true
      return this.pending.then(() => {
        if (this.fullRequested) { this.fullRequested = false; return this.refresh(true) }
        return this.pending ?? this.snapshot
      })
    }
    if (full) this.recentTime = -Infinity
    this.pending = this.update().then(snapshot => {
      for (const listener of this.listeners) listener(snapshot)
      return snapshot
    }).finally(() => { this.pending = undefined })
    return this.pending
  }

  async refreshProjects() {
    // An in-flight project listing may have started before registration.
    if (this.pending) await this.pending
    this.registrationTime = -Infinity
    return this.refresh(true)
  }

  refreshSession(id: string) {
    this.changed.add(id)
    return this.pending ? this.pending.then(() => this.refresh()) : this.refresh()
  }

  private async update(): Promise<Snapshot> {
    const now = this.clock()
    // Swap queues before awaiting: events during this refresh belong to the next
    // pass, and must not be cleared when this pass publishes its snapshot.
    const changed = this.changed, deleted = this.deleted
    this.changed = new Set(); this.deleted = new Set()
    try {
      if (now - this.registrationTime >= 60_000) {
        this.registrations = await this.source.projects()
        this.registrationTime = now
      }
      // Re-discover on each refresh so service restarts and rotated credentials recover.
      this.endpoint = await this.source.connect()
      const activeIds = await this.endpoint.active()
      const resolveProject = projectResolver(this.registrations)
      const changedDirectories = new Set([...changed, ...deleted, ...this.activeIds, ...activeIds].flatMap(id => {
        const row = this.inventory.get(id)
        return row ? [row.location.directory] : []
      }))
      if (now - this.recentTime >= inventoryReconciliationIntervalMs) {
        const page = await this.endpoint.recent()
        // Only complete sweeps may remove entries. Bounded/legacy sources can
        // augment the index, but omission must never be interpreted as deletion.
        this.inventory = new Map([...(page.limited ? this.inventory.values() : []), ...page.sessions].map(row => [row.id, row]))
        this.limited = page.limited; this.recentTime = now
        if (this.source.threads) {
          try { this.links = new Map((await this.source.threads()).map(row => [row.sessionId, row.threadId])) }
          catch { this.limited = true } // Retain known links; metadata-only discovery is incomplete for legacy sessions.
        }
      }
      const sessions = new Map<string, RawSession>()
      const remember = (row: RawSession) => {
        const threadId = this.links.get(row.id)
        sessions.set(row.id, threadId ? { ...row, metadata: { ...row.metadata, kimaki: { ...row.metadata?.kimaki, threadId } } } : row)
      }
      for (const row of this.inventory.values()) if (!deleted.has(row.id)) remember(row)
      // Refresh running sessions, sessions that just settled, and explicit event
      // targets. Historical idle rows are served from the metadata index.
      const refreshIds = new Set([...activeIds, ...this.activeIds, ...changed])
      for (const id of deleted) refreshIds.delete(id)
      for (const { id, row } of await mapLimit([...refreshIds], async id => ({ id, row: await this.endpoint!.get(id) }))) {
        if (!row) { sessions.delete(id); continue }
        remember(row); changedDirectories.add(row.location.directory)
      }
      const relevant = new Set([...refreshIds, ...[...sessions.values()].filter(s => s.metadata?.kimaki?.threadId).map(s => s.id)])
      // Refresh affected ancestors too: a finishing child can update the parent
      // conversation's response timestamp even though the parent was not active.
      const fetched = new Set(refreshIds)
      const absent = new Set<string>(deleted)
      for (let depth = 0; depth < 12; depth++) {
        const missing = [...new Set([...relevant].flatMap(id => {
          const parent = sessions.get(id)?.parentID
          return parent && !absent.has(parent) && (!sessions.has(parent) || refreshIds.has(id) && !fetched.has(parent)) ? [parent] : []
        }))]
        if (!missing.length) break
        for (const { id, row } of await mapLimit(missing, async id => ({ id, row: await this.endpoint!.get(id) }))) {
          fetched.add(id)
          if (!row) { absent.add(id); continue }
          remember(row); relevant.add(row.id); refreshIds.add(row.id); changedDirectories.add(row.location.directory)
        }
      }
      const directories = [...new Set([...sessions.values()]
        .filter(s => relevant.has(s.id) && resolveProject(s))
        .map(s => s.location.directory))]
      const attention = await mapLimit(directories, async directory => {
        const cached = this.attention.get(directory)
        if (cached && now - cached.checkedAt < reconciliationIntervalMs && !changedDirectories.has(directory)) return cached
        try {
          const next = await this.endpoint!.attention(directory)
          this.attention.set(directory, { ...next, checkedAt: now })
          return next
        } catch { return null }
      })
      const visibleDirectories = new Set(directories)
      for (const directory of this.attention.keys()) if (!visibleDirectories.has(directory)) this.attention.delete(directory)
      const inputs = new Set(attention.flatMap(a => a?.input ?? []))
      const permissions = new Set(attention.flatMap(a => a?.permission ?? []))
      // Some Kimaki registrations omit guildId. Resolve through the supported CLI,
      // once per project, rather than handing Discord credentials to the browser.
      const examples = new Map<string, RawSession>()
      for (const session of sessions.values()) {
        const project = session.metadata?.kimaki?.threadId && resolveProject(session)
        if (project && !examples.has(project.channelId)) examples.set(project.channelId, session)
      }
      const registrations = await mapLimit(this.registrations, async project => {
        if (project.guildId) return project
        const cached = this.guilds.get(project.channelId)
        if (cached?.guildId || cached && now - cached.checkedAt < 60_000) return { ...project, guildId: cached.guildId }
        const example = examples.get(project.channelId)
        if (!example) return project
        let guildId: string | null = null
        try { guildId = await this.source.guild(example.id) } catch { /* links can recover on the next discovery */ }
        this.guilds.set(project.channelId, { guildId, checkedAt: now })
        return { ...project, guildId }
      })
      // Cache idle inbox checks between reconciliations. Inbox events invalidate
      // them immediately; lack of a supported bridge or inbox API fails closed.
      let pendingThreads: Set<string> | null = null
      try { if (this.source.pendingThreads) pendingThreads = new Set(await this.source.pendingThreads()) } catch { /* older bridges cannot authorize cleanup */ }
      const participates = (row: RawSession) => {
        let current: RawSession | undefined = row
        const seen = new Set<string>()
        while (current && !seen.has(current.id)) {
          seen.add(current.id)
          if (current.metadata?.kimaki?.threadId && resolveProject(current)) return true
          current = current.parentID ? sessions.get(current.parentID) : undefined
        }
        return false
      }
      const candidates: RawSession[] = []
      for (const row of [...sessions.values()].filter(participates)) {
        if (!pendingThreads || !this.endpoint.pending) { this.work.delete(row.id); continue }
        if (activeIds.includes(row.id) || inputs.has(row.id) || permissions.has(row.id) || pendingThreads.has(row.metadata?.kimaki?.threadId ?? '')) {
          this.work.set(row.id, { pending: true, checkedAt: now }); continue
        }
        // Recent work cannot qualify even for the minimum one-day setting.
        if (row.time.updated >= now - 86_400_000) {
          this.work.delete(row.id); continue
        }
        if (changed.has(row.id)) this.work.delete(row.id)
        const cached = this.work.get(row.id)
        if (!cached || now - cached.checkedAt >= reconciliationIntervalMs) candidates.push(row)
      }
      // Gradual, bounded verification: large inventories must not turn cleanup
      // into thousands of HTTP calls on every live-status reconciliation. Unknown
      // families stay visible; inbox events invalidate evidence immediately.
      candidates.sort((a, b) => (this.work.get(a.id)?.checkedAt ?? -Infinity) - (this.work.get(b.id)?.checkedAt ?? -Infinity))
      await mapLimit(candidates.slice(0, 32), async row => {
        try {
          this.work.set(row.id, { pending: await this.endpoint!.pending!(row.id), checkedAt: now })
        } catch { this.work.delete(row.id) }
      })
      for (const id of this.work.keys()) if (!sessions.has(id)) this.work.delete(id)
      const projects = groupSessions(registrations, [...sessions.values()], new Set(activeIds), inputs, permissions, this.work)
      for (const session of projects.flatMap(project => project.sessions)) {
        if (pendingThreads?.has(session.threadId)) {
          session.cleanupProtected = true
          delete session.cleanupNeedsCheck
        }
      }
      await mapLimit(projects.flatMap(project => project.sessions), async session => {
        if (session.agentCount > 0) return
        const cached = this.responses.get(session.id)
        if (cached?.updatedAt === session.updatedAt) { session.responseAt = cached.responseAt; return }
        try {
          session.responseAt = await this.endpoint!.response(session.id)
          this.responses.set(session.id, { updatedAt: session.updatedAt, responseAt: session.responseAt })
        } catch { session.responseAt = cached?.responseAt ?? null }
      })
      for (const session of projects.flatMap(project => project.sessions)) {
        if (session.activityAt !== null && session.activityAt !== undefined && session.responseAt) session.activityAt = Math.max(session.activityAt, session.responseAt)
      }
      const visibleIds = new Set(projects.flatMap(p => p.sessions.map(s => s.id)))
      for (const id of this.responses.keys()) if (!visibleIds.has(id)) this.responses.delete(id)
      this.snapshot = {
        projects,
        health: 'connected', checkedAt: this.clock(), lastSuccessAt: this.clock(),
        attentionAvailable: attention.every(Boolean), inventoryLimited: this.limited, message: null,
        cleanupAvailable: pendingThreads !== null && Boolean(this.endpoint.pending),
        retentionAvailable: true,
      }
      this.inventory = sessions
      this.registrations = registrations
      this.activeIds = new Set(activeIds)
    } catch {
      // Do not lose invalidations on transient upstream errors. A later event
      // for the same ID wins over the failed pass's older queued operation.
      for (const id of changed) if (!this.deleted.has(id)) this.changed.add(id)
      for (const id of deleted) if (!this.changed.has(id)) this.deleted.add(id)
      this.snapshot = {
        ...this.snapshot, health: this.snapshot.lastSuccessAt === null ? 'disconnected' : 'stale',
        checkedAt: this.clock(), message: 'Local source unavailable. Retrying automatically.',
      }
      this.recentTime = -Infinity
      this.registrationTime = -Infinity
    }
    return this.snapshot
  }
}
