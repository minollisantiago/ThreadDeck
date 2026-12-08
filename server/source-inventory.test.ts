import { afterEach, expect, it, vi } from 'vitest'
import { source } from './source'

const { list, get } = vi.hoisted(() => ({ list: vi.fn(), get: vi.fn() }))
vi.mock('@opencode/client', () => ({ OpenCode: { make: () => ({ session: { list, get } }) }, isSessionNotFoundError: (error: { _tag?: string }) => error?._tag === 'SessionNotFoundError' }))
vi.mock('@opencode/client/service', () => ({ Service: {
  discover: async () => ({ url: 'http://fixture' }), headers: () => ({}),
} }))
afterEach(() => { list.mockReset(); get.mockReset() })

const session = (id: string) => ({ id, location: { directory: '/project' }, time: { updated: 1 } })

it('discovers linked conversations beyond the first 300 sessions', async () => {
  const first = Array.from({ length: 300 }, (_, i) => session(`ses_${i}`))
  const older = { ...session('ses_older'), metadata: { kimaki: { threadId: '100000000000000001' } } }
  list.mockResolvedValueOnce({ data: first, cursor: { next: 'next-page' } })
    .mockResolvedValueOnce({ data: [older], cursor: {} })
  const connection = await source.connect()
  const inventory = await connection.recent()
  expect(inventory.sessions).toContainEqual(older)
  expect(inventory.sessions).toHaveLength(301)
  expect(inventory.limited).toBe(false)
  expect(list.mock.calls[1][0]).toMatchObject({ cursor: 'next-page' })
  expect(list.mock.calls[1][0]).not.toHaveProperty('order')
})

it('rejects an incomplete inventory if a later page fails', async () => {
  list.mockResolvedValueOnce({ data: [session('ses_new')], cursor: { next: 'next-page' } })
    .mockRejectedValueOnce(new Error('offline'))
  const connection = await source.connect()
  await expect(connection.recent()).rejects.toThrow('offline')
})

it('rejects repeated cursors instead of looping forever or claiming completeness', async () => {
  list.mockResolvedValue({ data: [session('ses_new')], cursor: { next: 'same-page' } })
  const connection = await source.connect()
  await expect(connection.recent()).rejects.toThrow('cursor')
  expect(list).toHaveBeenCalledTimes(2)
})

it('distinguishes a confirmed deletion from transient upstream errors', async () => {
  const connection = await source.connect()
  get.mockRejectedValueOnce({ _tag: 'SessionNotFoundError', sessionID: 'deleted' })
  expect(await connection.get('deleted')).toBeNull()
  get.mockRejectedValueOnce(new Error('offline'))
  await expect(connection.get('existing')).rejects.toThrow('offline')
})
