import { afterEach, expect, it, vi } from 'vitest'
import { source } from './source'

const { list } = vi.hoisted(() => ({ list: vi.fn() }))
vi.mock('@opencode/client', () => ({ OpenCode: { make: () => ({ session: { list } }) } }))
vi.mock('@opencode/client/service', () => ({ Service: {
  discover: async () => ({ url: 'http://fixture' }), headers: () => ({}),
} }))
afterEach(() => list.mockReset())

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
