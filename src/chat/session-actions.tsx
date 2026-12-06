import { useContext, useState } from 'react'
import { ExternalLink, Pin, AppWindow } from 'lucide-react'
import { discordLinks, type Session } from '../../shared/model'
import { Button } from '../components/ui/button'
import { TooltipHint } from '../components/ui/tooltip'
import { PinnedSessions } from '../hooks/use-pinned'
import { CopySessionLink } from './session-link'

export function SessionActions({ session }: { session: Session }) {
  const pins = useContext(PinnedSessions), pinned = Boolean(pins?.pinned.has(session.id))
  const links = discordLinks(session)
  const [opening, setOpening] = useState(false), [error, setError] = useState('')
  const openWindow = window.threaddeckDesktop?.openThreadWindow
  async function detach() {
    if (!openWindow || opening) return
    setOpening(true); setError('')
    try { if (!await openWindow(session.id)) setError('Could not open thread window. Try again.') }
    catch { setError('Could not open thread window. Try again.') }
    finally { setOpening(false) }
  }
  return <div className="chat-session-actions">
    {openWindow && <TooltipHint label="Open thread in a separate window"><Button variant="ghost" size="icon" aria-label="Open thread in a separate window" disabled={opening} onClick={() => void detach()}><AppWindow aria-hidden="true" /></Button></TooltipHint>}
    {error && <span role="alert">{error}</span>}
    <CopySessionLink session={session} />
    {pins && <TooltipHint label={pinned ? 'Unpin from Active' : 'Keep this thread in Active'}><Button variant="ghost" size="icon" className="chat-session-pin" aria-label={pinned ? 'Unpin session' : 'Pin session'} aria-pressed={pinned} onClick={() => pins.togglePin(session)}><Pin fill={pinned ? 'currentColor' : 'none'} aria-hidden="true" /></Button></TooltipHint>}
    {links && <TooltipHint label="Open in Discord"><Button asChild variant="ghost" size="icon"><a href={links.browser} target="_blank" rel="noreferrer" aria-label="Open this thread in Discord"><ExternalLink aria-hidden="true" /></a></Button></TooltipHint>}
  </div>
}
