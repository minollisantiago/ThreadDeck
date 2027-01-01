import { createHash, randomUUID } from 'node:crypto'
import { mkdirSync } from 'node:fs'
import { readFile, writeFile } from 'node:fs/promises'
import { DatabaseSync } from 'node:sqlite'
import path from 'node:path'
import type { IncomingMessage, ServerResponse } from 'node:http'
import type { SessionTransferData } from '@opencode/client'
import type { Session, Snapshot } from '../shared/model.ts'
import { defaultPolicy, policySchema, retentionCommand, type Backup, type Policy, type RetentionCommand, type RetentionView } from '../shared/retention.ts'
import { snapshotStaleAfterMs } from '../shared/update-timing.ts'
import { trustedRequest } from './http.ts'
import { projectFor } from './monitor.ts'
import type { Connection, RawSession, Source } from './source.ts'

const day = 86_400_000
const hash = (data: string) => createHash('sha256').update(data).digest('hex')
type Marker = { hidden?: number; activity?: number; restored?: number; keep?: boolean }
type State = { policy: Policy; revision: number; changed: number; marks: Record<string, Marker>; notice: string }
type Purpose = 'managed' | 'export' | Extract<RetentionCommand, { action: 'previewThread' }>
type Plan = { root: Session; family: RawSession[]; expires: number; revision: number; purpose: Purpose }
class Refused extends Error {}
function check(ok: unknown, message = 'Conversation changed or protected. Refresh and review again.'): asserts ok {
  if (!ok) throw new Refused(message)
}
function fresh(time: number | null | undefined, now: number) {
  return !!time && time <= now && now - time <= snapshotStaleAfterMs
}
function verified(snapshot: Snapshot, now: number) {
  return snapshot.health === 'connected' && snapshot.cleanupAvailable && !snapshot.inventoryLimited && snapshot.attentionAvailable && fresh(snapshot.lastSuccessAt, now)
}
const rows = (snapshot: Snapshot) => snapshot.projects.flatMap(p => p.sessions)
const sameFamily = (a: RawSession[], b: RawSession[]) => JSON.stringify(a) === JSON.stringify(b)

