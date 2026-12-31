import { useContext, useEffect, useState, type ReactNode } from 'react'
import { Check, Link } from 'lucide-react'
import { discordLinks, type Session } from '../../shared/model'
import { Button } from '../components/ui/button'
import { TooltipHint } from '../components/ui/tooltip'
import { CopyWarning } from './copy-warning'
import { ReferencedSessions, useSessionNavigation } from './navigation'

export function referencedSession(href: string, sessions: Session[]) {
  try {
    const url = new URL(href)
    if (url.protocol !== 'https:' || url.hostname !== 'discord.com' || url.port || url.username || url.password) return
    const match = /^\/channels\/(\d{17,20})\/(\d{17,20})\/?$/.exec(url.pathname)
    if (!match || url.search || url.hash) return
    return sessions.find(session => session.guildId === match[1] && session.threadId === match[2])
  } catch { return }
}

export function SessionReference({ href, children }: { href: string; children: ReactNode }) {
  const sessions = useContext(ReferencedSessions), open = useSessionNavigation()
  const session = referencedSession(href, sessions)
  if (!session || !open) return <a data-chat-external href={href} target="_blank" rel="noreferrer noopener">{children}</a>
  return <a className="chat-session-reference" href={href} title={`Open session: ${session.title}`} onClick={event => {
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return
    event.preventDefault(); open(session)
  }}>{typeof children === 'string' && children === href ? `# ${session.title}` : children}</a>
}

export function CopySessionLink({ session, closeMenu }: { session: Session; closeMenu?: (restoreFocus: boolean) => void }) {
  const [status, setStatus] = useState<'idle' | 'copying' | 'copied' | 'error'>('idle')
  const href = discordLinks(session)?.browser
  useEffect(() => {
    if (status !== 'copied') return
    const timer = setTimeout(() => setStatus('idle'), 1800)
    return () => clearTimeout(timer)
  }, [status])
  async function copy() {
    if (!href || status === 'copying') return
    setStatus('copying')
    try { await navigator.clipboard.writeText(href); setStatus('copied'); closeMenu?.(true) } catch { setStatus('error') }
  }
  if (!href) return null
  const warning = status === 'error' && <CopyWarning>Couldn’t copy session link. Try again.</CopyWarning>
  if (closeMenu) return <>
    <button role="menuitem" aria-disabled={status === 'copying'} aria-busy={status === 'copying'} onClick={copy}><Link aria-hidden="true" />Copy session link</button>
    {warning}
  </>
  return <div className="chat-session-link-copy"><TooltipHint label="Copy session link to reference in another conversation"><Button variant="ghost" size="icon" aria-label={status === 'copied' ? 'Session link copied' : 'Copy session link'} disabled={status === 'copying'} onClick={copy}>{status === 'copied' ? <Check size={15} /> : <Link size={15} />}</Button></TooltipHint>
    {warning || <span className="sr-only" role="status">{status === 'copied' ? 'Session link copied' : ''}</span>}
  </div>
}
