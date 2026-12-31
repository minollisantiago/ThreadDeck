// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { Dashboard } from './App'
import type { Session, Snapshot } from '../shared/model'
import { dayMs } from './lib/session-cleanup'

const now = 100 * dayMs
const session = (id: string, patch: Partial<Session> = {}): Session => ({ id, projectId: 'p', threadId: `thread-${id}`, guildId: null, title: `Conversation ${id}`, status: 'idle', agentCount: 0, updatedAt: dayMs, activityAt: dayMs, cleanupCheckedAt: now, cleanupProtected: false, ...patch })
const snapshot = (rows = [session('old'), session('recent', { activityAt: now })]): Snapshot => ({ health: 'connected', checkedAt: now, lastSuccessAt: now, attentionAvailable: true, inventoryLimited: false, message: null, projects: [{ id: 'p', name: 'Project', directory: '/p', sessions: rows }] })
const manage = () => { fireEvent.keyDown(screen.getByRole('button', { name: 'Thread options' }), { key: 'Enter' }); fireEvent.click(screen.getByRole('menuitem', { name: 'Manage threads' })); return screen.getByRole('main', { name: 'Manage conversations' }) }
const showAll = () => {
  fireEvent.click(screen.getByRole('button', { name: 'All sessions' }))
  const project = screen.queryByRole('button', { name: /^Project /, expanded: false })
  if (project) fireEvent.click(project)
}
beforeEach(() => {
  vi.spyOn(Date, 'now').mockReturnValue(now)
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute('open', '') }
  HTMLDialogElement.prototype.close = function () { this.removeAttribute('open') }
})
afterEach(() => { cleanup(); localStorage.clear(); vi.restoreAllMocks() })

it('hides old threads from normal lists, retains full management search, and restores across remounts', () => {
  const source = snapshot(), original = structuredClone(source)
  const view = render(<Dashboard snapshot={source} now={now} />)
  showAll()
  expect(view.container.querySelector('[data-session-id="old"]')).toBeNull()
  const dialog = manage()
  expect(within(dialog).getByText('Conversation old')).toBeTruthy()
  fireEvent.change(within(dialog).getByRole('textbox', { name: 'Search managed conversations' }), { target: { value: 'not here' } })
  expect(within(dialog).queryByText('Conversation old')).toBeNull()
  fireEvent.change(within(dialog).getByRole('textbox', { name: 'Search managed conversations' }), { target: { value: 'old' } })
  fireEvent.click(within(dialog).getByRole('button', { name: 'Restore Conversation old' }))
  expect(view.container.querySelector('[data-session-id="old"]')).toBeTruthy()
  expect(source).toEqual(original)
  view.unmount()
  const again = render(<Dashboard snapshot={source} now={now} />)
  showAll()
  expect(again.container.querySelector('[data-session-id="old"]')).toBeTruthy()
})

it('protects local pins, Later, drafts and unresolved submissions', () => {
  localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(['p:thread-pin']))
  localStorage.setItem('threaddeck:later-threads', JSON.stringify(['p:thread-later']))
  localStorage.setItem('threaddeck:chat-draft:v1:draft', JSON.stringify({ text: 'Work in progress', files: [] }))
  localStorage.setItem('threaddeck:chat-operation:pending', JSON.stringify({ id: 'pending' }))
  const view = render(<Dashboard snapshot={snapshot(['pin', 'later', 'draft', 'pending', 'old'].map(id => session(id)))} now={now} />)
  showAll()
  for (const id of ['pin', 'later', 'draft', 'pending']) expect(view.container.querySelector(`[data-session-id="${id}"]`)).toBeTruthy()
  expect(view.container.querySelector('[data-session-id="old"]')).toBeNull()
})

it('saves and synchronizes policy settings and preserves existing hidden sessions when disabled', () => {
  render(<Dashboard snapshot={snapshot()} now={now} />)
  const dialog = manage()
  expect(within(dialog).getByRole('checkbox').getAttribute('checked')).not.toBeNull()
  expect((within(dialog).getByRole('spinbutton') as HTMLInputElement).value).toBe('30')
  fireEvent.click(within(dialog).getByRole('checkbox'))
  fireEvent.change(within(dialog).getByRole('spinbutton'), { target: { value: '7' } })
  fireEvent.click(within(dialog).getByRole('button', { name: 'Save policy' }))
  const stored = JSON.parse(localStorage.getItem('threaddeck:session-cleanup:v1')!)
  expect(stored.settings).toEqual({ enabled: false, days: 7 })
  expect(within(dialog).getByRole('button', { name: 'Restore Conversation old' })).toBeTruthy()
  stored.settings = { enabled: true, days: 90 }
  localStorage.setItem('threaddeck:session-cleanup:v1', JSON.stringify(stored))
  fireEvent(window, new StorageEvent('storage', { key: 'threaddeck:session-cleanup:v1' }))
  fireEvent.click(within(dialog).getByRole('button', { name: 'Back to threads' }))
  const reopened = manage()
  expect((within(reopened).getByRole('spinbutton') as HTMLInputElement).value).toBe('90')
})

it('resurfaces hidden work when it runs or gains recent descendant activity', () => {
  const view = render(<Dashboard snapshot={snapshot()} now={now} />)
  showAll()
  expect(view.container.querySelector('[data-session-id="old"]')).toBeNull()
  view.rerender(<Dashboard snapshot={snapshot([session('old', { status: 'working', agentCount: 1 })])} now={now} />)
  expect(view.container.querySelector('[data-session-id="old"]')).toBeTruthy()
})

it('pauses on corrupt/unavailable preferences instead of silently applying defaults', () => {
  localStorage.setItem('threaddeck:session-cleanup:v1', '{broken')
  const view = render(<Dashboard snapshot={snapshot()} now={now} />)
  showAll()
  expect(view.container.querySelector('[data-session-id="old"]')).toBeTruthy()
  expect(within(manage()).getByText(/Cleanup is paused because local preferences/)).toBeTruthy()
})

it('browses beyond the sidebar window with project/title filtering and bounded pages', () => {
  render(<Dashboard snapshot={snapshot(Array.from({ length: 75 }, (_, index) => session(`history-${index}`)))} now={now} />)
  const dialog = manage()
  expect(within(dialog).getAllByRole('listitem')).toHaveLength(50)
  fireEvent.click(within(dialog).getByRole('button', { name: 'Next' }))
  expect(within(dialog).getAllByRole('listitem')).toHaveLength(25)
  fireEvent.change(within(dialog).getByRole('textbox', { name: 'Search managed conversations' }), { target: { value: 'history-74' } })
  expect(within(dialog).getAllByRole('listitem')).toHaveLength(1)
  expect(within(dialog).getByText('Conversation history-74')).toBeTruthy()
})

it('restores visibility immediately when a hidden conversation is pinned in another window', () => {
  const view = render(<Dashboard snapshot={snapshot()} now={now} />)
  showAll()
  expect(view.container.querySelector('[data-session-id="old"]')).toBeNull()
  localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(['p:thread-old']))
  fireEvent(window, new StorageEvent('storage', { key: 'threaddeck:pinned-threads' }))
  expect(view.container.querySelector('[data-session-id="old"]')).toBeTruthy()
})