// One policy for all clients. Persist profile protections across restarts; only
// open-window leases expire. Never infer a deletion from a missing snapshot row.
export class Retention {
  private db: DatabaseSync
  private plans = new Map<string, Plan>()
  private busy = false
  private nextRun = 0
  constructor(private directory: string, private source: Source, private monitor: { read(): Snapshot; refresh(full: boolean): Promise<Snapshot> },
    private references: () => string[], private clock = Date.now) {
    mkdirSync(directory, { recursive: true, mode: 0o700 })
    this.db = new DatabaseSync(path.join(directory, 'retention.sqlite'))
    this.db.exec(`PRAGMA busy_timeout=5000;
      CREATE TABLE IF NOT EXISTS settings (id INTEGER PRIMARY KEY, value TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS profiles (id TEXT PRIMARY KEY, ids TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS windows (id TEXT PRIMARY KEY, selected TEXT, expires INTEGER);
      CREATE TABLE IF NOT EXISTS backups (id TEXT PRIMARY KEY, root TEXT, title TEXT, created INTEGER, status TEXT, checksum TEXT, thread TEXT);`)
  }
  close() { this.db.close() }
  private state(): State {
    const row = this.db.prepare('SELECT value FROM settings WHERE id=1').get()
    if (!row) return { policy: defaultPolicy, revision: 0, changed: 0, marks: {}, notice: '' }
    const state: State = JSON.parse(String(row.value))
    policySchema.parse(state.policy)
    return state
  }
  private save(state: State) {
    const value = JSON.stringify(state)
    this.db.prepare('INSERT INTO settings VALUES (1,?) ON CONFLICT(id) DO UPDATE SET value=excluded.value WHERE value<>excluded.value').run(value)
  }
  private protectedIds(exceptWindow?: string) {
    const ids = new Set(this.references())
    for (const row of this.db.prepare('SELECT ids FROM profiles').all()) for (const id of JSON.parse(String(row.ids))) ids.add(id)
    for (const row of this.db.prepare('SELECT id, selected FROM windows WHERE expires>? AND selected IS NOT NULL').all(this.clock())) {
      if (row.id !== exceptWindow) ids.add(String(row.selected))
    }
    for (const row of this.db.prepare("SELECT root FROM backups WHERE status IN ('Removing','Uncertain','Deleted','Restoring')").all()) ids.add(String(row.root))
    return ids
  }
  private update(command: Extract<RetentionCommand, { action: 'sync' | 'policy' | 'keep' | 'release' | 'restore' | 'hide' }>): RetentionView {
    const now = this.clock(), snapshot = this.monitor.read(), sessions = rows(snapshot)
    const state = this.state(), marks = state.marks
    if (command.action === 'sync') {
      const first = !this.db.prepare('SELECT 1 FROM profiles WHERE id=?').get(command.profile)
      if (first && command.migration) {
        const legacy = command.migration
        if (!state.revision && legacy.days < 36500) {
          state.policy = { enabled: legacy.enabled, days: legacy.days, deleteDays: Math.max(60, legacy.days + 1), projectId: null }
          state.revision++
        }
        const hidden = new Set(legacy.hidden)
        for (const row of sessions) {
          const restored = legacy.restored[`${row.projectId}:${row.threadId}`]
          if (restored && !marks[row.id]?.keep) marks[row.id] = { restored: Math.max(restored, marks[row.id]?.restored ?? 0) }
          else if (!marks[row.id] && hidden.has(row.id) && row.activityAt) marks[row.id] = { hidden: now, activity: row.activityAt }
        }
      }
      if (!command.detached) this.db.prepare('INSERT INTO profiles VALUES (?,?) ON CONFLICT(id) DO UPDATE SET ids=excluded.ids WHERE ids<>excluded.ids').run(command.profile, JSON.stringify(command.protected))
      this.db.prepare('DELETE FROM windows WHERE expires<=?').run(now)
      this.db.prepare('INSERT OR REPLACE INTO windows VALUES (?,?,?)').run(command.window, command.selected, now + 120_000)
    } else if (command.action === 'policy') {
      check(state.revision === command.revision, 'Another window changed the policy. Refresh before saving.')
      const project = command.policy.projectId
      if (project) check(command.confirmation === 'DELETE' && snapshot.projects.some(p => p.id === project) && verified(snapshot, now), 'Select a verified project and type DELETE to enable automatic deletion.')
      state.policy = command.policy; state.changed = now; state.revision++; state.notice = ''
    }
    const protectedIds = this.protectedIds(), due: string[] = [], policy = state.policy
    const selected = 'ids' in command ? new Set(command.ids) : new Set<string>()
    const reliable = verified(snapshot, now)
    for (const row of sessions) {
      const id = row.id, activity = row.activityAt, previous = marks[id]
      const protectedWork = protectedIds.has(id) || protectedIds.has(row.threadId) || row.status !== 'idle' || row.agentCount > 0
      const available = reliable && row.cleanupProtected === false && fresh(row.cleanupCheckedAt, now) && !!activity && activity > 0 && activity <= now
      if (selected.has(id)) {
        if (command.action === 'keep') marks[id] = { keep: true }
        if (command.action === 'release' || command.action === 'restore') marks[id] = { restored: now }
        if (command.action === 'hide') {
          check(available && !protectedWork && !previous?.keep, 'Only verified, idle, unprotected conversations can be hidden.')
          marks[id] = { hidden: now, activity, restored: previous?.restored }
        }
        selected.delete(id)
      }
      if (protectedWork || marks[id]?.keep || row.cleanupProtected === true || !activity) {
        protectedIds.add(id)
        if (marks[id]?.hidden && (protectedWork || row.cleanupProtected === true && row.cleanupCheckedAt)) marks[id] = { restored: now }
        continue
      }
      if (marks[id]?.hidden && activity > (marks[id].activity ?? 0)) marks[id] = { restored: now }
      if (!available) continue
      const last = Math.max(activity, marks[id]?.restored ?? 0)
      if (policy.enabled && !marks[id]?.hidden && last < now - policy.days * day) marks[id] = { ...marks[id], hidden: now, activity }
      // A newly installed policy must not immediately wipe a pre-existing backlog.
      if (marks[id]?.hidden && last < now - policy.deleteDays * day && Math.max(marks[id].hidden!, state.changed) <= now - day) due.push(id)
    }
    check(!selected.size)
    this.save(state)
    return { policy, revision: state.revision, notice: state.notice, due,
      hidden: sessions.filter(s => marks[s.id]?.hidden).map(s => s.id), kept: sessions.filter(s => marks[s.id]?.keep).map(s => s.id),
      protected: sessions.filter(s => protectedIds.has(s.id)).map(s => s.id) }
  }
  private current(id: string, projectId: string, purpose: Purpose) {
    const snapshot = this.monitor.read(), now = this.clock()
    const matches = rows(snapshot).filter(row => row.id === id)
    const root = matches[0]
    check(matches.length === 1 && root.projectId === projectId && verified(snapshot, now), 'A fresh, complete linked inventory and pending-work checks are required.')
    check(root.status === 'idle' && !root.agentCount, 'This operation requires an idle thread.')
    check(root.activityAt && root.activityAt > 0 && root.activityAt <= now)
    if (purpose !== 'export') {
      const direct = purpose !== 'managed'
      const ids = this.protectedIds(direct ? purpose.window : undefined), mark = this.state().marks[id]
      if (direct) {
        check(root.threadId === purpose.threadId && this.db.prepare('SELECT 1 FROM windows WHERE id=? AND expires>?').get(purpose.window, now), 'Refresh this window and review the thread again.')
        // inspect() checks the complete family live at preview and again before removal.
        check(root.cleanupProtected === false || root.cleanupNeedsCheck, 'This thread has pending work or an unresolved session link.')
      } else {
        check(mark?.hidden && mark.activity === root.activityAt && root.cleanupProtected === false, 'Hide the conversation first and resolve any protections.')
      }
      check(!mark?.keep && !ids.has(id) && !ids.has(root.threadId), 'This thread is protected. Check pins, Later, unread messages, drafts, Keep, linked work and other open windows.')
    }
    return root
  }
  // Check real parentID relationships, not display grouping or fork provenance.
  private async inspect(connection: Connection, root: Session) {
    check(connection.children && connection.pending && this.source.threads && this.source.pendingThreads)
    const first = await connection.get(root.id)
    check(first && !first.parentID && first.id === root.id, 'Only linked root sessions can be removed.')
    const family = [first], seen = new Set<string>()
    for (const row of family) {
      check(!seen.has(row.id) && !row.time.archived && row.outcome !== 'failed' && row.time.updated > 0 && Math.max(row.time.updated, row.time.idle ?? 0) <= root.activityAt!)
      seen.add(row.id)
      const meta = row.metadata?.kimaki
      check((!meta?.threadId || meta.threadId === root.threadId) && (!meta?.channelId || meta.channelId === root.projectId), 'A descendant belongs to another thread or project.')
      const children = await connection.children(row.id)
      check(children.every(child => child.parentID === row.id))
      family.push(...children.sort((a,b) => a.id.localeCompare(b.id)))
      check(!await connection.pending(row.id), 'A session has queued work.')
    }
    const projects = await this.source.projects()
    check(family.every(row => projectFor(row, projects)?.channelId === root.projectId || (!row.metadata?.kimaki?.channelId && row.location.directory === first.location.directory && row !== first)))
    for (const directory of new Set(family.map(row => row.location.directory))) {
      const attention = await connection.attention(directory)
      check(![...attention.input, ...attention.permission].some(id => seen.has(id)))
    }
    const [links, pending, active] = await Promise.all([this.source.threads(), this.source.pendingThreads(), connection.active()])
    const related = links.filter(link => seen.has(link.sessionId) || link.threadId === root.threadId)
    check(related.length === 1 && related[0].sessionId === root.id && related[0].threadId === root.threadId, 'Kimaki linkage is ambiguous or separately linked children exist.')
    check(!pending.includes(root.threadId) && !active.some(id => seen.has(id)))
    return family
  }
  private async plan(id: string, projectId: string, purpose: Purpose = 'managed'): Promise<Plan> {
    const root = this.current(id, projectId, purpose)
    const family = await this.inspect(await this.source.connect(), root)
    return { root, family, purpose, expires: this.clock() + 300_000, revision: this.state().revision }
  }
  private filename(id: string) { return path.join(this.directory, `${id}.json`) }
  private async load(id: string, checksum: string): Promise<SessionTransferData[]> {
    const bytes = await readFile(this.filename(id), 'utf8')
    check(hash(bytes) === checksum, 'Export failed its integrity check.')
    return JSON.parse(bytes)
  }
  private status(id: string, status: string) { this.db.prepare('UPDATE backups SET status=? WHERE id=?').run(status,id) }
  private async execute(plan: Plan, automatic = false) {
    const { root, family, purpose } = plan, connection = await this.source.connect()
    check(connection.exportSession && connection.importSession && connection.removeSession)
    const transfers: SessionTransferData[] = []
    for (const row of family) {
      const data = await connection.exportSession(row.id)
      check(data.info.id === row.id && data.info.parentID === row.parentID && data.info.time.updated === row.time.updated && Array.isArray(data.messages))
      transfers.push(data)
    }
    const id = randomUUID(), filename = this.filename(id), data = JSON.stringify(transfers), checksum = hash(data)
    await writeFile(filename, data, { flag: 'wx', mode: 0o600, flush: true })
    check((await this.load(id, checksum)).length === family.length)
    this.db.prepare('INSERT INTO backups VALUES (?,?,?,?,?,?,?)').run(id, root.id, root.title, this.clock(), 'Exported', checksum, root.threadId)
    if (purpose !== 'export') {
      check(sameFamily(family, await this.inspect(connection, root)))
      const blocked = this.protectedIds()
      const current = this.current(root.id, root.projectId, purpose), state = this.state()
      // current() checks the root; no window exemption applies to children.
      check(!family.slice(1).some(row => blocked.has(row.id) || state.marks[row.id]?.keep))
      check(current.threadId === root.threadId && current.activityAt === root.activityAt && state.revision === plan.revision && this.clock() <= plan.expires)
      if (automatic) {
        const mark = state.marks[root.id]
        check(state.policy.projectId === root.projectId && state.policy.enabled && mark.hidden && Math.max(mark.hidden, state.changed) <= this.clock() - day
          && Math.max(current.activityAt!, mark.restored ?? 0) < this.clock() - state.policy.deleteDays * day)
      }
      this.status(id,'Removing')
      try {
        await connection.removeSession(root.id)
        for (const row of family) check(await connection.get(row.id) === null)
        this.status(id,'Deleted')
      } catch {
        this.status(id,'Uncertain')
        throw new Refused('Removal uncertain. Inspect the saved export and refresh before taking further action.')
      } finally { await this.monitor.refresh(true) }
    }
    return { filename, count: family.length }
  }
  private async recover(id: string) {
    const row = this.db.prepare('SELECT * FROM backups WHERE id=?').get(id)
    check(row && ['Deleted','Uncertain','Removing','Restoring'].includes(String(row.status)))
    const family = await this.load(id, String(row.checksum)), connection = await this.source.connect()
    check(connection.importSession && this.source.threads && family[0].info.id === row.root)
    const links = await this.source.threads()
    check(!links.some(l => (l.threadId === row.thread || l.sessionId === row.root) && (l.sessionId !== row.root || l.threadId !== row.thread)), 'Thread is now linked elsewhere.')
    for (const data of family) check(!await connection.get(data.info.id), 'An ID already exists. Partial recovery requires manual review; no records overwritten.')
    this.status(id,'Restoring')
    try {
      for (const data of family) check(await connection.importSession(data) === data.info.id)
      this.status(id,'Recovered')
      const state = this.state(); state.marks[String(row.root)] = { restored: this.clock() }; this.save(state)
    } finally { await this.monitor.refresh(true) }
    return { count: family.length, linked: (await this.source.threads()).some(l => l.sessionId === row.root && l.threadId === row.thread) }
  }
  private async automatic(root: Session) {
    this.busy = true; this.nextRun = this.clock() + 60_000
    let notice: string
    try {
      await this.execute(await this.plan(root.id, root.projectId), true)
      notice = `Deleted ${root.title}. Transcript export available in Recovery.`
    } catch {
      notice = `Automatic removal paused for ${root.title}. Check protections and Recovery.`
      const state = this.state(); state.marks[root.id] = { keep: true }; this.save(state)
    } finally { this.busy = false }
    const state = this.state(); state.notice = notice; this.save(state)
  }
  async run(command: RetentionCommand): Promise<unknown> {
    const now = this.clock()
    for (const [key, plan] of this.plans) if (plan.expires < now) this.plans.delete(key)
    switch (command.action) {
      case 'backups': return this.db.prepare('SELECT id,title,created,status FROM backups ORDER BY created DESC').all().map(row => ({ ...row, filename: this.filename(String(row.id)) })) as Backup[]
      case 'sync': case 'policy': case 'hide': case 'restore': case 'keep': case 'release': {
        const view = this.update(command)
        if (command.action === 'sync' && !command.detached && view.policy.projectId && !this.busy && now >= this.nextRun) {
          const due = new Set(view.due)
          const root = rows(this.monitor.read()).find(r => r.projectId === view.policy.projectId && due.has(r.id))
          if (root) void this.automatic(root)
        }
        return view
      }
      case 'preview': case 'previewThread': {
        const plan = await this.plan(command.id, command.projectId, command.action === 'previewThread' ? command : 'managed'), token = randomUUID()
        this.plans.set(token, plan)
        return { token, title: plan.root.title, count: plan.family.length }
      }
      default: {
        check(!this.busy, 'Another export or removal is in progress.')
        this.busy = true
        try {
          if (command.action === 'recover') return await this.recover(command.backup)
          if (command.action === 'export') return await this.execute(await this.plan(command.id, command.projectId, 'export'))
          if (command.action !== 'delete') throw new Refused('Unsupported action')
          const plan = this.plans.get(command.token); this.plans.delete(command.token)
          check(plan && command.confirmation === 'DELETE', 'Preview expired. Review this selection again.')
          return await this.execute(plan)
        } finally { this.busy = false }
      }
    }
  }
}

export function retentionHandler(port: number, service: Retention) {
  return (req: IncomingMessage, res: ServerResponse) => {
    if (req.url !== '/api/retention') return false
    const send = (code: number, body: unknown) => res.writeHead(code, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' }).end(JSON.stringify(body))
    void (async () => {
      if (!trustedRequest(req, port) || req.headers['sec-fetch-site'] === 'cross-site') return send(403, { error: 'Local requests only' })
      if (req.method !== 'POST' || req.headers['content-type']?.split(';')[0] !== 'application/json') return send(400, { error: 'Use JSON POST' })
      const chunks: Buffer[] = []; let size = 0
      for await (const bytes of req.iterator({ destroyOnReturn: false })) {
        if ((size += bytes.length) > 4 * 1024 ** 2) { req.resume(); return send(413, { error: 'Request too large' }) }
        chunks.push(bytes)
      }
      const parsed = retentionCommand.safeParse(JSON.parse(Buffer.concat(chunks).toString()))
      if (!parsed.success) return send(400, { error: 'Check policy, selection and confirmation.' })
      send(200, await service.run(parsed.data))
    })().catch(error => send(409, { error: error instanceof Refused ? error.message : 'Could not verify operation. Check Recovery and refresh.' }))
    return true
  }
}
