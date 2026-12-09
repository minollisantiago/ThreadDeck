import { afterEach, expect, it, vi } from 'vitest'
import { ConversationSearchWorker, createSearch } from './search-worker.ts'

const workers = vi.hoisted(() => [] as { emit: (type: string, ...args: unknown[]) => boolean; postMessage: ReturnType<typeof vi.fn>; terminate: ReturnType<typeof vi.fn> }[])
vi.mock('node:worker_threads', async () => {
  const { EventEmitter } = await import('node:events')
  return { Worker: class extends EventEmitter {
    postMessage = vi.fn()
    terminate = vi.fn(async () => { this.emit('exit', 1); return 1 })
    constructor() { super(); workers.push(this) }
  } }
})

const clients: ConversationSearchWorker[] = []
const result = { hits: [], indexed: 4, indexing: false, error: null }
function setup() {
  const client = new ConversationSearchWorker(':memory:'); clients.push(client)
  return { client, worker: workers.at(-1)! }
}
afterEach(async () => {
  const closing = clients.splice(0).map(client => client.stop())
  for (const worker of workers) worker.emit('exit', 0)
  await Promise.all(closing)
  workers.splice(0); vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllEnvs()
})

it('waits for readiness, starts sync once and sends only one bounded query at a time', async () => {
  const { client, worker } = setup()
  client.start(); client.start()
  const first = client.search(' routing '), second = client.search('x'.repeat(500))
  expect(worker.postMessage).not.toHaveBeenCalled()
  worker.emit('message', { type: 'ready' })
  expect(worker.postMessage.mock.calls.map(([message]) => message)).toEqual([{ type: 'start' }, { type: 'search', id: 1, query: 'routing' }])
  worker.emit('message', { type: 'result', id: 1, value: result })
  expect(await first).toEqual(result)
  expect(worker.postMessage).toHaveBeenLastCalledWith({ type: 'search', id: 2, query: 'x'.repeat(200) })
  worker.emit('message', { type: 'result', id: 2, value: result }); await second
})

it('bounds queued work, including cancelled active queries until their reply', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {})
  const { client, worker } = setup(); worker.emit('message', { type: 'ready' })
  const controller = new AbortController(), active = client.search('old', controller.signal).catch(error => error.message)
  controller.abort(); expect(await active).toBe('Search cancelled')
  const queued = Array.from({ length: 31 }, () => client.search('next').catch(error => error.message))
  await expect(client.search('overflow')).rejects.toThrow('Search busy')
  expect(worker.postMessage).toHaveBeenCalledTimes(1)
  worker.emit('message', { type: 'result', id: 1, value: result })
  expect(worker.postMessage).toHaveBeenCalledTimes(2)
  worker.emit('exit', 1); await Promise.all(queued)
})

it('removes cancelled queued work and keeps active cancellation subject to its deadline', async () => {
  vi.useFakeTimers(); vi.spyOn(console, 'error').mockImplementation(() => {})
  const { client, worker } = setup(); worker.emit('message', { type: 'ready' })
  const activeController = new AbortController(), queuedController = new AbortController()
  const first = client.search('active', activeController.signal).catch(error => error.message)
  const second = client.search('queued', queuedController.signal).catch(error => error.message)
  queuedController.abort(); activeController.abort()
  expect(await first).toBe('Search cancelled'); expect(await second).toBe('Search cancelled')
  await vi.advanceTimersByTimeAsync(15_000)
  expect(worker.terminate).toHaveBeenCalledOnce()
  await expect(client.search('later')).rejects.toThrow('Search unavailable')
})

it('rejects pending and future searches on worker error or unexpected clean exit', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {})
  for (const event of ['error', 'exit']) {
    const { client, worker } = setup()
    const pending = client.search('query').catch(error => error.message)
    worker.emit(event, event === 'error' ? new Error('broken') : 0)
    expect(await pending).toBe('Search unavailable')
    await expect(client.search('later')).rejects.toThrow('Search unavailable')
  }
})

it('skips cancelled queued queries and rejects already-aborted requests without posting them', async () => {
  const { client, worker } = setup(); worker.emit('message', { type: 'ready' })
  const first = client.search('first'), controller = new AbortController()
  const cancelled = client.search('obsolete', controller.signal).catch(error => error.message)
  const third = client.search('latest')
  controller.abort(); expect(await cancelled).toBe('Search cancelled')
  worker.emit('message', { type: 'result', id: 1, value: result }); await first
  expect(worker.postMessage).toHaveBeenLastCalledWith({ type: 'search', id: 3, query: 'latest' })
  worker.emit('message', { type: 'result', id: 3, value: result }); await third
  const posted = worker.postMessage.mock.calls.length
  await expect(client.search('aborted', AbortSignal.abort())).rejects.toThrow('Search cancelled')
  expect(worker.postMessage).toHaveBeenCalledTimes(posted)
})

it('contains query errors without killing the worker', async () => {
  const { client, worker } = setup(); worker.emit('message', { type: 'ready' })
  const pending = client.search('bad').catch(error => error.message)
  worker.emit('message', { type: 'error', id: 1 })
  expect(await pending).toBe('Search unavailable')
  const next = client.search('good'); worker.emit('message', { type: 'result', id: 2, value: result })
  expect(await next).toEqual(result)
})

it('times out startup and requests without silently switching to inline SQL', async () => {
  vi.useFakeTimers(); vi.spyOn(console, 'error').mockImplementation(() => {})
  const { client, worker } = setup()
  const pending = client.search('waiting').catch(error => error.message)
  await vi.advanceTimersByTimeAsync(10_000)
  expect(await pending).toBe('Search unavailable'); expect(worker.terminate).toHaveBeenCalledOnce()
})

it('waits for actual worker exit on stop, then force-terminates after the shutdown deadline', async () => {
  vi.useFakeTimers()
  const { client, worker } = setup(); worker.emit('message', { type: 'ready' })
  const pending = client.search('pending').catch(error => error.message)
  const closing = client.stop(); expect(client.stop()).toBe(closing)
  expect(await pending).toBe('Search stopped')
  expect(worker.postMessage).toHaveBeenLastCalledWith({ type: 'close' })
  let done = false; void closing.then(() => { done = true })
  await Promise.resolve(); expect(done).toBe(false)
  await vi.advanceTimersByTimeAsync(5_000); await closing
  expect(worker.terminate).toHaveBeenCalledOnce()
  await expect(client.search('after stop')).rejects.toThrow('Search unavailable')
})

it('defaults to worker mode and rejects invalid rollback settings', async () => {
  vi.stubEnv('THREADDECK_SEARCH_MODE', undefined); vi.stubEnv('THREADDECK_DATA_DIR', '/unused')
  const client = createSearch(); expect(client).toBeInstanceOf(ConversationSearchWorker)
  const closing = client.stop(); workers.at(-1)!.emit('exit', 0); await closing
  vi.stubEnv('THREADDECK_SEARCH_MODE', 'unknown')
  expect(() => createSearch()).toThrow('THREADDECK_SEARCH_MODE')
})
