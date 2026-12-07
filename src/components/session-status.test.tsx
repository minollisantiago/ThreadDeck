// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react'
import { afterEach, expect, it } from 'vitest'
import type { Session } from '../../shared/model'
import { SessionStatus } from './session-status'

afterEach(cleanup)
const session: Session = { id: 'session', projectId: 'project', threadId: '100000000000000001', guildId: null, title: 'Thread', status: 'working', agentCount: 1, updatedAt: 0 }

it.each([
  ['working', 'Working'], ['idle', 'Idle'], ['input', 'Input requested'],
  ['permission', 'Permission needed'], ['error', 'Error'],
] as const)('shows the live %s status with a readable label', (status, label) => {
  render(<SessionStatus session={{ ...session, status }} verified />)
  expect(screen.getByLabelText(`Thread status: ${label}`).textContent).toBe(label)
})

it('updates from live status to unknown when the snapshot cannot be verified', () => {
  const view = render(<SessionStatus session={session} verified />)
  expect(screen.getByLabelText('Thread status: Working')).toBeTruthy()
  view.rerender(<SessionStatus session={{ ...session, status: 'idle' }} verified />)
  expect(screen.getByLabelText('Thread status: Idle')).toBeTruthy()
  view.rerender(<SessionStatus session={session} verified={false} />)
  expect(screen.getByLabelText('Thread status: Unknown')).toBeTruthy()
  expect(screen.queryByLabelText('Thread status: Working')).toBeNull()
})
