// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it } from 'vitest'
import { Dashboard } from '../App'
import type { Snapshot } from '../../shared/model'

beforeEach(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterEach(() => { cleanup(); localStorage.clear(); Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal'); Reflect.deleteProperty(HTMLDialogElement.prototype, 'close') })

const sessions = Array.from({ length: 11 }, (_, i) => ({ id: `s-${i}`, projectId: 'p', threadId: String(100000000000000001n + BigInt(i)), guildId: null, title: `Thread ${i}`, status: 'idle' as const, agentCount: 0, updatedAt: 100 - i }))
function setup() {
  localStorage.setItem('threaddeck:pinned-threads', JSON.stringify(sessions.slice(0, 10).map(s => `${s.projectId}:${s.threadId}`)))
  const snapshot: Snapshot = { health: 'connected', checkedAt: 100, lastSuccessAt: 100, attentionAvailable: true, inventoryLimited: false, message: null, projects: [{ id: 'p', name: 'Project', directory: '/project', sessions }] }
  render(<Dashboard snapshot={snapshot} now={100} />)
  fireEvent.click(screen.getByRole('button', { name: 'All sessions' }))
}

it('warns on the eleventh pin, focuses the dialog, restores the trigger and permits replacement after unpinning', () => {
  setup()
  const trigger = screen.getByRole('button', { name: 'Pin Thread 10' })
  trigger.focus(); fireEvent.click(trigger)
  const dialog = screen.getByRole('dialog', { name: 'Pin limit reached' })
  expect(dialog.getAttribute('aria-describedby')).toBeTruthy()
  expect(dialog.textContent).toContain('10 sessions per project/channel')
  expect(dialog.textContent).toContain('Unpin a session in this project')
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Got it' }))
  fireEvent.click(screen.getByRole('button', { name: 'Got it' }))
  expect(document.activeElement).toBe(trigger)
  expect(trigger.getAttribute('aria-pressed')).toBe('false')
  fireEvent.click(screen.getByRole('button', { name: 'Unpin Thread 0' }))
  fireEvent.click(trigger)
  expect(screen.getByRole('button', { name: 'Unpin Thread 10' }).getAttribute('aria-pressed')).toBe('true')
  expect(JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!)).toHaveLength(10)
})

it('also warns from the context menu and restores row focus when dismissed with Escape', () => {
  setup()
  const row = screen.getByText('Thread 10').closest<HTMLElement>('.session-row')!
  fireEvent.contextMenu(row)
  fireEvent.click(screen.getByRole('menuitem', { name: 'Pin to Active' }))
  fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }))
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(document.activeElement).toBe(row)
  expect(JSON.parse(localStorage.getItem('threaddeck:pinned-threads')!)).toHaveLength(10)
})
