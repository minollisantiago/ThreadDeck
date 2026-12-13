// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { publishedMessageSchema } from '../../shared/chat'
import { PublishedMessages } from './messages'
import { ProfileContext } from '../hooks/use-profile'

const work = vi.hoisted(() => ({ display: vi.fn(), copy: vi.fn(), group: vi.fn() }))
vi.mock('./message-groups', async importOriginal => {
  const original = await importOriginal<typeof import('./message-groups')>()
  return { ...original,
    displayPublishedMessage: (...args: Parameters<typeof original.displayPublishedMessage>) => { work.display(args[0].id); return original.displayPublishedMessage(...args) },
    groupPublishedMessages: (...args: Parameters<typeof original.groupPublishedMessages>) => { work.group(); return original.groupPublishedMessages(...args) },
  }
})
vi.mock('./published-markdown', async importOriginal => {
  const original = await importOriginal<typeof import('./published-markdown')>()
  return { ...original, publishedMarkdown: (...args: Parameters<typeof original.publishedMarkdown>) => { work.copy(args[0].map(message => message.id)); return original.publishedMarkdown(...args) } }
})
const thread = '100000000000000001'
function message(index: number) {
  return publishedMessageSchema.parse({ id: String(BigInt(thread) + BigInt(index + 1)), channel_id: thread, timestamp: '2026-12-01T13:00:00Z', author: { id: index % 3 === 0 ? 'human' : 'bot', username: index % 3 === 0 ? 'Operator' : 'Kimaki', bot: index % 3 !== 0 }, content: `Message ${index}` })
}
const messages = Array.from({ length: 6 }, (_, index) => message(index))
const preview = vi.fn()
const clipboardDescriptor = Object.getOwnPropertyDescriptor(navigator, 'clipboard')
const clearWork = () => { work.display.mockClear(); work.copy.mockClear(); work.group.mockClear() }
afterEach(() => { cleanup(); clearWork(); vi.restoreAllMocks(); if (clipboardDescriptor) Object.defineProperty(navigator, 'clipboard', clipboardDescriptor); else Reflect.deleteProperty(navigator, 'clipboard') })

it('normalizes only a changed streaming message and never regenerates completed copy text', () => {
  const { rerender } = render(<PublishedMessages messages={messages} threadId={thread} preview={preview} busy />)
  clearWork()
  const edited = messages.map((item, index) => index === 5 ? { ...item, content: 'Streaming update' } : item)
  rerender(<PublishedMessages messages={edited} threadId={thread} preview={preview} busy />)
  expect(screen.getByText('Streaming update')).toBeTruthy()
  expect(work.display.mock.calls).toEqual([[messages[5].id]])
  expect(work.copy).not.toHaveBeenCalled()
})

it('appends a continuation without normalizing earlier chunks in the same response', () => {
  const { rerender } = render(<PublishedMessages messages={messages} threadId={thread} preview={preview} busy />)
  clearWork()
  const continuation = { ...message(6), author: messages[5].author, content: 'Continuation' }
  rerender(<PublishedMessages messages={[...messages, continuation]} threadId={thread} preview={preview} busy />)
  expect(work.display.mock.calls).toEqual([[continuation.id]])
  expect(work.copy).not.toHaveBeenCalled()
})

it('finishes a response without regrouping or normalizing it and generates only its new copy text', () => {
  const { rerender } = render(<PublishedMessages messages={messages} threadId={thread} preview={preview} busy />)
  clearWork()
  rerender(<PublishedMessages messages={messages} threadId={thread} preview={preview} />)
  expect(work.group).not.toHaveBeenCalled()
  expect(work.display).not.toHaveBeenCalled()
  expect(work.copy.mock.calls).toEqual([[messages.slice(4).map(item => item.id)]])
  expect(screen.getAllByRole('button', { name: 'Copy Markdown' })).toHaveLength(2)
})

