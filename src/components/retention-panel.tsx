import { useState, type RefObject } from 'react'
import type { Project, Session } from '../../shared/model'
import type { Backup, RemovalPreview, RetentionView } from '../../shared/retention'
import { retentionRequest, type useRetention } from '../hooks/use-retention'
import { Button } from './ui/button'

export function RetentionPanel({
  projects,
  view,
  update,
  search,
  open,
  close,
  error,
}: {
  projects: Project[]
  view: RetentionView
  update: ReturnType<typeof useRetention>['update']
  search: RefObject<HTMLInputElement | null>
  open?: (s: Session) => void
  close: () => void
  error: string
}) {
  const [project, setProject] = useState(''),
    [query, setQuery] = useState(''),
    [filter, setFilter] = useState('all'),
    [page, setPage] = useState(0)
  const [selection, select] = useState<string[]>([]),
    [busy, setBusy] = useState(false),
    [message, say] = useState('')
  const [plans, review] = useState<RemovalPreview[]>([]),
    [confirmation, type] = useState('')
  const [copies, showCopies] = useState<Backup[]>()
  const [draft, edit] = useState(view.policy),
    [policyConfirmation, authorize] = useState('')
  const [revision, setRevision] = useState(view.revision)
  const hidden = new Set(view.hidden),
    kept = new Set(view.kept),
    protectedIds = new Set(view.protected),
    due = new Set(view.due)
  const matches = projects
    .filter((p) => !project || p.id === project)
    .flatMap((p) => p.sessions.map((s) => ({ s, name: p.name })))
    .filter(
      ({ s, name }) =>
        (filter === 'all' || (filter === 'hidden' ? hidden : filter === 'kept' ? kept : due).has(s.id)) &&
        `${s.title} ${name}`.toLowerCase().includes(query.trim().toLowerCase()),
    )
    .sort((a, b) => (a.s.activityAt ?? Infinity) - (b.s.activityAt ?? Infinity) || a.s.id.localeCompare(b.s.id))
  const current = Math.min(page, Math.max(0, Math.ceil(matches.length / 50) - 1))
  const selected = matches.filter(({ s }) => selection.includes(s.id)).map(({ s }) => s)
  function reset() {
    setPage(0)
    select([])
    say('')
  }
  async function perform(work: () => Promise<void>) {
    setBusy(true)
    say('')
    try {
      await work()
    } catch (e) {
      say(e instanceof Error ? e.message : 'Operation failed. Check Recovery.')
    } finally {
      setBusy(false)
    }
  }
  const change = (action: 'hide' | 'restore' | 'keep' | 'release', ids: string[]) =>
    perform(async () => {
      await update({ action, ids })
      select([])
      say(`Updated ${ids.length} conversation(s).`)
    })
  const include = (s: Session) => hidden.has(s.id) && !protectedIds.has(s.id)
  const loadCopies = async () => showCopies(await retentionRequest<Backup[]>({ action: 'backups' }))
  return (
    <>
      <p role="status">
        {view.hidden.length} hidden · {view.kept.length} kept · {view.due.length} past deletion age
      </p>
      {error && <p role="alert">{error}</p>}
      {view.notice && <p>{view.notice}</p>}
      <details>
        <summary>
          Retention settings · {view.policy.enabled ? `Hide after ${view.policy.days} days` : 'Hiding off'} ·{' '}
          {view.policy.projectId ? `Delete after ${view.policy.deleteDays} days` : 'Deletion off'}
        </summary>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            void perform(async () => {
              if (draft.deleteDays <= draft.days) throw new Error('Deletion must be later than hiding.')
              await update({ action: 'policy', policy: draft, revision, confirmation: policyConfirmation })
              authorize('')
              setRevision(revision + 1)
              say('Retention settings saved.')
            })
          }}
        >
          <label>
            <input
              type="checkbox"
              checked={draft.enabled}
              onChange={(e) => edit({ ...draft, enabled: e.target.checked, projectId: null })}
            />{' '}
            Automatically hide inactive conversations in all projects
          </label>
          <div className="cleanup-days">
            <label>
              Hide after (days){' '}
              <input
                required
                type="number"
                min={1}
                max={36499}
                value={draft.days || ''}
                onChange={(e) => edit({ ...draft, days: Number(e.target.value) })}
              />
            </label>
            <label>
              Delete after (days){' '}
              <input
                required
                type="number"
                min={2}
                max={36500}
                value={draft.deleteDays || ''}
                onChange={(e) => edit({ ...draft, deleteDays: Number(e.target.value) })}
              />
            </label>
          </div>
          <label>
            Automatic deletion{' '}
            <select
              disabled={!draft.enabled}
              value={draft.projectId ?? ''}
              onChange={(e) => {
                authorize('')
                edit({ ...draft, projectId: e.target.value || null })
              }}
            >
              <option value="">Off</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} · {p.id}
                </option>
              ))}
            </select>
          </label>
          <p>
            Both limits count from the latest session or child activity. Reads don’t count. Restore resets the
            clock. Pins, Later, unread, drafts and pending work are protected.
          </p>
          {draft.projectId && (
            <>
              <p>
                Delete hidden OpenCode sessions and children in this project only. At least 24 hours after hiding
                and enabling. Discord stays; resuming may break. Private transcript exports cannot restore full
                history.
              </p>
              <label>
                Type DELETE to enable{' '}
                <input
                  value={policyConfirmation}
                  onChange={(e) => authorize(e.target.value)}
                  required
                  pattern="DELETE"
                />
              </label>
            </>
          )}
          <Button disabled={busy}>Save policy</Button>
        </form>
      </details>
      <Button variant="ghost" onClick={() => (copies ? showCopies(undefined) : void perform(loadCopies))}>
        Exports &amp; recovery
      </Button>
      {copies && (
        <section>
          <p>
            {copies.length} private exports on the server. These may contain secrets. Recovery imports transcripts,
            not files or full events.
          </p>
          {copies.map((b) => (
            <div key={b.id}>
              <strong>{b.title}</strong> · {b.status} · {new Date(b.created).toLocaleString()}
              <p>{b.filename}</p>
              {['Deleted', 'Uncertain', 'Restoring', 'Removing'].includes(b.status) && (
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={() =>
                    void perform(async () => {
                      const result = await retentionRequest<{ linked: boolean }>({
                        action: 'recover',
                        backup: b.id,
                      })
                      await loadCopies()
                      say(result.linked ? 'Transcript imported.' : 'Imported. Kimaki relinking is required.')
                    })
                  }
                >
                  Recover transcript
                </Button>
              )}
            </div>
          ))}
        </section>
      )}
      <p role="status">{message}</p>
      {plans.length ? (
        <section>
          <h3>Delete {plans.length} conversations from OpenCode?</h3>
          <p>
            {plans.reduce((n, p) => n + p.count, 0)} sessions including children. Discord messages stay. Transcript
            exports are saved first, but cannot restore all events, files or links.
          </p>
          <ul>
            {plans.map((p) => (
              <li key={p.token}>
                {p.title} · {p.count} sessions
              </li>
            ))}
          </ul>
          <label>
            Type DELETE to confirm <input value={confirmation} onChange={(e) => type(e.target.value)} />
          </label>
          <Button disabled={busy} variant="outline" onClick={() => review([])}>
            Cancel
          </Button>
          <Button
            disabled={busy || confirmation !== 'DELETE' || !!error}
            onClick={() =>
              void perform(async () => {
                let done = 0
                try {
                  for (const plan of plans) {
                    await retentionRequest({ action: 'delete', token: plan.token, confirmation: 'DELETE' })
                    done++
                  }
                  say(`Deleted ${done} conversations.`)
                } catch (e) {
                  throw new Error(
                    `${done} confirmed. Stopped: ${e instanceof Error ? e.message : 'Check Recovery.'}`,
                  )
                } finally {
                  review([])
                  select([])
                  type('')
                  showCopies(undefined)
                }
              })
            }
          >
            Delete permanently
          </Button>
        </section>
      ) : (
        <>
          <div className="management-filters">
            <input
              ref={search}
              aria-label="Search managed conversations"
              placeholder="Search title or project…"
              value={query}
              onChange={(e) => {
                reset()
                setQuery(e.target.value)
              }}
            />
            <select
              aria-label="Project"
              value={project}
              onChange={(e) => {
                reset()
                setProject(e.target.value)
              }}
            >
              <option value="">All projects</option>
              {projects.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
            <select
              aria-label="Conversation visibility"
              value={filter}
              onChange={(e) => {
                reset()
                setFilter(e.target.value)
              }}
            >
              <option value="all">All conversations</option>
              <option value="hidden">Hidden</option>
              <option value="kept">Kept</option>
              <option value="due">Past deletion age</option>
            </select>
          </div>
          <p>
            {matches.length} results · Oldest first · {selected.length} selected
          </p>
          <div className="management-filters">
            {project && (
              <Button
                variant="outline"
                onClick={() => select(matches.filter(({ s }) => !protectedIds.has(s.id)).map(({ s }) => s.id))}
              >
                Select all eligible matches
              </Button>
            )}
            {selected.length > 0 && (
              <>
                <Button variant="ghost" onClick={() => select([])}>
                  Clear
                </Button>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void change(
                      'keep',
                      selected.map((s) => s.id),
                    )
                  }
                >
                  Keep
                </Button>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void change(
                      'restore',
                      selected.map((s) => s.id),
                    )
                  }
                >
                  Restore
                </Button>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void change(
                      'hide',
                      selected.map((s) => s.id),
                    )
                  }
                >
                  Hide
                </Button>
                {selected.every(include) && new Set(selected.map((s) => s.projectId)).size === 1 && (
                  <Button
                    variant="outline"
                    disabled={busy || !!error}
                    onClick={() =>
                      void perform(async () => {
                        const list: RemovalPreview[] = []
                        for (const s of selected)
                          list.push(
                            await retentionRequest<RemovalPreview>({
                              action: 'preview',
                              id: s.id,
                              projectId: s.projectId,
                            }),
                          )
                        type('')
                        review(list)
                      })
                    }
                  >
                    Review deletion…
                  </Button>
                )}
              </>
            )}
          </div>
          <p>Hide before deleting. Select hidden conversations from one project to review removal.</p>
          <ul className="managed-conversations">
            {matches.slice(current * 50, current * 50 + 50).map(({ s, name }) => (
              <li key={s.id}>
                <input
                  type="checkbox"
                  aria-label={`Select ${s.title}`}
                  checked={selection.includes(s.id)}
                  onChange={(e) =>
                    select(e.target.checked ? [...selection, s.id] : selection.filter((id) => id !== s.id))
                  }
                />
                <div>
                  <strong>{s.title}</strong>
                  <small>
                    {name} ·{' '}
                    {kept.has(s.id)
                      ? 'Kept'
                      : protectedIds.has(s.id)
                        ? 'Protected'
                        : hidden.has(s.id)
                          ? 'Hidden'
                          : s.status}{' '}
                    · {s.activityAt ? new Date(s.activityAt).toLocaleDateString() : 'Unknown'}
                  </small>
                </div>
                {hidden.has(s.id) && (
                  <Button variant="outline" disabled={busy} onClick={() => void change('restore', [s.id])}>
                    Restore
                  </Button>
                )}
                {kept.has(s.id) && (
                  <Button variant="outline" disabled={busy} onClick={() => void change('release', [s.id])}>
                    Release
                  </Button>
                )}
                <Button
                  variant="ghost"
                  disabled={busy}
                  onClick={() =>
                    void perform(async () => {
                      const result = await retentionRequest<{ filename: string }>({
                        action: 'export',
                        id: s.id,
                        projectId: s.projectId,
                      })
                      say(`Saved private transcript: ${result.filename}`)
                      showCopies(undefined)
                    })
                  }
                >
                  Export
                </Button>
                {open && (
                  <Button
                    variant="ghost"
                    onClick={() =>
                      void perform(async () => {
                        if (hidden.has(s.id)) await update({ action: 'restore', ids: [s.id] })
                        open(s)
                        close()
                      })
                    }
                  >
                    Open
                  </Button>
                )}
              </li>
            ))}
          </ul>
          {matches.length > 50 && (
            <nav aria-label="Conversation pages">
              <Button disabled={!current} onClick={() => setPage(current - 1)}>
                Previous
              </Button>
              Page {current + 1} of {Math.ceil(matches.length / 50)}
              <Button disabled={(current + 1) * 50 >= matches.length} onClick={() => setPage(current + 1)}>
                Next
              </Button>
            </nav>
          )}
        </>
      )}
    </>
  )
}
