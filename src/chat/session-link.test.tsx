// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import type { Session } from '../../shared/model'
import { ChatMarkdown } from './markdown'
import { ReferencedSessions, SessionNavigation } from './navigation'
import { CopySessionLink, referencedSession } from './session-link'

const session: Session = { id: 'ses_reference', title: 'Investigate caching', projectId: 'project', guildId: '1526236793048141935', threadId: '1575615184180088936', status: 'idle', agentCount: 0, updatedAt: 1 }
const url = `https://discord.com/channels/${session.guildId}/${session.threadId}`
const clipboardDescriptor = Object.getOwnPropertyDescriptor(navigator, 'clipboard')
afterEach(() => {
  cleanup()
  if (clipboardDescriptor) Object.defineProperty(navigator, 'clipboard', clipboardDescriptor)
  else Reflect.deleteProperty(navigator, 'clipboard')
})

it('copies a portable Discord session URL with confirmed success', async () => {
  const writeText = vi.fn().mockResolvedValue(undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
  render(<CopySessionLink session={session} />)
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: 'Copy session link' })) })
  expect(writeText).toHaveBeenCalledWith(url)
  expect(screen.getByRole('button', { name: 'Session link copied' })).toBeTruthy()
})

it('reports clipboard failure and allows retry', async () => {
  const writeText = vi.fn().mockRejectedValueOnce(new Error('denied')).mockResolvedValue(undefined)
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
  render(<CopySessionLink session={session} />)
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: 'Copy session link' })) })
  expect(screen.getByRole('status').textContent).toContain('Couldn’t copy session link')
  await act(async () => { fireEvent.click(screen.getByRole('button', { name: 'Copy session link' })) })
  expect(screen.getByRole('button', { name: 'Session link copied' })).toBeTruthy()
})

it('renders pasted session URLs by title and opens them within ThreadDeck', () => {
  const open = vi.fn()
  render(<ReferencedSessions.Provider value={[session]}><SessionNavigation.Provider value={open}><ChatMarkdown text={`See ${url}`} /></SessionNavigation.Provider></ReferencedSessions.Provider>)
  const link = screen.getByRole('link', { name: '# Investigate caching' })
  expect(link.getAttribute('href')).toBe(url)
  expect(link.getAttribute('target')).toBeNull()
  fireEvent.click(link)
  expect(open).toHaveBeenCalledWith(session)
  open.mockClear()
  fireEvent.click(link, { ctrlKey: true })
  expect(open).not.toHaveBeenCalled()
})

it('keeps custom link labels and falls back to Discord for unknown sessions', () => {
  render(<ReferencedSessions.Provider value={[session]}><SessionNavigation.Provider value={vi.fn()}><ChatMarkdown text={`[Earlier discussion](${url}) and https://discord.com/channels/1526236793048141935/1575615184180088999`} /></SessionNavigation.Provider></ReferencedSessions.Provider>)
  expect(screen.getByRole('link', { name: 'Earlier discussion' }).className).toBe('chat-session-reference')
  expect(screen.getAllByRole('link')[1].getAttribute('target')).toBe('_blank')
})

it('does not intercept message permalinks, other guilds, or lookalike URLs', () => {
  for (const href of [url + '/123456789012345678', url.replace('discord.com', 'discord.com.evil.test'), url.replace('https:', 'http:'), url.replace('1526236793048141935', '1526236793048141999'), url + '?redirect=1', url.replace('discord.com', 'user@discord.com')]) {
    expect(referencedSession(href, [session])).toBeUndefined()
  }
})

it('does not offer invalid links or intercept links outside the workspace', () => {
  render(<><CopySessionLink session={{ ...session, guildId: null }} /><ChatMarkdown text={url} /></>)
  expect(screen.queryByRole('button')).toBeNull()
  expect(screen.getByRole('link').getAttribute('target')).toBe('_blank')
})
