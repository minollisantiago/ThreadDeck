// @vitest-environment jsdom
import { act, cleanup, render, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { ChatMarkdown } from './markdown'
import { useDraft } from './drafts'
import { PublishedMessages } from './messages'
import type { PublishedMessage } from '../../shared/chat'

const calls = vi.hoisted(() => ({ markdown: vi.fn(), groups: vi.fn() }))
vi.mock('react-markdown', () => ({ default: ({ children }: { children: string }) => { calls.markdown(children); return <p>{children}</p> } }))
vi.mock('./message-groups', async importOriginal => {
  const original = await importOriginal<typeof import('./message-groups')>()
  return { ...original, groupPublishedMessages: (...args: Parameters<typeof original.groupPublishedMessages>) => { calls.groups(); return original.groupPublishedMessages(...args) } }
})
afterEach(() => { cleanup(); localStorage.clear(); vi.restoreAllMocks(); calls.markdown.mockClear(); calls.groups.mockClear() })

it('does not parse unchanged Markdown when an ancestor updates', () => {
  const { rerender } = render(<ChatMarkdown text="Unchanged history" />)
  calls.markdown.mockClear()
  rerender(<ChatMarkdown text="Unchanged history" />)
  expect(calls.markdown).not.toHaveBeenCalled()
  rerender(<ChatMarkdown text="Live edit" />)
  expect(calls.markdown).toHaveBeenCalledExactlyOnceWith('Live edit')
})

it('does not regroup history on unrelated parent changes, but accepts live edits and new handlers', () => {
  const message: PublishedMessage = { id: '100000000000000002', channel_id: '100000000000000001', timestamp: '2026-12-01T13:00:00Z', author: { id: 'bot', username: 'Kimaki', bot: true }, content: 'History', attachments: [], components: [], embeds: [] }
  const props = { messages: [message], threadId: message.channel_id, preview: vi.fn() }
  const { rerender } = render(<PublishedMessages {...props} />)
  calls.groups.mockClear()
  rerender(<PublishedMessages {...props} />)
  expect(calls.groups).not.toHaveBeenCalled()
  rerender(<PublishedMessages {...props} messages={[{ ...message, content: 'Edited' }]} />)
  expect(calls.groups).toHaveBeenCalledTimes(1)
  calls.groups.mockClear()
  rerender(<PublishedMessages {...props} preview={vi.fn()} />)
  expect(calls.groups).toHaveBeenCalledTimes(1)
})

it('keeps caret-only updates in memory until a lifecycle checkpoint', () => {
  let renders = 0
  const { result } = renderHook(() => { renders++; return useDraft('performance-selection') })
  act(() => result.current.save({ text: 'hello', anchor: 5, head: 5 }))
  const writes = vi.spyOn(Storage.prototype, 'setItem')
  const before = renders
  act(() => result.current.save({ anchor: 2, head: 2 }))
  expect(result.current.current.current.head).toBe(2)
  expect(renders).toBe(before)
  expect(writes).not.toHaveBeenCalled()
  act(() => window.dispatchEvent(new Event('pagehide')))
  expect(JSON.parse(localStorage.getItem(result.current.owner)!).head).toBe(2)
})

it('never lets a selection checkpoint overwrite a newer cross-window draft', () => {
  const { result, unmount } = renderHook(() => useDraft('performance-conflict'))
  act(() => result.current.save({ text: 'local', anchor: 5, head: 5 }))
  act(() => result.current.save({ anchor: 1, head: 1 }))
  const remote = { ...result.current.current.current, text: 'remote', revision: 'another-window' }
  localStorage.setItem(result.current.owner, JSON.stringify(remote))
  unmount()
  expect(JSON.parse(localStorage.getItem(result.current.owner)!)).toEqual(remote)
})

it('keeps the latest caret across rerenders and persists content edits immediately', () => {
  const { result, rerender } = renderHook(() => useDraft('performance-selection-current'))
  act(() => result.current.save({ text: 'hello', anchor: 5, head: 5 }))
  const revision = result.current.current.current.revision
  act(() => result.current.save({ anchor: 1, head: 1 }))
  rerender()
  expect(result.current.draft.head).toBe(1)
  expect(result.current.current.current.head).toBe(1)
  act(() => window.dispatchEvent(new Event('blur')))
  const checkpoint = JSON.parse(localStorage.getItem(result.current.owner)!)
  expect(checkpoint.head).toBe(1)
  expect(checkpoint.revision).toBe(revision)
  act(() => result.current.save({ text: 'edited' }))
  const edited = JSON.parse(localStorage.getItem(result.current.owner)!)
  expect(edited.text).toBe('edited')
  expect(edited.head).toBe(1)
  expect(edited.revision).not.toBe(revision)
  const writes = vi.spyOn(Storage.prototype, 'setItem')
  act(() => result.current.save({ text: 'edited' }))
  expect(writes).not.toHaveBeenCalled()
})
