// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ConversationPane } from './pane'
import type { PublishedMessage } from '../../shared/chat'
import type { Project, Session } from '../../shared/model'

const state = vi.hoisted(() => ({ messages: [] as PublishedMessage[], loading: false }))
vi.mock('./use-conversation', () => ({ useConversation: () => ({ ...state, before: null, error: '', stale: false, earlier: vi.fn() }) }))
let serial = 0
const message = (id: string, content: string, bot = true): PublishedMessage => ({ id, channel_id: '100000000000000001', content, timestamp: '2026-12-07T00:00:00Z', author: { id: bot ? 'bot' : 'user', username: bot ? 'Agent' : 'Operator', bot }, attachments: [], components: [], embeds: [] })
const rect = (top: number) => ({ top, bottom: top + 100, left: 0, right: 800, width: 800, height: 100, x: 0, y: top, toJSON() {} })
beforeEach(() => {
  state.messages = [message('1', 'Old reply'), message('2', '**ThreadDeck · local operator**\n\nNew prompt')]
  state.loading = false
  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockReturnValue(3000)
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(600)
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    const transcript = this.closest('.chat-transcript') as HTMLElement | null
    return rect(this.matches('[data-message-group]') ? (this.dataset.messageGroup === '5' ? 2000 : 1200) - (transcript?.scrollTop || 0) : 0)
  })
  vi.stubGlobal('fetch', vi.fn(async (url: string) => new Response(JSON.stringify(url.endsWith('/info')
    ? { protocol: 1, kimakiVersion: 'test', actor: 'local-operator', capabilities: ['history', 'changes', 'prompt'] }
    : { entries: [] }))))
})
afterEach(() => { cleanup(); localStorage.clear(); vi.unstubAllGlobals(); vi.restoreAllMocks() })

async function setup() {
  const session: Session = { id: `scroll-${++serial}`, projectId: 'project', threadId: '100000000000000001', guildId: null, title: 'Scroll test', status: 'working', agentCount: 1, updatedAt: 1 }
  const project: Project = { id: 'project', name: 'Project', directory: '/test', sessions: [session] }
  const pane = () => <ConversationPane target={{ session, project }} focusRequest={0} mobileSidebar={false} sidebarOpen={false} sidebar={() => {}} created={() => {}} markRead={() => {}} />
  let view = render(pane())
  const ready = async () => { await waitFor(() => expect(screen.getByLabelText('Conversation messages').getAttribute('aria-busy')).toBe('false')); return screen.getByLabelText('Conversation messages') }
  const node = await ready()
  node.scrollTop = 300; fireEvent.scroll(node)
  return { node, leave: () => view.unmount(), reopen: async () => { view = render(pane()); return ready() }, update: () => view.rerender(pane()) }
}

it('returns to the first new response, not the saved position or the end', async () => {
  const app = await setup()
  app.leave()
  state.messages = [...state.messages, message('3', 'First unseen response'), message('4', 'Another prompt', false), message('5', 'Later response')]
  const node = await app.reopen()
  expect(node.scrollTop).toBe(1168)
  expect(screen.getByRole('button', { name: 'Scroll to latest message' })).toBeTruthy()
})

it('returns to the start of a response that was edited while streaming away', async () => {
  state.messages.push(message('3', 'Partial response'))
  const app = await setup()
  app.leave()
  state.messages = state.messages.map(item => item.id === '3' ? { ...item, content: 'Completed response' } : item)
  expect((await app.reopen()).scrollTop).toBe(1168)
})

it('returns to the start of a grouped response when a continuation arrived away', async () => {
  state.messages.push(message('3', 'Response start'))
  const app = await setup()
  app.leave()
  state.messages = [...state.messages, message('4', 'Response continuation')]
  expect((await app.reopen()).scrollTop).toBe(1168)
})

it('restores the exact saved position when no agent text changed', async () => {
  const app = await setup()
  app.leave()
  state.messages = [...state.messages, message('3', '**ThreadDeck · local operator**\n\nQueued prompt')]
  expect((await app.reopen()).scrollTop).toBe(300)
})

it('detects streamed rich content even when message text stays empty', async () => {
  state.messages.push({ ...message('3', ''), components: [{ type: 10, content: 'Starting' }] })
  const app = await setup()
  app.leave()
  state.messages = state.messages.map(item => item.id === '3' ? { ...item, components: [{ type: 10, content: 'Finished' }] } : item)
  expect((await app.reopen()).scrollTop).toBe(1168)
})

it('does not treat a metadata-only edit as new response text', async () => {
  state.messages.push(message('3', 'Unchanged response'))
  const app = await setup()
  app.leave()
  state.messages = state.messages.map(item => ({ ...item, edited_timestamp: '2026-12-07T01:00:00Z' }))
  expect((await app.reopen()).scrollTop).toBe(300)
})

it('does not overwrite a saved checkpoint while the returning transcript is loading', async () => {
  const app = await setup()
  app.leave()
  state.loading = true
  const reopening = app.reopen()
  fireEvent.scroll(screen.getByLabelText('Conversation messages'))
  state.messages = [...state.messages, message('3', 'New response')]
  state.loading = false
  await act(async () => app.update())
  expect((await reopening).scrollTop).toBe(1168)
})

it('saves the actual position on leaving even without a scroll event', async () => {
  const app = await setup()
  app.node.scrollTop = 720
  app.leave()
  expect((await app.reopen()).scrollTop).toBe(720)
})

it('does not jump when new text arrives while already reading above the bottom', async () => {
  const app = await setup()
  await act(async () => { state.messages = [...state.messages, message('3', 'Live response')]; app.update() })
  expect(app.node.scrollTop).toBe(300)
})

it.each(['Send now / interrupt', 'Queue'])('jumps on %s, follows the reply, then respects scrolling back up', async action => {
  const app = await setup()
  fireEvent.change(screen.getByLabelText('Write a prompt'), { target: { value: 'Follow up' } })
  expect(app.node.scrollTop).toBe(300)
  if (action === 'Queue') fireEvent.click(screen.getByLabelText('Expand composer'))
  fireEvent.click(screen.getByRole('button', { name: action }))
  const transcript = screen.getByLabelText('Conversation messages')
  expect(transcript.scrollTop).toBe(3000)
  expect(screen.queryByLabelText('Scroll to latest message')).toBeNull()

  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockReturnValue(3600)
  await act(async () => { state.messages = [...state.messages, message('3', 'Reply')]; app.update() })
  expect(transcript.scrollTop).toBe(3600)
  transcript.scrollTop = 400; fireEvent.scroll(transcript)
  await act(async () => { state.messages = [...state.messages, message('4', 'Continuation')]; app.update() })
  expect(transcript.scrollTop).toBe(400)
})

it('continues following live responses when already at the bottom', async () => {
  const app = await setup()
  app.node.scrollTop = 2400; fireEvent.scroll(app.node)
  await act(async () => { state.messages = [...state.messages, message('3', 'Live response')]; app.update() })
  expect(app.node.scrollTop).toBe(3000)
})
