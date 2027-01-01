// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { Session, Snapshot } from '../../shared/model'
import { ChatWorkspace } from './workspace'
import { SessionActions } from './session-actions'

vi.mock('../components/desktop-titlebar', () => ({ DesktopTitlebar: () => null }))
vi.mock('./pane', () => ({ ConversationPane: ({ target }: { target: { session: Session } }) => <main data-testid="opened-session">{target.session.id}<SessionActions session={target.session} /></main> }))

afterEach(() => { cleanup(); localStorage.clear(); delete window.threaddeckDesktop; vi.unstubAllGlobals() })
const session = (id: string): Session => ({ id, projectId: 'project', threadId: id, title: id, status: 'idle', agentCount: 0, updatedAt: 100, responseAt: 90, guildId: null })
const snapshot = (sessions: Session[]): Snapshot => ({ projects: [{ id: 'project', name: 'Project', directory: '/project', sessions }], health: 'connected', checkedAt: 100, lastSuccessAt: 100, attentionAvailable: true, inventoryLimited: false, message: null })

it('clears the current pane and saved selection only after a confirmed header deletion succeeds', async () => {
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute('open', '') }
  HTMLDialogElement.prototype.close = function () { this.removeAttribute('open') }
  const requests: unknown[] = []
  let fail = true
  vi.stubGlobal('fetch', vi.fn(async (url, options) => {
    if (url !== '/api/retention') return Response.json({})
    const command = JSON.parse(options.body)
    if (command.action === 'previewThread') return Response.json({ title:'old', count:1, token:'reviewed' })
    requests.push(command)
    return fail ? Response.json({error:'Thread changed'}, {status:409}) : Response.json({count:1})
  }))
  localStorage.setItem('threaddeck:chat-last-session', 'old')
  render(<ChatWorkspace snapshot={{...snapshot([{...session('old'), responseAt:null}]), retentionAvailable:true}} />)
  const trigger = await screen.findByRole('button', {name:'Delete thread'})
  async function confirm() {
    fireEvent.click(trigger)
    const dialog = within(screen.getByRole('dialog', {name:'Delete thread?'}))
    await dialog.findByText(/Discord messages stay/)
    fireEvent.click(dialog.getByRole('button', {name:'Delete thread'}))
  }
  await confirm()
  fireEvent.click(await screen.findByText('Close'))
  expect(localStorage.getItem('threaddeck:chat-last-session')).toBe('old')
  expect(requests).toEqual([{action:'delete', token:'reviewed', confirmation:'DELETE'}])
  fail = false
  await confirm()
  await waitFor(() => expect(screen.queryByTestId('opened-session')).toBeNull())
  expect(localStorage.getItem('threaddeck:chat-last-session')).toBeNull()
})

it('opens the exact notification thread after inventory arrives instead of restoring the previous thread', async () => {
  let navigate: (id: string) => void = () => {}
  const unsubscribe = vi.fn(), viewing = vi.fn(), receipts = vi.fn()
  window.threaddeckDesktop = { control: vi.fn(), onMaximized: () => () => {}, viewing, readReceipts: receipts, onOpenSession: callback => { navigate = callback; return unsubscribe } }
  localStorage.setItem('threaddeck:chat-last-session', 'old')
  localStorage.setItem('threaddeck:read-responses', JSON.stringify({ 'project:old': 90 }))
  const { rerender, unmount } = render(<ChatWorkspace snapshot={null}>Manager</ChatWorkspace>)
  act(() => navigate('notification'))
  rerender(<ChatWorkspace snapshot={snapshot([session('old'), session('notification')])}>Manager</ChatWorkspace>)
  await waitFor(() => expect(screen.getByTestId('opened-session').textContent).toBe('notification'))
  expect(viewing).toHaveBeenLastCalledWith('notification')
  expect(receipts).toHaveBeenCalledWith({ 'project:old': 90 })
  expect(localStorage.getItem('threaddeck:chat-last-session')).toBe('notification')
  unmount()
  expect(unsubscribe).toHaveBeenCalledOnce()
  expect(viewing).toHaveBeenLastCalledWith(null)
})

it('switches an already open workspace when the tray opens another thread', async () => {
  let navigate: (id: string) => void = () => {}
  window.threaddeckDesktop = { control: vi.fn(), onMaximized: () => () => {}, onOpenSession: callback => { navigate = callback; return () => {} } }
  localStorage.setItem('threaddeck:chat-last-session', 'old')
  localStorage.setItem('threaddeck:catch-up-seen', JSON.stringify({ 'project:old': 90, 'project:other': 90 }))
  render(<ChatWorkspace snapshot={snapshot([session('old'), session('other')])}>Manager</ChatWorkspace>)
  await waitFor(() => expect(screen.getByTestId('opened-session').textContent).toBe('old'))
  act(() => navigate('other'))
  await waitFor(() => expect(screen.getByTestId('opened-session').textContent).toBe('other'))
})

it('detached workspace waits for its exact thread and excludes every sidebar control', async () => {
  localStorage.setItem('threaddeck:chat-last-session', 'old')
  const { rerender, container } = render(<ChatWorkspace snapshot={null} detachedSession="detached">Manager must not mount</ChatWorkspace>)
  expect(screen.getByText('Loading thread…')).toBeTruthy()
  expect(screen.queryByText('Manager must not mount')).toBeNull()
  rerender(<ChatWorkspace snapshot={snapshot([session('old')])} detachedSession="detached" />)
  expect(screen.getByText('This thread is unavailable')).toBeTruthy()
  expect(screen.queryByTestId('opened-session')).toBeNull()
  rerender(<ChatWorkspace snapshot={snapshot([session('old'), session('detached')])} detachedSession="detached" />)
  await waitFor(() => expect(screen.getByTestId('opened-session').textContent).toBe('detached'))
  expect(screen.queryByLabelText('Session manager')).toBeNull()
  expect(screen.queryByLabelText('Resize sidebar')).toBeNull()
  expect(screen.queryByLabelText('Close sidebar')).toBeNull()
  expect(container.querySelector('.chat-sidebar-slot')).toBeNull()
  expect(screen.queryByLabelText('Workspace tabs')).toBeNull()
  expect(localStorage.getItem('threaddeck:chat-last-session')).toBe('old')
})
