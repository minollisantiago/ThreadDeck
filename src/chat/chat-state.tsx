import type { ReactNode } from 'react'
import { RecoveryHush } from '../components/recovery-hush'
import { BrandLogo } from '../components/brand-logo'

export function ChatState({ title, detail, children, loading = false }: { title: string; detail: string; children?: ReactNode; loading?: boolean }) {
  return <div className={`chat-state ${loading ? 'loading' : ''}`} role={loading ? 'status' : 'alert'}>
    <div className="chat-state-copy">
      {loading ? <div className="chat-state-mark" aria-hidden="true"><BrandLogo size={38} strokeWidth={1.2} /></div> : <RecoveryHush scene="lost-signal" />}
      <p className="chat-state-eyebrow">{loading ? 'GETTING EVERYTHING READY' : 'CONNECTION UNAVAILABLE'}</p>
      <h2>{title}</h2><p>{detail}</p>
      {children && <div className="chat-state-actions">{children}</div>}
    </div>
  </div>
}
