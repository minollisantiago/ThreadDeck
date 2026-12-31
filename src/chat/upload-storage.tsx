import { useCallback, useEffect, useRef, useState } from 'react'
import type { z } from 'zod'
import { uploadStorageSchema } from '../../shared/storage'
import { Button } from '../components/ui/button'
import { chatRequest, jsonRequest } from './api'
import './upload-storage.css'

const size = (bytes: number) => bytes && bytes % 1024 ** 3 === 0 ? `${bytes / 1024 ** 3} GiB` : `${(bytes / 1024 ** 2).toFixed(1)} MiB`

export function useUploadStorage(open: boolean) {
  const [usage, setUsage] = useState<z.infer<typeof uploadStorageSchema>>()
  const [error, setError] = useState(''), [busy, setBusy] = useState(false)
  const pending = useRef(false)
  const load = useCallback(async (clean = false) => {
    if (pending.current) return
    pending.current = true
    setBusy(true); setError('')
    try { setUsage(await chatRequest(clean ? 'storage/clean' : 'storage', uploadStorageSchema, clean ? jsonRequest({}) : undefined)) }
    catch (error) { setUsage(undefined); setError(error instanceof Error ? error.message : 'Storage unavailable') }
    finally { pending.current = false; setBusy(false) }
  }, [])
  useEffect(() => { if (open) void load() }, [open, load])
  return { usage, error, busy, load, summary: usage ? size(usage.used) : '' }
}

export function UploadStorage({ usage, error, busy, load }: ReturnType<typeof useUploadStorage>) {
  const [confirm, setConfirm] = useState(false)
  const percent = usage ? Math.round(100 * usage.used / usage.budget) : 0
  return <section className="profile-section chat-upload-storage">
    {usage && <div className="tabular-nums" role="status">
      <div className="storage-usage">
        <div className="storage-ring">
          <svg viewBox="0 0 88 88" aria-hidden="true"><circle cx="44" cy="44" r="41" pathLength="100" strokeDasharray={`${Math.min(100, percent)} 100`} /></svg>
          {percent}%
        </div>
        <div><strong>{size(usage.used)}</strong>of {size(usage.budget)} used · {usage.count} {usage.count === 1 ? 'file' : 'files'}</div>
      </div>
      <dl>
        <div><dt>Protected</dt><dd>{size(usage.protected)}</dd></div>
        <div><dt>Unused</dt><dd>{size(usage.reclaimable)}</dd></div>
        <div><dt>Available</dt><dd>{size(Math.max(0, usage.budget - usage.used))}</dd></div>
      </dl>
    </div>}
    {busy && <p role="status">Updating upload storage…</p>}
    {error && <><p className="profile-error" role="alert">{error}</p><Button variant="outline" onClick={() => void load()}>Refresh usage</Button></>}
    {usage && <>
      <p className="profile-note">Unused uploads expire after 10 days. Cleanup gives files a one-hour grace period and keeps drafts, submitted attachments and legacy files.</p>
      {confirm ? <>
        <p role="alert">Permanently remove eligible unused uploads? This cannot be undone.</p>
        <div className="mt-3 flex flex-wrap gap-2">
          <Button autoFocus variant="outline" onClick={() => setConfirm(false)}>Cancel cleanup</Button>
          <Button className="storage-destructive" onClick={() => { setConfirm(false); void load(true) }}>Confirm cleanup</Button>
        </div>
      </> : <Button className="storage-destructive" disabled={busy} onClick={() => setConfirm(true)}>Clean unused files</Button>}
    </>}
  </section>
}
