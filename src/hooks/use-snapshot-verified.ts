import { useEffect, useState } from 'react'
import type { Snapshot } from '../../shared/model'
import { snapshotStaleAfterMs } from '../../shared/update-timing'

// Expire status exactly once per successful snapshot, without a workspace clock.
export function useSnapshotVerified(snapshot: Snapshot | null, transportError: boolean) {
  const [, expire] = useState(0)
  const deadline = snapshot?.lastSuccessAt == null ? null : snapshot.lastSuccessAt + snapshotStaleAfterMs + 1
  useEffect(() => {
    if (deadline === null || deadline <= Date.now()) return
    const timer = setTimeout(() => expire(value => value + 1), deadline - Date.now())
    return () => clearTimeout(timer)
  }, [deadline])
  return !transportError && snapshot?.health === 'connected' && deadline !== null && Date.now() < deadline
}
