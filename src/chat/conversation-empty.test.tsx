// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { ConversationEmpty } from './conversation-empty'
import { ConversationPane } from './pane'
import type { Project } from '../../shared/model'

const renderer = vi.hoisted(() => ({ pause: vi.fn(), dispose: vi.fn(), mount: vi.fn() }))
vi.mock('../plugins/calendar/loom', () => ({ mountCalendarLoom: renderer.mount }))
afterEach(() => { cleanup(); localStorage.clear(); vi.unstubAllGlobals(); vi.restoreAllMocks(); vi.clearAllMocks() })

it('retains the original explanation, exposes task buttons, and cleans up the shared renderer', async () => {
  renderer.mount.mockImplementation((_canvas, mode) => { mode('webgl'); return renderer })
  const choose = vi.fn()
  const view = render(<ConversationEmpty projectName="My project" disabled={false} hasDraft={false} choose={choose} />)
  expect(screen.getByText('Your first prompt creates a linked Kimaki session and Discord thread in My project.')).toBeTruthy()
  expect(screen.queryByRole('heading')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Explain the architecture' }))
  expect(choose).toHaveBeenCalledExactlyOnceWith('Explain the architecture')
  fireEvent.click(await screen.findByRole('button', { name: 'Pause loom animation' }))
  expect(renderer.pause).toHaveBeenLastCalledWith(true)
  fireEvent.click(screen.getByRole('button', { name: 'Resume loom animation' }))
  expect(renderer.pause).toHaveBeenLastCalledWith(false)
  view.unmount()
  expect(renderer.dispose).toHaveBeenCalledOnce()
})

it('keeps task controls available without WebGL but disables them for existing drafts and delivery guards', async () => {
  renderer.mount.mockImplementation((_canvas, mode) => { mode('fallback'); return renderer })
  const choose = vi.fn()
  const view = render(<ConversationEmpty projectName="Test" disabled={false} hasDraft={false} choose={choose} />)
  await waitFor(() => expect(renderer.mount).toHaveBeenCalled())
  expect(screen.queryByRole('button', { name: 'Pause loom animation' })).toBeNull()
  view.rerender(<ConversationEmpty projectName="Test" disabled={false} hasDraft choose={choose} />)
  fireEvent.click(screen.getByRole('button', { name: 'Find missing tests' }))
  expect(choose).not.toHaveBeenCalled()
  expect(screen.getByText('Clear your draft to use a suggestion.')).toBeTruthy()
  view.rerender(<ConversationEmpty projectName="Test" disabled hasDraft={false} choose={choose} />)
  fireEvent.click(screen.getByRole('button', { name: 'Review uncommitted changes' }))
  expect(choose).not.toHaveBeenCalled()
})

it('fills and focuses the real composer without sending or overwriting a draft', async () => {
  renderer.mount.mockImplementation((_canvas, mode) => { mode('fallback'); return renderer })
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => setTimeout(() => callback(0), 0))
  vi.stubGlobal('cancelAnimationFrame', clearTimeout)
  const fetcher = vi.fn((url: string) => {
    if (url.endsWith('/info')) return Promise.resolve(new Response(JSON.stringify({ protocol: 1, kimakiVersion: 'test', actor: 'local-operator', capabilities: ['history', 'changes', 'prompt'] })))
    throw Error(`Unexpected request: ${url}`)
  })
  vi.stubGlobal('fetch', fetcher)
  const project: Project = { id: '100000000000000010', name: 'Test', directory: '/test', sessions: [] }
  render(<ConversationPane target={{ project }} focusRequest={0} mobileSidebar={false} sidebarOpen={false} sidebar={vi.fn()} created={vi.fn()} markRead={vi.fn()} />)
  fireEvent.click(await screen.findByRole('button', { name: 'Review uncommitted changes' }))
  const input = screen.getByRole('textbox', { name: 'Write a prompt' }) as HTMLTextAreaElement
  await waitFor(() => expect(document.activeElement).toBe(input))
  expect(input.value).toBe('Review uncommitted changes')
  expect(input.selectionStart).toBe(input.value.length)
  fireEvent.click(screen.getByRole('button', { name: 'Find missing tests' }))
  expect(input.value).toBe('Review uncommitted changes')
  expect(fetcher.mock.calls.some(([url]) => url.endsWith('/submit'))).toBe(false)
  fireEvent.change(input, { target: { value: '' } })
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: 'Find missing tests' })) })
  expect(input.value).toBe('Find missing tests')
})
