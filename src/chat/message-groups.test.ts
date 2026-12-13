import { expect, it } from 'vitest'
import { publishedMessageSchema, type PublishedMessage } from '../../shared/chat'
import { groupPublishedMessages } from './message-groups'

function message(id: string, changes: Partial<PublishedMessage> = {}) {
  return publishedMessageSchema.parse({ id, channel_id: '100000000000000001', timestamp: '2026-10-25T00:00:00Z', author: { id: 'bot', username: 'Kimaki', bot: true }, content: `Message ${id}`, ...changes })
}
it('groups a whole model interaction including lengthy tool runs, callouts, and footers', () => {
  const messages = [message('1'), message('2', { timestamp: '2026-10-25T01:00:00Z' }), message('3', { content: '', components: [{ type: 17, components: [{ type: 10, content: 'A callout' }] }] }), message('4', { content: '-# Session footer' })]
  const groups = groupPublishedMessages(messages)
  expect(groups).toHaveLength(1)
  expect(groups[0]).toEqual({ id: '1', role: 'assistant', messages })
  expect(groups[0].messages[0]).toBe(messages[0])
})
it('starts a new header when authors change and never merges distinct bots', () => {
  const messages = [message('1'), message('2'), message('3', { author: { id: 'human', username: 'Operator' } }), message('4'), message('5', { author: { id: 'another-bot', username: 'Other agent', bot: true } })]
  expect(groupPublishedMessages(messages).map(group => group.messages.map(message => message.id))).toEqual([['1', '2'], ['3'], ['4'], ['5']])
})
it('starts a new interaction at local-operator prompts published through the same bot', () => {
  const messages = [message('1'), message('2', { content: '**ThreadDeck · local operator**\n\nNext prompt' }), message('3'), message('4', { content: '', components: [{ type: 17, components: [{ type: 10, content: '**ThreadDeck · local operator · queued**\n\nQueued prompt' }] }] }), message('5')]
  const groups = groupPublishedMessages(messages)
  expect(groups.map(group => group.messages.map(message => message.id))).toEqual([['1'], ['2'], ['3'], ['4'], ['5']])
  expect(groups.map(group => group.role)).toEqual(['assistant', 'operator', 'assistant', 'operator', 'assistant'])
})
it('merges newly loaded history and live continuation messages without extra group boundaries', () => {
  const earlier = message('1'), existing = message('2'), continuation = message('3')
  expect(groupPublishedMessages([existing])).toHaveLength(1)
  expect(groupPublishedMessages([earlier, existing, continuation])).toEqual([{ id: '1', role: 'assistant', messages: [earlier, existing, continuation] }])
  expect(groupPublishedMessages([])).toEqual([])
})

it('retains unchanged groups and arrays without mutating the previous grouping', () => {
  const messages = [message('1'), message('2'), message('3', { author: { id: 'human', username: 'Operator' } }), message('4')]
  const previous = groupPublishedMessages(messages)
  for (const group of previous) { Object.freeze(group.messages); Object.freeze(group) }
  Object.freeze(previous)
  expect(groupPublishedMessages([...messages], previous)).toBe(previous)
  const edited = messages.map(item => item.id === '4' ? { ...item, content: 'Edited' } : item)
  const next = groupPublishedMessages(edited, previous)
  expect(next[0]).toBe(previous[0])
  expect(next[1]).toBe(previous[1])
  expect(next[2]).not.toBe(previous[2])
  expect(next[2].messages[0].content).toBe('Edited')
  expect(previous[2].messages[0].content).toBe('Message 4')
})

it('reconciles prepended history and deleted boundaries without retaining stale membership', () => {
  const first = message('2'), prompt = message('3', { content: '**ThreadDeck · local operator**\n\nPrompt' }), reply = message('4')
  const original = groupPublishedMessages([first, prompt, reply])
  const prepended = groupPublishedMessages([message('1'), first, prompt, reply], original)
  expect(prepended[0].id).toBe('1')
  expect(prepended[1]).toBe(original[1])
  expect(prepended[2]).toBe(original[2])
  const deleted = groupPublishedMessages([first, reply], original)
  expect(deleted).toEqual([{ id: '2', role: 'assistant', messages: [first, reply] }])
  expect(deleted[0]).not.toBe(original[0])
})

it('recomputes roles and boundaries when an edit changes operator attribution or author', () => {
  const first = message('1'), prompt = message('2', { content: '**ThreadDeck · local operator**\n\nPrompt' }), reply = message('3')
  const original = groupPublishedMessages([first, prompt, reply])
  const edited = { ...prompt, content: 'Now a bot response' }
  expect(groupPublishedMessages([first, edited, reply], original)).toEqual([{ id: '1', role: 'assistant', messages: [first, edited, reply] }])
  const human = { ...first, author: { id: 'human', username: 'Operator' } }
  const next = groupPublishedMessages([human, prompt, reply], original)
  expect(next[0].role).toBe('user')
  expect(next[0]).not.toBe(original[0])
  expect(next[1]).toBe(original[1])
  expect(next[2]).toBe(original[2])
})
