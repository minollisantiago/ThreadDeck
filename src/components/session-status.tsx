import type { Session } from '../../shared/model'
import { Badge } from './ui/badge'

const labels = { working: 'Working', idle: 'Idle', error: 'Error', input: 'Input requested', permission: 'Permission needed', unknown: 'Unknown' }

export function SessionStatus({ session, verified, className = '' }: { session: Session; verified: boolean; className?: string }) {
  const status = verified ? session.status : 'unknown'
  return <Badge className={`status status-${status} ${className}`} aria-label={`Thread status: ${labels[status]}`}><span className="status-dot" aria-hidden="true" />{labels[status]}</Badge>
}
