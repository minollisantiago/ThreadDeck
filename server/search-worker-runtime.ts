import { parentPort, workerData } from 'node:worker_threads'
import { mkdirSync } from 'node:fs'
import path from 'node:path'
import { ConversationSearch } from './search.ts'
import type { SearchWorkerReply, SearchWorkerRequest } from './search-worker-protocol.ts'

if (!parentPort) throw new Error('Search requires a worker thread')
const port = parentPort
const { filename } = workerData as { filename: string }
if (filename !== ':memory:') mkdirSync(path.dirname(filename), { recursive: true, mode: 0o700 })
const store = new ConversationSearch(filename)
let closing = false
const reply = (message: SearchWorkerReply) => port.postMessage(message)
port.on('message', (message: SearchWorkerRequest) => {
  if (closing) return
  if (message.type === 'start') store.start()
  else if (message.type === 'search') {
    try { reply({ type: 'result', id: message.id, value: store.search(message.query) }) }
    catch { reply({ type: 'error', id: message.id }) }
  } else if (message.type === 'close') {
    closing = true
    void store.stop().then(() => port.close(), error => { throw error })
  }
})
reply({ type: 'ready' })