it('rebuilds copy Markdown for a historical edit and copies the new text', async () => {
  const writeText = vi.fn().mockResolvedValue(undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
  const { rerender } = render(<PublishedMessages messages={messages} threadId={thread} preview={preview} busy />)
  clearWork()
  const edited = messages.map((item, index) => index === 1 ? { ...item, content: '**Historical correction**' } : item)
  rerender(<PublishedMessages messages={edited} threadId={thread} preview={preview} busy />)
  expect(work.display.mock.calls).toEqual([[messages[1].id]])
  expect(work.copy).toHaveBeenCalledTimes(1)
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Copy Markdown' })))
  expect(writeText).toHaveBeenCalledWith('**Historical correction**\n\nMessage 2')
})

it('keeps audio playback mounted across streaming edits and uses current attachment handlers', async () => {
  const play = vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function (this: HTMLMediaElement) { this.dispatchEvent(new Event('play')); return Promise.resolve() })
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {})
  const attached = messages.map((item, index) => index === 1 ? { ...item, attachments: [{ id: 'voice', filename: 'voice.ogg', size: 10, content_type: 'audio/ogg', duration_secs: 31 }, { id: 'report', filename: 'report.html', size: 10, content_type: 'text/html' }] } : item)
  const oldPreview = vi.fn(), oldForward = vi.fn()
  const { container, rerender } = render(<PublishedMessages messages={attached} threadId={thread} preview={oldPreview} forwardAudio={oldForward} busy />)
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Play voice.ogg' })))
  const audio = container.querySelector('audio')!
  audio.currentTime = 9
  const edited = attached.map((item, index) => index === 5 ? { ...item, content: 'New stream content' } : item)
  clearWork()
  rerender(<PublishedMessages messages={edited} threadId={thread} preview={oldPreview} forwardAudio={oldForward} busy />)
  expect(container.querySelector('audio')).toBe(audio)
  expect(audio.currentTime).toBe(9)
  expect(screen.getByRole('button', { name: 'Pause voice.ogg' })).toBeTruthy()
  expect(play).toHaveBeenCalledTimes(1)
  expect(work.display.mock.calls).toEqual([[messages[5].id]])
  const newPreview = vi.fn(), newForward = vi.fn()
  rerender(<PublishedMessages messages={edited} threadId={thread} preview={newPreview} forwardAudio={newForward} busy />)
  fireEvent.click(screen.getByRole('button', { name: 'Preview HTML' }))
  fireEvent.click(screen.getByRole('button', { name: 'Use as prompt' }))
  expect(newPreview).toHaveBeenCalledWith('report.html', expect.stringContaining('/attachments/report'))
  expect(newForward).toHaveBeenCalledWith('voice.ogg', expect.stringContaining('/attachments/voice'))
  expect(oldPreview).not.toHaveBeenCalled()
  expect(oldForward).not.toHaveBeenCalled()
})

it('updates profile avatars through memo boundaries without reprocessing message content', () => {
  const attributed = messages.map((item, index) => index === 0 ? { ...item, author: messages[1].author, content: '**ThreadDeck · local operator**\n\nMy prompt' } : item)
  const identity = { profile: null, selection: 'local' as const, pending: false, error: null, refresh: async () => {}, connect: async (_id: string) => {}, useLocal: async () => {} }
  const profile = { id: '100000000000000021', username: 'sam', displayName: 'Sam', avatarUrl: 'https://cdn.discordapp.com/avatars/100000000000000021/abc.png' }
  const { container, rerender } = render(<ProfileContext.Provider value={identity}><PublishedMessages messages={attributed} threadId={thread} preview={preview} /></ProfileContext.Provider>)
  clearWork()
  rerender(<ProfileContext.Provider value={{ ...identity, profile }}><PublishedMessages messages={attributed} threadId={thread} preview={preview} /></ProfileContext.Provider>)
  expect(container.querySelector('.user .chat-avatar img')?.getAttribute('src')).toBe(profile.avatarUrl)
  expect(work.display).not.toHaveBeenCalled()
  expect(work.group).not.toHaveBeenCalled()
  expect(work.copy).not.toHaveBeenCalled()
})

it('updates rich content and copy text when an unchanged-content message receives a callout', async () => {
  const writeText = vi.fn().mockResolvedValue(undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
  const { rerender } = render(<PublishedMessages messages={messages} threadId={thread} preview={preview} busy />)
  clearWork()
  const edited = messages.map((item, index) => index === 1 ? { ...item, components: [{ type: 17, components: [{ type: 10, content: '**New callout**' }] }] } : item)
  rerender(<PublishedMessages messages={edited} threadId={thread} preview={preview} busy />)
  expect(screen.getByText('New callout')).toBeTruthy()
  expect(work.display.mock.calls).toEqual([[messages[1].id]])
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Copy Markdown' })))
  expect(writeText).toHaveBeenCalledWith('Message 1\n\n**New callout**\n\nMessage 2')
})
