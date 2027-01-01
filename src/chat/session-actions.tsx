import { useContext, useState, type ReactNode } from 'react'
import { AppWindow, Bookmark, BookmarkMinus, CheckCheck, ExternalLink, Mail, Pencil, Pin, PinOff, Trash2 } from 'lucide-react'
import { RequestThreadDeletion } from '../components/thread-deletion'
import { discordLinks, type Session } from '../../shared/model'
import { Button } from '../components/ui/button'
import { TooltipHint } from '../components/ui/tooltip'
import { LaterSessions } from '../hooks/use-later'
import { PinnedSessions } from '../hooks/use-pinned'
import { CopySessionLink } from './session-link'

type SessionActionsProps = {
  session: Session
  unread?: boolean
  markRead?: (session: Session) => void
  markUnread?: (session: Session) => void
  rename?: () => void
  closeMenu?: (restoreFocus?: boolean) => void
}

export function SessionActions({ session, unread = false, markRead, markUnread, rename, closeMenu }: SessionActionsProps) {
  const pins = useContext(PinnedSessions), pinned = Boolean(pins?.pinned.has(session.id))
  const saved = useContext(LaterSessions), later = Boolean(saved?.later.has(session.id))
  const requestDeletion = useContext(RequestThreadDeletion)
  const links = discordLinks(session)
  const [opening, setOpening] = useState(false), [error, setError] = useState('')
  const openWindow = window.threaddeckDesktop?.openThreadWindow
  async function detach() {
    if (!openWindow || opening) return
    setOpening(true); setError('')
    try {
      if (await openWindow(session.id)) closeMenu?.(true)
      else setError('Could not open thread window. Try again.')
    }
    catch { setError('Could not open thread window. Try again.') }
    finally { setOpening(false) }
  }
  function action(label: string, icon: ReactNode, run: () => void, { disabled = false, pressed, name = label, className }: {
    disabled?: boolean; pressed?: boolean; name?: string; className?: string
  } = {}) {
    if (closeMenu) return <button role="menuitem" className={className} aria-disabled={disabled} onClick={() => {
      if (disabled) return
      closeMenu(true); run()
    }}>{icon}{label}</button>
    return <TooltipHint label={label}><Button variant="ghost" size="icon" className={className} aria-label={name} aria-pressed={pressed} disabled={disabled} onClick={run}>{icon}</Button></TooltipHint>
  }
  function openDiscord() { markRead?.(session); closeMenu?.(true) }
  const discord = links && <a role={closeMenu ? 'menuitem' : undefined} href={links.browser} target="_blank" rel="noopener noreferrer" aria-label={closeMenu ? undefined : 'Open this thread in Discord'} onClick={openDiscord} onAuxClick={event => { if (event.button === 1) openDiscord() }}>
    <ExternalLink aria-hidden="true" />{closeMenu && 'Open in Discord'}
  </a>
  const actions = <>
    {markRead && action('Mark as read', <CheckCheck aria-hidden="true" />, () => markRead(session), { disabled: !unread })}
    {markUnread && action('Mark as unread', <Mail aria-hidden="true" />, () => markUnread(session), { disabled: unread })}
    {saved && action(later ? 'Remove from Later' : 'Save for later', later ? <BookmarkMinus aria-hidden="true" /> : <Bookmark aria-hidden="true" />, () => saved.toggleLater(session), { pressed: later })}
    <CopySessionLink session={session} closeMenu={closeMenu} />
    {pins && action(pinned ? 'Unpin from Active' : 'Pin to Active', closeMenu && pinned ? <PinOff aria-hidden="true" /> : <Pin fill={pinned ? 'currentColor' : 'none'} aria-hidden="true" />, () => pins.togglePin(session), {
      name: pinned ? 'Unpin session' : 'Pin session', pressed: pinned, className: 'chat-session-pin',
    })}
    {discord && (closeMenu ? discord : <TooltipHint label="Open in Discord"><Button asChild variant="ghost" size="icon">{discord}</Button></TooltipHint>)}
    {openWindow && (closeMenu
      ? <button role="menuitem" aria-disabled={opening} aria-busy={opening} onClick={detach}><AppWindow aria-hidden="true" />New window</button>
      : <TooltipHint label="New window"><Button variant="ghost" size="icon" aria-label="Open thread in a separate window" disabled={opening} onClick={detach}><AppWindow aria-hidden="true" /></Button></TooltipHint>)}
    {error && <p role="alert">{error}</p>}
    {session.threadId && rename && action('Rename…', <Pencil aria-hidden="true" />, rename)}
    {session.threadId && requestDeletion && action('Delete thread…', <Trash2 aria-hidden="true" />, () => requestDeletion(session), { className: 'delete-thread', name: 'Delete thread' })}
  </>
  return closeMenu ? actions : <div className="chat-session-actions">{actions}</div>
}
