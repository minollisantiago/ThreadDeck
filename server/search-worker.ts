import { Worker } from 'node:worker_threads'
import { homedir } from 'node:os'
import path from 'node:path'
import type { SearchResponse } from '../shared/search.ts'
import { createConversationSearch } from './search.ts'
import type { SearchWorkerReply, SearchWorkerRequest } from './search-worker-protocol.ts'

type Job = {
  id: number; query: string; settled: boolean
  finish: (error?: Error, value?: SearchResponse) => void
  timer: ReturnType<typeof setTimeout>
}

// Only one search is posted at a time. Cancelled active work still occupies that
// slot until its reply arrives: cancellation must not create an unbounded queue
// inside the worker. The worker also owns history refresh and every SQL query.
export class ConversationSearchWorker {
  private worker?: Worker
  private state: 'starting' | 'ready' | 'failed' | 'stopping' | 'stopped' = 'starting'
  private queue: Job[] = []
  private active?: Job
  private sequence = 0
  private syncing = false
  private startup?: ReturnType<typeof setTimeout>
  private exited: Promise<void> = Promise.resolve()
  private closing?: Promise<void>

  constructor(filename: string) {
    try {
      const worker = this.worker = new Worker(new URL('./search-worker-entry.mjs', import.meta.url), {
        workerData: { filename }, execArgv: [],
      })
      this.exited = new Promise(resolve => worker.once('exit', () => {
        if (this.state !== 'stopping' && this.state !== 'failed') this.fail(new Error('Search worker exited unexpectedly'))
        resolve()
      }))
      worker.on('error', error => this.fail(error))
      worker.on('message', (message: SearchWorkerReply) => {
        if (message.type === 'ready') {
          if (this.state !== 'starting') return
          clearTimeout(this.startup); this.state = 'ready'
          if (this.syncing) this.send({ type: 'start' })
          this.pump()
        } else if (this.state === 'ready' && this.active?.id === message.id) {
          clearTimeout(this.active.timer)
          this.active.finish(message.type === 'error' ? new Error('Search unavailable') : undefined,
            message.type === 'result' ? message.value : undefined)
          this.active = undefined; this.pump()
        }
      })
      this.startup = setTimeout(() => this.fail(new Error('Search worker startup timed out')), 10_000)
      this.startup.unref()
    } catch (error) { this.fail(error) }
  }

  private send(message: SearchWorkerRequest) {
    try { this.worker!.postMessage(message) }
    catch (error) { this.fail(error) }
  }

  private fail(error: unknown) {
    if (this.state === 'failed' || this.state === 'stopped') return
    const stopping = this.state === 'stopping'
    this.state = stopping ? 'stopping' : 'failed'
    clearTimeout(this.startup)
    if (!stopping) console.error('Conversation search worker unavailable:', error)
    this.rejectJobs(new Error('Search unavailable'))
    void this.worker?.terminate().catch(() => {})
  }

  private rejectJobs(error: Error) {
    clearTimeout(this.active?.timer)
    this.active?.finish(error); this.active = undefined
    for (const job of this.queue.splice(0)) job.finish(error)
  }

  private pump() {
    if (this.state !== 'ready' || this.active) return
    this.active = this.queue.shift()
    if (this.active) this.send({ type: 'search', id: this.active.id, query: this.active.query })
  }

  start() {
    if (this.syncing || this.state === 'stopping' || this.state === 'stopped' || this.state === 'failed') return
    this.syncing = true
    if (this.state === 'ready') this.send({ type: 'start' })
  }

  search(input: string, signal?: AbortSignal): Promise<SearchResponse> {
    if (signal?.aborted) return Promise.reject(new Error('Search cancelled'))
    if (this.state === 'failed' || this.state === 'stopping' || this.state === 'stopped') return Promise.reject(new Error('Search unavailable'))
    if (this.queue.length + Number(Boolean(this.active)) >= 32) return Promise.reject(new Error('Search busy'))
    return new Promise((resolve, reject) => {
      const job: Job = {
        id: ++this.sequence, query: input.trim().slice(0, 200), settled: false,
        finish: (error, value) => {
          if (job.settled) return
          job.settled = true
          if (this.active !== job) clearTimeout(job.timer)
          signal?.removeEventListener('abort', cancel)
          if (error) reject(error); else resolve(value!)
        },
        timer: setTimeout(() => {
          // A wedged active query must not occupy the single worker forever.
          if (this.active === job) this.fail(new Error('Search worker request timed out'))
          else { this.queue = this.queue.filter(item => item !== job); job.finish(new Error('Search timed out')) }
        }, 15_000),
      }
      const cancel = () => {
        this.queue = this.queue.filter(item => item !== job)
        job.finish(new Error('Search cancelled'))
      }
      job.timer.unref()
      signal?.addEventListener('abort', cancel, { once: true })
      this.queue.push(job); this.pump()
    })
  }

  stop(): Promise<void> {
    if (this.closing) return this.closing
    const failed = this.state === 'failed'
    this.state = 'stopping'; clearTimeout(this.startup)
    this.rejectJobs(new Error('Search stopped'))
    this.closing = (async () => {
      const deadline = setTimeout(() => { void this.worker?.terminate().catch(() => {}) }, 5_000)
      deadline.unref()
      try {
        if (!failed && this.worker) this.send({ type: 'close' })
        await this.exited
      } finally { clearTimeout(deadline); this.state = 'stopped' }
    })()
    return this.closing
  }
}

// Emergency rollback switch. Never silently fall back to blocking SQL after
// a worker failure. Both modes use the same existing database and search rules.
export function createSearch() {
  const mode = process.env.THREADDECK_SEARCH_MODE ?? 'worker'
  if (mode === 'inline') return createConversationSearch()
  if (mode !== 'worker') throw new Error('THREADDECK_SEARCH_MODE must be worker or inline')
  const directory = process.env.THREADDECK_DATA_DIR ?? path.join(homedir(), '.local', 'share', 'threaddeck')
  return new ConversationSearchWorker(path.join(directory, 'search.sqlite'))
}
