import { createContext, useCallback, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { Trash2 } from 'lucide-react'
import type { Session } from '../../shared/model'
import type { RemovalPreview } from '../../shared/retention'
import { hasLocalWork, retentionRequest, retentionWindow } from '../hooks/use-retention'
import { Button } from './ui/button'
import './thread-deletion.css'

export const RequestThreadDeletion = createContext<((session: Session) => void) | null>(null)

// Keep the confirmation mounted even if a refresh removes the initiating row.
export function ThreadDeletionProvider({ available, deleted, children }: {
  available?: boolean; deleted?: (id: string) => void; children: ReactNode
}) {
  const [review, setReview] = useState<{ session: Session; preview: Promise<RemovalPreview> } | null>(null)
  const request = useCallback((session: Session) => setReview({ session, preview: previewThread(session) }), [])
  return <RequestThreadDeletion.Provider value={available ? request : null}>
    {children}
    {review && <DeleteThreadDialog {...review} close={() => setReview(null)} deleted={() => {
      deleted?.(review.session.id)
      setReview(null)
    }} />}
  </RequestThreadDeletion.Provider>
}

function checkDraft(id: string) {
  if (hasLocalWork(id)) throw new Error('Clear the draft or resolve the pending message before deleting this thread.')
}

async function previewThread({ id, projectId, threadId }: Session) {
  checkDraft(id)
  return retentionRequest<RemovalPreview>({ action: 'previewThread', id, projectId, threadId, window: retentionWindow })
}

function DeleteThreadDialog({ session, preview, close, deleted }: { session: Session; preview: Promise<RemovalPreview>; close: () => void; deleted: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null), cancel = useRef<HTMLButtonElement>(null)
  const title = useId(), description = useId()
  const [plan, setPlan] = useState<RemovalPreview>()
  const [busy, setBusy] = useState(false), [error, setError] = useState('')
  useLayoutEffect(() => {
    const panel = dialog.current, previous = document.activeElement
    panel?.showModal()
    cancel.current?.focus({ preventScroll: true })
    return () => {
      panel?.close()
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true })
    }
  }, [])
  useLayoutEffect(() => {
    void preview.then(setPlan, e => setError(e instanceof Error ? e.message : 'Could not check this thread.'))
  }, [preview])
  async function confirm() {
    if (!plan || busy || error) return
    setBusy(true)
    try {
      checkDraft(session.id)
      await retentionRequest({ action: 'delete', token: plan.token, confirmation: 'DELETE' })
      deleted()
    } catch (e) {
      setError(e instanceof Error && !(e instanceof TypeError) ? e.message : 'Deletion could not be confirmed. Refresh and check Exports & recovery.')
      setBusy(false)
    }
  }
  return createPortal(<dialog ref={dialog} className="delete-thread-dialog" aria-labelledby={title} aria-describedby={description}
    onKeyDown={event => event.stopPropagation()} onCancel={event => { event.preventDefault(); if (!busy) close() }}>
    <h2 id={title}>Delete thread?</h2>
    <p id={description}><strong>{plan?.title ?? session.title}</strong></p>
    {error ? <p role="alert">{error}</p> : !plan ? <p role="status">Checking this thread…</p> : <div role="status">
      <p>This removes the thread from ThreadDeck and permanently deletes its OpenCode session{plan.count > 1 && ` and ${plan.count - 1} child ${plan.count === 2 ? 'session' : 'sessions'}`}.</p>
      <p>Discord messages stay, but you may lose the ability to resume the thread. A private transcript is saved first, but it can’t restore the full session.</p>
    </div>}
    <footer>
      <Button ref={cancel} variant="outline" disabled={busy} onClick={close}>{error ? 'Close' : 'Cancel'}</Button>
      {!error && <Button className="delete-thread" disabled={!plan || busy} onClick={confirm}><Trash2 aria-hidden="true" />{busy ? 'Deleting…' : 'Delete thread'}</Button>}
    </footer>
  </dialog>, document.body)
}
