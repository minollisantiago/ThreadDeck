// @vitest-environment jsdom
import { afterEach, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { Dashboard } from './App'
import { ConversationSearch } from './components/conversation-search'
import { ChatWorkspace } from './chat/workspace'
import type { Session, Snapshot } from '../shared/model'

vi.mock('./chat/pane', () => ({ ConversationPane: ({ target }: { target: { session: Session } }) => <main data-testid="opened-session">{target.session.id}</main> }))

afterEach(() => { cleanup(); vi.unstubAllGlobals(); vi.restoreAllMocks(); localStorage.clear(); Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal'); Reflect.deleteProperty(HTMLDialogElement.prototype, 'close') })
function mockSearch() {
  return vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: true, json: async () => ({ hits: [{ id: 'old', title: 'Buried thread', project: 'Project', threadId: '1561737719133114458', guildId: '1526236793048141935', updatedAt: 1, excerpt: 'hidden electron loading issue', matches: 1 }], indexing: false, indexed: 501, error: null }) }))
}
it.each([true, false])('keeps result activation inside the app when selection returns %s', async handled => {
  mockSearch()
  const onSelect = vi.fn(() => handled)
  render(<ConversationSearch close={vi.fn()} onSelect={onSelect} />)
  const result = await screen.findByRole('button', { name: 'Buried thread' })
  expect(screen.queryAllByRole('link')).toHaveLength(0)
  fireEvent.click(result)
  fireEvent.click(result, { ctrlKey: true })
  fireEvent.keyDown(screen.getByRole('textbox'), { key: 'Enter' })
  expect(onSelect).toHaveBeenCalledTimes(3)
  expect(onSelect).toHaveBeenLastCalledWith(expect.objectContaining({ id: 'old' }))
  expect(screen.queryByRole('alert')?.textContent ?? '').toBe(handled ? '' : 'This thread’s project is unavailable or ambiguous. Choose another thread.')
})
it.each(['fuzzy', 'known', 'history', 'unavailable'])('handles %s results without leaving the workspace', async mode => {
  mockSearch()
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
  const known: Session = { id: 'current-id', title: 'Current session', projectId: 'project', threadId: '1561737719133114458', guildId: null, updatedAt: 1, status: 'idle', agentCount: 0 }
  const snapshot: Snapshot = { projects: [{ id: 'project', name: mode === 'unavailable' ? 'Other project' : 'Project', directory: '/project', sessions: mode === 'known' || mode === 'fuzzy' ? [known] : [] }], health: 'connected', checkedAt: 1, lastSuccessAt: 1, attentionAvailable: true, inventoryLimited: false, message: null }
  render(<ChatWorkspace snapshot={snapshot}>Manager</ChatWorkspace>)
  fireEvent.click(screen.getByRole('button', { name: /Find a conversation/ }))
  if (mode === 'fuzzy') {
    fireEvent.change(screen.getByRole('textbox'), { target: { value: 'crs' } })
    fireEvent.click(screen.getByRole('button', { name: /Current session/ }))
  } else {
    fireEvent.click(screen.getByRole('button', { name: /Search conversation history/ }))
    fireEvent.click(await screen.findByRole('button', { name: 'Buried thread' }))
  }
  expect(screen.queryAllByRole('link')).toHaveLength(0)
  if (mode === 'unavailable') {
    expect(screen.getByRole('alert').textContent).toContain('project is unavailable or ambiguous')
    expect(screen.queryByTestId('opened-session')).toBeNull()
  } else {
    await waitFor(() => expect(screen.getByTestId('opened-session').textContent).toBe(mode === 'history' ? 'old' : 'current-id'))
    expect(screen.queryByRole('dialog')).toBeNull()
  }
})
it('opens with double Space, focuses history search, searches beyond dashboard inventory and restores focus', async () => {
  mockSearch()
  render(<Dashboard snapshot={null} />)
  const trigger = screen.getByRole('button', { name: 'Advanced search' })
  trigger.focus(); trigger.blur()
  fireEvent.keyDown(document.body, { key: ' ', code: 'Space' })
  expect(screen.queryByRole('dialog')).toBeNull()
  fireEvent.keyDown(document.body, { key: ' ', code: 'Space' })
  expect(screen.getByRole('dialog', { name: 'Search conversations' })).toBeTruthy()
  const input = screen.getByRole('textbox', { name: 'Search conversation history' })
  expect(document.activeElement).toBe(input)
  fireEvent.change(input, { target: { value: 'electron' } })
  await screen.findByRole('link', { name: 'Buried thread' })
  expect(fetch).toHaveBeenCalledWith('/api/search?q=electron', expect.anything())
  expect(screen.getByText(/501 conversations indexed/)).toBeTruthy()
  expect(screen.getByText('electron').tagName).toBe('MARK')
  const link = screen.getByRole('link', { name: 'Buried thread' })
  const click = vi.fn((event: Event) => event.preventDefault())
  link.addEventListener('click', click)
  fireEvent.keyDown(input, { key: 'ArrowDown' })
  fireEvent.keyDown(input, { key: 'Enter' })
  expect(click).toHaveBeenCalledOnce()
  fireEvent.keyDown(input, { key: 'Escape' })
  expect(screen.queryByRole('dialog')).toBeNull()
})
it('does not capture spaces in text fields, on buttons, held keys or modified shortcuts', () => {
  render(<Dashboard snapshot={null} />)
  for (const target of [screen.getByRole('searchbox'), screen.getByRole('button', { name: 'Search shortcuts' })]) {
    fireEvent.keyDown(target, { key: ' ', code: 'Space' }); fireEvent.keyDown(target, { key: ' ', code: 'Space' })
  }
  for (const extra of [{ repeat: true }, { ctrlKey: true }, { isComposing: true }]) {
    fireEvent.keyDown(document.body, { key: ' ', ...extra }); fireEvent.keyDown(document.body, { key: ' ', ...extra })
  }
  fireEvent.keyDown(document.body, { key: ' ' }); fireEvent.keyDown(document.body, { key: 'x' }); fireEvent.keyDown(document.body, { key: ' ' })
  expect(screen.queryByRole('dialog')).toBeNull()
})
it('offers a clickable shortcut and reports network errors without stale results', async () => {
  vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')))
  render(<Dashboard snapshot={null} />)
  const trigger = screen.getByRole('button', { name: 'Advanced search' })
  trigger.focus(); fireEvent.click(trigger)
  await screen.findByText('Search unavailable. Retrying…')
  fireEvent.click(screen.getByRole('button', { name: 'Close conversation search' }))
  await waitFor(() => expect(document.activeElement).toBe(trigger))
})
