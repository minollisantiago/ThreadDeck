// @vitest-environment jsdom
import { afterEach, expect, it } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { Dashboard } from './App'
import type { Snapshot } from '../shared/model'

afterEach(() => { cleanup(); localStorage.clear() })
const snapshot: Snapshot = {
  health: 'connected', checkedAt: 100, lastSuccessAt: 100, attentionAvailable: true, inventoryLimited: false, message: null,
  projects: [{ id: 'project', name: 'Project', directory: '/project', sessions: [
    { id: 'one', projectId: 'project', threadId: 'thread-one', guildId: null, title: 'First thread', status: 'working', agentCount: 1, updatedAt: 100 },
    { id: 'two', projectId: 'project', threadId: 'thread-two', guildId: null, title: 'Second thread', status: 'working', agentCount: 1, updatedAt: 100 },
  ] }],
}

it('only marks threads through the menu, persists Later, and lets the user remove it', () => {
  const view = render(<Dashboard snapshot={snapshot} now={100} />)
  const first = view.container.querySelector<HTMLElement>('[data-session-id="one"]')!
  expect(first.textContent).not.toContain('Later')
  fireEvent.contextMenu(first)
  fireEvent.click(screen.getByRole('menuitem', { name: 'Save for later' }))
  expect(view.container.querySelector('[data-session-id="one"]')?.textContent).toContain('Later')
  fireEvent.click(screen.getByRole('button', { name: 'Later' }))
  expect(view.container.querySelector('[data-session-id="two"]')).toBeNull()
  expect(view.container.querySelector('[data-session-id="one"]')).toBeTruthy()
  expect(view.container.querySelector('[data-session-id="one"]')?.textContent).toContain('Later')
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'Second' } })
  expect(screen.getByText('No matching sessions')).toBeTruthy()
  view.unmount()

  const idle = structuredClone(snapshot)
  idle.projects[0].sessions[0].status = 'idle'
  idle.projects[0].sessions[0].agentCount = 0
  const restored = render(<Dashboard snapshot={idle} now={100} />)
  expect(restored.container.querySelector('[data-session-id="one"]')).toBeNull()
  restored.rerender(<Dashboard snapshot={snapshot} now={100} />)
  expect(restored.container.querySelector('[data-session-id="one"]')?.textContent).toContain('Later')
  restored.rerender(<Dashboard snapshot={idle} now={100} />)
  expect(restored.container.querySelector('[data-session-id="one"]')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'All sessions' }))
  const row = restored.container.querySelector<HTMLElement>('[data-session-id="one"]')!
  expect(row.textContent).toContain('Later')
  restored.rerender(<Dashboard snapshot={{ ...snapshot, projects: [{ ...snapshot.projects[0], sessions: snapshot.projects[0].sessions.map(s => ({ ...s, updatedAt: 200 })) }] }} now={200} />)
  expect(row.textContent).toContain('Later')
  fireEvent.keyDown(row, { key: 'F10', shiftKey: true })
  fireEvent.click(screen.getByRole('menuitem', { name: 'Remove from Later' }))
  expect(row.textContent).not.toContain('Later')
  fireEvent.click(screen.getByRole('button', { name: 'Later' }))
  expect(restored.container.querySelector('.session-row')).toBeNull()
})

it('synchronizes user tags from another window without requiring verified live status', () => {
  const view = render(<Dashboard snapshot={snapshot} transportError now={100} />)
  localStorage.setItem('threaddeck:later-threads', JSON.stringify(['project:thread-two']))
  fireEvent(window, new StorageEvent('storage', { key: 'threaddeck:later-threads' }))
  fireEvent.click(screen.getByRole('button', { name: 'Later' }))
  expect(view.container.querySelector('[data-session-id="one"]')).toBeNull()
  expect(view.container.querySelector('[data-session-id="two"]')?.textContent).toContain('Later')
})
