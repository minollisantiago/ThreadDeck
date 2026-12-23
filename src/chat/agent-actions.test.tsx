// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { PublishedMessages } from './messages'
import { publishedMessageSchema } from '../../shared/chat'

afterEach(() => { cleanup(); vi.unstubAllGlobals() })
const customId = 'action_button:0123456789abcdef:0'
const message = publishedMessageSchema.parse({ id: '100000000000000002', channel_id: '100000000000000001', timestamp: '2026-12-23T00:00:00Z', author: { id: 'bot', username: 'Kimaki', bot: true }, components: [{ type: 1, components: [{ type: 2, label: 'Adaptive shimmer', custom_id: customId }, { type: 2, label: 'Compact pulse', custom_id: 'action_button:0123456789abcdef:1' }] }] })
const props = { threadId: message.channel_id, messages: [message], preview: () => {}, actionsEnabled: true, discordUrl: 'https://discord.com/channels/1/2' }
it('submits the original choice once and disables siblings while pending and after selection', async () => {
  let resolve!: (value: Response) => void
  const fetch = vi.fn(() => new Promise<Response>(done => { resolve = done })); vi.stubGlobal('fetch', fetch)
  render(<PublishedMessages {...props} />)
  const first = screen.getByRole('button', { name: 'Adaptive shimmer' }), second = screen.getByRole('button', { name: 'Compact pulse' })
  fireEvent.click(first); fireEvent.click(second)
  expect(fetch).toHaveBeenCalledTimes(1)
  expect(fetch).toHaveBeenCalledWith(`/api/chat/threads/${message.channel_id}/action`, expect.objectContaining({ method: 'POST', body: JSON.stringify({ messageId: message.id, customId }) }))
  expect(second.hasAttribute('disabled')).toBe(true)
  await act(async () => resolve(Response.json({ submitted: true })))
  expect(first.getAttribute('aria-pressed')).toBe('true')
  expect(screen.getByText('Selected')).toBeTruthy()
})
it('announces delivery errors and does not automatically resend an uncertain choice', async () => {
  const fetch = vi.fn(async () => { throw new Error('Connection lost; check the conversation') }); vi.stubGlobal('fetch', fetch)
  render(<PublishedMessages {...props} />)
  await act(async () => fireEvent.click(screen.getByRole('button', { name: 'Adaptive shimmer' })))
  expect(screen.getByRole('alert').textContent).toContain('Connection lost')
  fireEvent.click(screen.getByRole('button', { name: 'Compact pulse' }))
  expect(fetch).toHaveBeenCalledTimes(1)
})
it('disables stale choices and retains Discord fallback for older bridges and unrelated interactions', () => {
  const { rerender } = render(<PublishedMessages {...props} stale />)
  expect(screen.getByRole('button', { name: 'Adaptive shimmer' }).hasAttribute('disabled')).toBe(true)
  rerender(<PublishedMessages {...props} actionsEnabled={false} />)
  expect(screen.queryByRole('button', { name: 'Adaptive shimmer' })).toBeNull()
  expect(screen.getAllByRole('link', { name: 'Respond in Discord' })).toHaveLength(2)
  rerender(<PublishedMessages {...props} messages={[{ ...message, components: [{ type: 2, label: 'Accept Always', custom_id: 'perm:request:always' }] }]} />)
  expect(screen.getByRole('link', { name: 'Respond in Discord' })).toBeTruthy()
})
