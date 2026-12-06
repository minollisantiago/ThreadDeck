// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { Session } from '../../shared/model'
import { PinnedSessions } from '../hooks/use-pinned'
import { SessionActions } from './session-actions'

const session: Session = { id: 'ses_actions', title: 'Session actions', projectId: 'project', guildId: '1526236793048141935', threadId: '1575615184180088936', status: 'idle', agentCount: 0, updatedAt: 1 }
afterEach(() => { cleanup(); delete window.threaddeckDesktop })

it('places a pin toggle beside the session link and uses matching ghost icon actions', () => {
  const togglePin = vi.fn()
  const { rerender } = render(<PinnedSessions.Provider value={{ pinned: new Set(), togglePin }}><SessionActions session={session} /></PinnedSessions.Provider>)
  const copy = screen.getByRole('button', { name: 'Copy session link' })
  const pin = screen.getByRole('button', { name: 'Pin session' })
  const discord = screen.getByRole('link', { name: 'Open this thread in Discord' })
  expect(copy.parentElement?.nextElementSibling).toBe(pin)
  expect(pin.getAttribute('aria-pressed')).toBe('false')
  expect(pin.className).toContain('chat-session-pin')
  for (const action of [copy, pin, discord]) {
    expect(action.className).toContain('hover:bg-secondary')
    expect(action.className).toContain('size-9')
    expect(action.textContent).toBe('')
  }
  expect(discord.getAttribute('href')).toBe(`https://discord.com/channels/${session.guildId}/${session.threadId}`)
  expect(discord.getAttribute('target')).toBe('_blank')
  fireEvent.click(pin)
  expect(togglePin).toHaveBeenCalledWith(session)
  rerender(<PinnedSessions.Provider value={{ pinned: new Set([session.id]), togglePin }}><SessionActions session={session} /></PinnedSessions.Provider>)
  const unpin = screen.getByRole('button', { name: 'Unpin session' })
  expect(unpin.getAttribute('aria-pressed')).toBe('true')
  expect(unpin.querySelector('svg')?.getAttribute('fill')).toBe('currentColor')
  fireEvent.click(unpin)
  expect(togglePin).toHaveBeenCalledTimes(2)
})

it('does not offer Discord actions without a valid session link', () => {
  render(<SessionActions session={{ ...session, guildId: null }} />)
  expect(screen.queryByRole('link')).toBeNull()
  expect(screen.queryByRole('button')).toBeNull()
})

it('requests a native thread window by session ID and reports launch failures', async () => {
  const openThreadWindow = vi.fn().mockResolvedValue(false)
  window.threaddeckDesktop = { control: vi.fn(), onMaximized: () => () => {}, openThreadWindow }
  render(<SessionActions session={session} />)
  fireEvent.click(screen.getByRole('button', { name: 'Open thread in a separate window' }))
  expect(openThreadWindow).toHaveBeenCalledWith(session.id)
  await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Could not open'))
})
