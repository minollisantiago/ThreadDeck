// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { SessionFinder } from './workspace'
import type { Project } from '../../shared/model'

const projects: Project[] = [
  { id: 'a', name: 'ThreadDeck', directory: '/threaddeck', sessions: [] },
  { id: 'b', name: 'Kimaki', directory: '/kimaki', sessions: [] },
  { id: 'c', name: 'Kitchen', directory: '/kitchen', sessions: [] },
]
beforeEach(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
})
afterEach(() => { cleanup(); vi.restoreAllMocks(); Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal'); Reflect.deleteProperty(HTMLDialogElement.prototype, 'close') })

function setup(initialNewThread = false) {
  const create = vi.fn(), select = vi.fn(), newSession = vi.fn(), history = vi.fn()
  render(<SessionFinder projects={projects} sessions={[{ id: 's', projectId: 'a', title: 'Existing session', status: 'idle', updatedAt: 1, agentCount: 0, threadId: 't', guildId: null }]} initialNewThread={initialNewThread} create={create} select={select} close={vi.fn()} history={history} newSession={newSession} />)
  return { create, select, newSession, history }
}

it('offers history search from the session finder without creating a thread', () => {
  const { history, create, newSession } = setup()
  const action = screen.getByRole('button', { name: /Search conversation history/ })
  expect(action.getAttribute('aria-keyshortcuts')).toBe('Control+K Meta+K')
  fireEvent.click(action)
  expect(history).toHaveBeenCalledOnce()
  expect(create).not.toHaveBeenCalled()
  expect(newSession).not.toHaveBeenCalled()
})

it('focuses the dedicated project picker and selects the first project on Enter', () => {
  const { create } = setup(true)
  const input = screen.getByRole('textbox', { name: 'Find a project' })
  expect(document.activeElement).toBe(input)
  expect(screen.getByRole('button', { name: /ThreadDeck/ }).classList.contains('selected')).toBe(true)
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(create).toHaveBeenCalledExactlyOnceWith(projects[0])
})

it('filters and opens an existing session without requesting creation', () => {
  const { select, create, newSession } = setup()
  const input = screen.getByRole('textbox', { name: 'Find a session' })
  fireEvent.change(input, { target: { value: 'Existing' } })
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(select).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ id: 's' }))
  expect(create).not.toHaveBeenCalled()
  expect(newSession).not.toHaveBeenCalled()
})

it('navigates projects, resets selection on fuzzy filtering, and handles no results', () => {
  const { create } = setup(true)
  const input = screen.getByRole('textbox', { name: 'Find a project' })
  fireEvent.keyDown(input, { key: 'ArrowUp' })
  expect(screen.getByRole('button', { name: /ThreadDeck/ }).classList.contains('selected')).toBe(true)
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  expect(screen.getByRole('button', { name: /Kitchen/ }).classList.contains('selected')).toBe(true)
  fireEvent.keyDown(input, { key: 'ArrowUp' })
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(create).toHaveBeenLastCalledWith(projects[1])
  fireEvent.change(input, { target: { value: 'tdk' } })
  expect(screen.getByRole('button', { name: /ThreadDeck/ }).classList.contains('selected')).toBe(true)
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(create).toHaveBeenLastCalledWith(projects[0])
  fireEvent.change(input, { target: { value: 'zzzzzz' } })
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(screen.getByText('No matching projects.')).toBeTruthy()
  expect(create).toHaveBeenCalledTimes(2)
})

it.each([{ ctrlKey: true }, { metaKey: true }])('requests parent-owned creation from any session-finder control with %j', modifiers => {
  const { select, create, newSession } = setup()
  fireEvent.keyDown(screen.getByRole('button', { name: 'Close session finder' }), { key: 'n', ...modifiers })
  expect(newSession).toHaveBeenCalledOnce()
  expect(create).not.toHaveBeenCalled()
  expect(select).not.toHaveBeenCalled()
  // The parent replaces dialogs; an isolated finder does not toggle itself.
  expect(screen.getByRole('textbox', { name: 'Find a session' })).toBeTruthy()
  expect(screen.queryByRole('textbox', { name: 'Find a project' })).toBeNull()
})

it.each([{ ctrlKey: true }, { metaKey: true }])('opens history search through the parent with %j', modifiers => {
  const { history, newSession, create } = setup()
  fireEvent.keyDown(screen.getByRole('textbox'), { key: 'k', ...modifiers })
  expect(history).toHaveBeenCalledOnce()
  expect(newSession).not.toHaveBeenCalled()
  expect(create).not.toHaveBeenCalled()
})

it('highlights projects on pointer movement in the dedicated picker', () => {
  const { create } = setup(true)
  const input = screen.getByRole('textbox', { name: 'Find a project' })
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  fireEvent.mouseMove(screen.getByRole('button', { name: /Kitchen/ }))
  expect(screen.getByRole('button', { name: /Kitchen/ }).classList.contains('selected')).toBe(true)
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(create).toHaveBeenCalledExactlyOnceWith(projects[2])
})

function setupCurrentProject() {
  const create = vi.fn()
  render(<SessionFinder projects={projects} sessions={[]} currentProject={projects[1]} initialNewThread create={create} select={vi.fn()} close={vi.fn()} history={vi.fn()} />)
  return create
}

it.each([{ ctrlKey: true }, { metaKey: true }])('uses the current project for Shift+N with modifiers %j', modifiers => {
  const create = setupCurrentProject()
  fireEvent.keyDown(screen.getByRole('textbox'), { key: 'N', shiftKey: true, ...modifiers })
  expect(create).toHaveBeenCalledExactlyOnceWith(projects[1])
})

it.each([{ ctrlKey: true }, { shiftKey: true }, {}, { ctrlKey: true, shiftKey: true, altKey: true }, { ctrlKey: true, shiftKey: true, repeat: true }, { ctrlKey: true, shiftKey: true, isComposing: true }])('does not create a thread for other N key events %j', modifiers => {
  const create = setupCurrentProject(), input = screen.getByRole('textbox')
  fireEvent.keyDown(input, { key: 'n', ...modifiers })
  expect(create).not.toHaveBeenCalled()
})

it.each([{ ctrlKey: true }, { metaKey: true }])('keeps the creation picker and query unchanged on unshifted N with %j', modifiers => {
  const create = setupCurrentProject()
  const input = screen.getByRole('textbox', { name: 'Find a project' })
  fireEvent.change(input, { target: { value: 'Kim' } })
  fireEvent.keyDown(input, { key: 'n', ...modifiers })
  expect(screen.queryByRole('textbox', { name: 'Find a session' })).toBeNull()
  expect(input.getAttribute('aria-label')).toBe('Find a project')
  expect(input).toHaveProperty('value', 'Kim')
  expect(create).not.toHaveBeenCalled()
})

it('provides an explicit current-project action advertising Ctrl+Shift+N', () => {
  const create = setupCurrentProject()
  expect(screen.getByRole('button', { name: /New session in Kimaki/ }).getAttribute('aria-keyshortcuts')).toBe('Control+Shift+N Meta+Shift+N')
  fireEvent.click(screen.getByRole('button', { name: /New session in Kimaki/ }))
  expect(create).toHaveBeenCalledExactlyOnceWith(projects[1])
})
