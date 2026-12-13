import { memo, useCallback, useContext, useRef, useState } from 'react'
import { CircleAlert, CirclePause, ExternalLink, LoaderCircle, Pin, ShieldQuestion, Users } from 'lucide-react'
import { discordLinks, isAttention, type Session } from '../../shared/model'
import { relativeTime } from '../lib/view'
import { useChangeMotion } from '../hooks/use-change-motion'
import { Badge } from './ui/badge'
import { Button } from './ui/button'
import { TooltipHint } from './ui/tooltip'
import { SessionContextMenu } from './session-context-menu'
import { useSelectedSession, useSessionNavigation } from '../chat/navigation'
import { PinnedSessions } from '../hooks/use-pinned'
import { LaterSessions } from '../hooks/use-later'
import { RenameSessionDialog } from './rename-session-dialog'
import { isJustFinished, SessionUnreadPill } from './session-unread-pill'

const labels = { working: 'Working', idle: 'Idle', error: 'Error', input: 'Input requested', permission: 'Permission needed' }

type SessionRowProps = {
  session: Session; verified: boolean; now: number; unread: boolean; markRead: (session: Session) => void; markUnread?: (session: Session) => void; graphical?: boolean; projectName?: string
}
export const SessionRow = memo(function SessionRow({ session, verified, now, unread, markRead, markUnread, graphical = false, projectName }: SessionRowProps) {
  const openSession = useSessionNavigation()
  const selected = useSelectedSession() === session.id
  const pins = useContext(PinnedSessions), pinned = Boolean(pins?.pinned.has(session.id))
  const saved = useContext(LaterSessions), later = Boolean(saved?.later.has(session.id))
  const row = useRef<HTMLDivElement>(null)
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null)
  const [renaming, setRenaming] = useState(false)
  const closeMenu = useCallback((restoreFocus = false) => {
    setMenu(null)
    if (restoreFocus) row.current?.focus()
  }, [])
  const links = discordLinks(session)
  const status = verified ? session.status : 'unknown'
  const attention = verified && isAttention(session.status)
  const flags = useRef<HTMLDivElement>(null)
  useChangeMotion(flags, `${status}:${unread}:${unread ? session.responseAt ?? '' : ''}`, 120, 2)
  const Icon = status === 'working' ? LoaderCircle : status === 'idle' ? CirclePause : status === 'permission' ? ShieldQuestion : CircleAlert
  return <TooltipHint followCursor disabled={Boolean(menu)} label={<div className="session-tooltip"><strong>{session.title}</strong><span>Updated {relativeTime(session.updatedAt, now)}</span><time dateTime={new Date(session.updatedAt).toISOString()}>{new Date(session.updatedAt).toLocaleString()}</time></div>}><div ref={row} tabIndex={0} aria-haspopup="menu" className={`session-row ${attention || unread ? 'session-attention' : ''} ${unread ? 'session-unread' : ''} ${graphical ? 'session-tile' : ''}`} data-session-id={session.id} data-state={status} data-selected={selected} onContextMenu={event => {
    event.preventDefault()
    event.stopPropagation()
    setMenu({ x: event.clientX, y: event.clientY })
  }} onKeyDown={event => {
    if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) {
      event.preventDefault()
      const rect = event.currentTarget.getBoundingClientRect()
      setMenu({ x: rect.left, y: rect.bottom })
    }
  }}>
    {(attention || unread) && <span className="session-attention-marker" aria-hidden="true" />}
    {graphical && <span className={`session-glyph glyph-${status}`} aria-hidden="true"><Icon /></span>}
    <div className="session-copy">
      {projectName && <span className="session-project"><span className="channel-hash" aria-hidden="true">#</span> {projectName}</span>}
      {openSession ? <button className="session-title" onClick={() => openSession(session)}>{session.title}</button> : <span className="session-title">{session.title}</span>}
    </div>
    <div className="session-flags" ref={flags}>
      {later && <Badge className="status status-later">Later</Badge>}
      {unread && <SessionUnreadPill session={session} verified={verified} now={now} markRead={markRead} />}
      {(!unread || status !== 'idle') && <TooltipHint label={verified && session.agentCount > 1 ? `${session.agentCount} agents` : undefined}><Badge className={`status status-${status}`}><span className="status-dot" />{status === 'unknown' ? 'Unknown' : labels[status]}</Badge></TooltipHint>}
    </div>
    {graphical && <div className="session-tile-meta"><span>Updated {relativeTime(session.updatedAt, now)}</span>{verified && session.agentCount > 0 && <span><Users aria-hidden="true" />{session.agentCount} {session.agentCount === 1 ? 'agent' : 'agents'}</span>}</div>}
    <div className="session-actions">
      {pins && <TooltipHint label={pinned ? 'Unpin from Active' : 'Keep this thread in Active'}><button className="session-pin" data-pinned={pinned} aria-label={`${pinned ? 'Unpin' : 'Pin'} ${session.title}`} aria-pressed={pinned} onClick={() => pins.togglePin(session)}><Pin size={13} fill={pinned ? 'currentColor' : 'none'} aria-hidden="true" /></button></TooltipHint>}
      {links && <TooltipHint label="Open in Discord"><Button asChild variant="ghost" size="icon" className="browser-link"><a href={links.browser} target="_blank" rel="noreferrer" aria-label={`Open ${session.title} in Discord`} onClick={() => markRead(session)} onAuxClick={event => { if (event.button === 1) markRead(session) }}><ExternalLink /></a></Button></TooltipHint>}
    </div>
    {menu && <SessionContextMenu {...menu} sessionId={session.id} unread={unread} markRead={() => markRead(session)} markUnread={markUnread ? () => markUnread(session) : undefined} close={closeMenu} pinned={pinned} togglePin={pins ? () => pins.togglePin(session) : undefined} rename={session.threadId ? () => setRenaming(true) : undefined} later={later} toggleLater={saved ? () => saved.toggleLater(session) : undefined} />}
    {renaming && <RenameSessionDialog session={session} close={() => { setRenaming(false); row.current?.focus() }} />}
  </div></TooltipHint>
}, (before, after) => {
  // A clock tick matters only if visible/tooltip text or freshness changes.
  // Keep every non-clock prop (including callbacks) in the comparison. Context
  // updates and the unread pill's own expiry timer still bypass this bailout.
  return before.session === after.session && before.verified === after.verified && before.unread === after.unread
    && before.markRead === after.markRead && before.markUnread === after.markUnread
    && before.graphical === after.graphical && before.projectName === after.projectName
    && relativeTime(before.session.updatedAt, before.now) === relativeTime(after.session.updatedAt, after.now)
    && (!after.unread || isJustFinished(before.session, before.verified, before.now) === isJustFinished(after.session, after.verified, after.now))
})
