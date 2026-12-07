import { SessionRow } from './session-row'
import type { Session } from '../../shared/model'
import type { stateGroups } from '../lib/view'
import { useContext } from 'react'
import { SelectedSession } from '../chat/navigation'
import { PagedList } from './paged-list'

export function StatePanels({ groups, verified, now, unread, markRead, markUnread, graphical }: {
  groups: ReturnType<typeof stateGroups>; verified: boolean; now: number
  unread: ReadonlySet<string>; markRead: (session: Session) => void; markUnread?: (session: Session) => void; graphical: boolean
}) {
  const selected = useContext(SelectedSession)
  return <>{groups.map(group => <section key={group.id} className={`project-panel state-panel state-panel-${group.id}`} aria-labelledby={`state-heading-${group.id}`}>
    <h2 className="state-heading" id={`state-heading-${group.id}`}><span>{group.label}</span>{' '}<span className="project-total">{group.threads.length} {group.threads.length === 1 ? 'thread' : 'threads'}</span></h2>
    <div className={`state-sessions ${graphical ? 'visual-session-grid' : ''}`}>
      <PagedList items={group.threads} itemKey={thread => thread.session.id} selectedKey={selected} label={`${group.label.toLowerCase()} threads`}>{({ session, project }) => <SessionRow session={session} projectName={project.name} verified={verified} now={now} unread={unread.has(session.id)} markRead={markRead} markUnread={markUnread} graphical={graphical} />}</PagedList>
    </div>
  </section>)}</>
}
