// @vitest-environment jsdom
import { act, cleanup, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { SessionRow } from './session-row'
import type { Session } from '../../shared/model'

const calls = vi.hoisted(() => ({ row: vi.fn() }))
vi.mock('../hooks/use-change-motion', () => ({ useChangeMotion: () => calls.row() }))
afterEach(() => { cleanup(); calls.row.mockClear(); vi.useRealTimers() })
const session: Session = { id: 'row', threadId: '100000000000000001', projectId: 'project', guildId: null, title: 'Stable row', status: 'idle', updatedAt: 0, agentCount: 0 }

it('skips clock updates until its displayed time changes', () => {
  const props = { session, verified: true, unread: false, markRead: vi.fn() }
  const { rerender } = render(<SessionRow {...props} now={65_000} />)
  calls.row.mockClear()
  rerender(<SessionRow {...props} now={66_000} />)
  expect(calls.row).not.toHaveBeenCalled()
  rerender(<SessionRow {...props} now={120_000} />)
  expect(calls.row).toHaveBeenCalledTimes(1)
})

it('still updates fresh/unread state and the newest interaction handlers', () => {
  vi.useFakeTimers(); vi.setSystemTime(100_000)
  const current = { ...session, responseAt: 99_000 }
  const props = { session: current, verified: true, unread: true, now: 100_000, markRead: vi.fn() }
  const { rerender } = render(<SessionRow {...props} />)
  expect(screen.getByText('Just finished')).toBeTruthy()
  act(() => vi.advanceTimersByTime(19_000))
  expect(screen.getByText('Unread')).toBeTruthy()
  const markRead = vi.fn()
  rerender(<SessionRow {...props} now={119_000} markRead={markRead} />)
  screen.getByRole('button', { name: 'Mark Stable row as read' }).click()
  expect(markRead).toHaveBeenCalledWith(current)
})

it('updates at the fresh-response boundary even if the relative-time label stays the same', () => {
  const props = { session: { ...session, responseAt: 105_000 }, verified: true, unread: true, markRead: vi.fn() }
  const { rerender } = render(<SessionRow {...props} now={104_999} />)
  expect(screen.getByText('Unread')).toBeTruthy()
  calls.row.mockClear()
  rerender(<SessionRow {...props} now={105_000} />)
  expect(calls.row).toHaveBeenCalledTimes(1)
  expect(screen.getByText('Just finished')).toBeTruthy()
})
