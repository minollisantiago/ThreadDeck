// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { Session } from '../../shared/model'
import { SessionRow } from './session-row'

const session: Session = { id: 'ses_context', projectId: 'project', threadId: 'thread', guildId: null, title: 'Context thread', status: 'idle', agentCount: 0, updatedAt: 100 }
afterEach(() => { cleanup(); delete window.threaddeckDesktop })

function setup(openThreadWindow?: (id: string) => Promise<boolean>) {
  if (openThreadWindow) window.threaddeckDesktop = { control: vi.fn(), onMaximized: () => () => {}, openThreadWindow }
  const markRead = vi.fn()
  const { container } = render(<SessionRow session={session} verified now={100} unread={false} markRead={markRead} />)
  const row = container.querySelector<HTMLElement>('.session-row')!
  return { row, markRead }
}

it('opens the right-clicked thread in a native window without marking it read', async () => {
  const open = vi.fn().mockResolvedValue(true)
  const { row, markRead } = setup(open)
  fireEvent.contextMenu(row, { clientX: 50, clientY: 60 })
  fireEvent.click(screen.getByRole('menuitem', { name: 'Open thread in a separate window' }))
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull())
  expect(open).toHaveBeenCalledExactlyOnceWith(session.id)
  expect(markRead).not.toHaveBeenCalled()
  expect(document.activeElement).toBe(row)
})

it('offers the action through the keyboard menu and preserves Escape focus restoration', () => {
  const { row } = setup(vi.fn().mockResolvedValue(true))
  row.focus()
  fireEvent.keyDown(row, { key: 'F10', shiftKey: true })
  fireEvent.keyDown(document.activeElement!, { key: 'Home' })
  fireEvent.keyDown(document.activeElement!, { key: 'ArrowDown' })
  expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Open thread in a separate window' }))
  fireEvent.keyDown(document.activeElement!, { key: 'Escape' })
  expect(screen.queryByRole('menu')).toBeNull()
  expect(document.activeElement).toBe(row)
})

it('does not offer a native window action in a browser', () => {
  const { row } = setup()
  fireEvent.contextMenu(row)
  expect(screen.queryByRole('menuitem', { name: 'Open thread in a separate window' })).toBeNull()
})

it.each([false, new Error('IPC failed')])('keeps the menu available for retry after launch failure: %s', async result => {
  const open = vi.fn().mockImplementationOnce(() => result instanceof Error ? Promise.reject(result) : Promise.resolve(result)).mockResolvedValue(true)
  const { row } = setup(open)
  fireEvent.contextMenu(row)
  fireEvent.click(screen.getByRole('menuitem', { name: 'Open thread in a separate window' }))
  await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Could not open thread window'))
  fireEvent.click(screen.getByRole('menuitem', { name: 'Open thread in a separate window' }))
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull())
  expect(open).toHaveBeenCalledTimes(2)
})
