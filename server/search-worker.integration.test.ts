import { mkdtemp, rm } from 'node:fs/promises'
import path from 'node:path'
import { afterEach, expect, it, vi } from 'vitest'
import { ConversationSearch } from './search.ts'
import { ConversationSearchWorker, createSearch } from './search-worker.ts'

const directories: string[] = [], clients: ConversationSearchWorker[] = []
afterEach(async () => {
  await Promise.all(clients.splice(0).map(client => client.stop()))
  await Promise.all(directories.splice(0).map(directory => rm(directory, { recursive: true, force: true })))
  vi.unstubAllEnvs(); vi.restoreAllMocks()
})
function worker(filename: string) { const client = new ConversationSearchWorker(filename); clients.push(client); return client }

it('loads real TypeScript in a persistent worker and preserves cached ranking, excerpts and reopen', async () => {
  const directory = await mkdtemp('/tmp/opencode/threaddeck-search-worker-'); directories.push(directory)
  const filename = path.join(directory, 'search.sqlite'), seed = new ConversationSearch(filename)
  const hit = { id: 'old', title: 'Windows startup', project: 'ThreadDeck', threadId: '1561737719133114458', guildId: null, updatedAt: 1 }
  seed.replace(hit, ['An electron loading problem', 'A café discussion'])
  const expected = ['electron load', 'wndstrt', 'thrdck', 'café', '', '" OR * (()'].map(query => seed.search(query))
  await seed.stop()
  const client = worker(filename)
  for (const [i, query] of ['electron load', 'wndstrt', 'thrdck', 'café', '', '" OR * (()'].entries()) {
    expect(await client.search(query)).toEqual(expected[i])
  }
  await client.stop()
  expect((await worker(filename).search('electron')).hits[0]?.id).toBe('old')
}, 15_000)

it('keeps cached results available and reports sync health when upstream discovery is unavailable', async () => {
  const directory = await mkdtemp('/tmp/opencode/threaddeck-search-worker-'); directories.push(directory)
  const filename = path.join(directory, 'search.sqlite'), seed = new ConversationSearch(filename)
  seed.replace({ id: 'cached', title: 'Offline cache', project: 'Fixture', threadId: '100000000000000001', guildId: null, updatedAt: 1 }, ['offlinekeyword'])
  await seed.stop()
  // The worker inherits an empty executable directory: it cannot invoke the
  // installed Kimaki CLI or reach the real bot/OpenCode service in this test.
  vi.stubEnv('PATH', directory)
  const client = worker(filename); client.start(); client.start()
  await vi.waitFor(async () => {
    const result = await client.search('offlinekeyword')
    expect(result.hits[0]?.id).toBe('cached')
    expect(result.error).toContain('History sync unavailable')
    expect(result.indexing).toBe(false)
  }, { timeout: 10_000 })
}, 15_000)

it('contains real database initialization failures without bringing down the backend', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {})
  const directory = await mkdtemp('/tmp/opencode/threaddeck-search-worker-'); directories.push(directory)
  const client = worker(directory) // A directory cannot be opened as a SQLite file.
  await expect(client.search('anything')).rejects.toThrow('Search unavailable')
  await client.stop()
}, 15_000)

it('closes a real worker requested before readiness and creates new database directories off-thread', async () => {
  const directory = await mkdtemp('/tmp/opencode/threaddeck-search-worker-'); directories.push(directory)
  const early = worker(path.join(directory, 'early.sqlite'))
  await early.stop()
  const fresh = worker(path.join(directory, 'nested', 'fresh.sqlite'))
  expect((await fresh.search('anything')).indexed).toBe(0)
}, 15_000)

it('offers an explicit inline rollback mode using the same persistent database', async () => {
  const directory = await mkdtemp('/tmp/opencode/threaddeck-search-worker-'); directories.push(directory)
  vi.stubEnv('THREADDECK_DATA_DIR', directory); vi.stubEnv('THREADDECK_SEARCH_MODE', 'inline')
  const inline = createSearch()
  expect(inline).toBeInstanceOf(ConversationSearch)
  expect((await inline.search('anything')).indexed).toBe(0)
  await inline.stop()
  expect((await worker(path.join(directory, 'search.sqlite')).search('anything')).indexed).toBe(0)
}, 15_000)
