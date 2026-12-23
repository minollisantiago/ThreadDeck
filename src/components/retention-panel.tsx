import { useId, useMemo, useRef, useState, type RefObject } from 'react'
import type { Project, Session } from '../../shared/model'
import type { Backup, RemovalPreview, RetentionView } from '../../shared/retention'
import { retentionRequest, type useRetention } from '../hooks/use-retention'
import { Button } from './ui/button'
import { Download, Settings2, Search } from 'lucide-react'
import { ManagementSelect } from './management-select'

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
  const [selection, select] = useState(() => new Set<string>()),
    [busy, setBusy] = useState(false),
    [message, say] = useState('')
  const [plans, review] = useState<RemovalPreview[]>([]),
    [confirmation, type] = useState('')
  const [copies, showCopies] = useState<Backup[]>()
  const [draft, edit] = useState(view.policy),
    [policyConfirmation, authorize] = useState('')
  const [revision, setRevision] = useState(view.revision)
  const settings = useRef<HTMLDialogElement>(null)
  const settingsTitle = useId()
  const [policyError, setPolicyError] = useState('')
  const hidden = useMemo(() => new Set(view.hidden), [view.hidden])
  const kept = useMemo(() => new Set(view.kept), [view.kept])
  const protectedIds = useMemo(() => new Set(view.protected), [view.protected])
  const due = useMemo(() => new Set(view.due), [view.due])
  // Only inventory changes affect ordering. Paging, selection and policy edits
  // should never have to sort or normalize every conversation again.
  const index = useMemo(() => {
    const rows = []
    for (const { name, sessions } of projects) {
      for (const s of sessions) rows.push({ s, name, search: `${s.title} ${name}`.toLowerCase() })
    }
    return rows.sort((a, b) => (a.s.activityAt ?? Infinity) - (b.s.activityAt ?? Infinity) || a.s.id.localeCompare(b.s.id))
  }, [projects])
  const scope = filter === 'all' ? null : filter === 'hidden' ? hidden : filter === 'kept' ? kept : due
  const needle = query.trim().toLowerCase()
  const matches = useMemo(() => !project && !scope && !needle ? index : index.filter(({ s, search }) =>
    (!project || s.projectId === project) && (!scope || scope.has(s.id)) && (!needle || search.includes(needle))
  ), [index, project, scope, needle])
  const current = Math.min(page, Math.max(0, Math.ceil(matches.length / 50) - 1))
  const selected = useMemo(() => selection.size ? matches.filter(({ s }) => selection.has(s.id)).map(({ s }) => s) : [], [matches, selection])
  const canReview = useMemo(() => selected.length > 0 && selected.every(s =>
    s.projectId === selected[0].projectId && hidden.has(s.id) && !protectedIds.has(s.id)
  ), [selected, hidden, protectedIds])
  function reset() {
    setPage(0)
    select(new Set())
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
      select(new Set())
      say(`Updated ${ids.length} conversation(s).`)
    })
  const loadCopies = async () => showCopies(await retentionRequest<Backup[]>({ action: 'backups' }))
  return (
    <>
      <p className="schedule-lede" role="status">
        {view.hidden.length} hidden · {view.kept.length} kept · {view.due.length} past deletion age
      </p>
      {error && <p role="alert">{error}</p>}
      {view.notice && <p>{view.notice}</p>}
      <div className="management-tools">
        <Button variant="outline" className="retention-trigger" aria-haspopup="dialog" aria-label="Retention settings" onClick={() => {
          edit(view.policy)
          setRevision(view.revision)
          authorize('')
          setPolicyError('')
          settings.current?.showModal()
        }}>
          <Settings2 size={14} />Retention settings <span>{view.policy.enabled ? `Hide after ${view.policy.days} days` : 'Hiding off'} ·{' '}
          {view.policy.projectId ? `Delete after ${view.policy.deleteDays} days` : 'Deletion off'}
          </span>
        </Button>
        <Button variant="outline" aria-expanded={!!copies} onClick={() => (copies ? showCopies(undefined) : void perform(loadCopies))}>
          <Download size={13} />Exports &amp; recovery
        </Button>
      </div>
      <dialog ref={settings} className="retention-dialog" aria-labelledby={settingsTitle}
        onKeyDown={event => event.stopPropagation()} onCancel={event => { if (busy) event.preventDefault() }}>
        <h3 id={settingsTitle}>Retention settings</h3>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            if (busy) return
            if (draft.deleteDays <= draft.days) return setPolicyError('Deletion must be later than hiding.')
            setPolicyError('')
            setBusy(true)
            void update({ action: 'policy', policy: draft, revision, confirmation: policyConfirmation }).then(() => {
              authorize('')
              settings.current?.close()
              say('Retention settings saved.')
            }).catch(e => setPolicyError(e instanceof Error ? e.message : 'Unable to save settings.'))
              .finally(() => setBusy(false))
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
            <ManagementSelect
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
            </ManagementSelect>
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
          {policyError && <p role="alert">{policyError}</p>}
          <div className="retention-dialog-actions">
            <Button type="button" variant="outline" disabled={busy} onClick={() => settings.current?.close()}>Cancel</Button>
            <Button type="submit" disabled={busy}>Save policy</Button>
          </div>
        </form>
      </dialog>
      {copies && (
        <section className="schedule-operation">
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
        <section className="schedule-actions-section">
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
          <div className="schedule-actions"><Button disabled={busy} variant="outline" onClick={() => review([])}>
            Cancel
          </Button>
          <Button
            className="schedule-delete"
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
                  select(new Set())
                  type('')
                  showCopies(undefined)
                }
              })
            }
          >
            Delete permanently
          </Button></div>
        </section>
      ) : (
        <>
          <div className="schedule-section-heading"><h3>Conversations</h3><span>{matches.length} {matches.length === 1 ? 'result' : 'results'} · Oldest first</span></div>
          <div className="management-filters">
            <div className="management-search"><Search size={14} aria-hidden="true" /><input
              ref={search}
              aria-label="Search managed conversations"
              placeholder="Search title or project…"
              value={query}
              onChange={(e) => {
                reset()
                setQuery(e.target.value)
              }}
            /></div>
            <ManagementSelect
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
            </ManagementSelect>
            <ManagementSelect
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
            </ManagementSelect>
          </div>
          <div className="management-actions">
            {!!selected.length && <span>{selected.length} selected</span>}
            {project && (
              <Button
                variant="outline"
                onClick={() => select(new Set(matches.filter(({ s }) => !protectedIds.has(s.id)).map(({ s }) => s.id)))}
              >
                Select all eligible matches
              </Button>
            )}
            {selected.length > 0 && (
              <>
                <Button variant="ghost" onClick={() => select(new Set())}>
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
                {canReview && (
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
          {!!selected.length && <p className="schedule-note">Select hidden conversations from one project to review removal.</p>}
          {!matches.length && <p className="schedule-note">No matching conversations. Try another project or search.</p>}
          <ul className="managed-conversations">
            {matches.slice(current * 50, current * 50 + 50).map(({ s, name }) => (
              <li key={s.id}>
                <input
                  type="checkbox"
                  aria-label={`Select ${s.title}`}
                  checked={selection.has(s.id)}
                  onChange={(e) => {
                    const next = new Set(selection)
                    if (e.target.checked) next.add(s.id)
                    else next.delete(s.id)
                    select(next)
                  }}
                />
                <div>
                  <strong>{s.title}</strong>
                  <small>
                    #{name} ·{' '}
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
                <div className="management-row-actions">{hidden.has(s.id) && (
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
                    variant="outline"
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
                )}</div>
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
