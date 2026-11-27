import { useContext } from 'react'
import { ExternalLink, Pin } from 'lucide-react'
import { discordLinks, type Session } from '../../shared/model'
import { Button } from '../components/ui/button'
import { TooltipHint } from '../components/ui/tooltip'
import { PinnedSessions } from '../hooks/use-pinned'
import { CopySessionLink } from './session-link'

export function SessionActions({ session }: { session: Session }) {
  const pins = useContext(PinnedSessions), pinned = Boolean(pins?.pinned.has(session.id))
  const links = discordLinks(session)
  return <div className="chat-session-actions">
    <CopySessionLink session={session} />
    {pins && <TooltipHint label={pinned ? 'Unpin from Active' : 'Keep this thread in Active'}><Button variant="ghost" size="icon" className="chat-session-pin" aria-label={pinned ? 'Unpin session' : 'Pin session'} aria-pressed={pinned} onClick={() => pins.togglePin(session)}><Pin fill={pinned ? 'currentColor' : 'none'} aria-hidden="true" /></Button></TooltipHint>}
    {links && <TooltipHint label="Open in Discord"><Button asChild variant="ghost" size="icon"><a href={links.browser} target="_blank" rel="noreferrer" aria-label="Open this thread in Discord"><ExternalLink aria-hidden="true" /></a></Button></TooltipHint>}
  </div>
}
