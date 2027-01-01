// One disposable process per conversation. Parent kills stalled setup too:
// Kimaki 1.4.0 does not expose an AbortSignal until the call has started.
import { createRequire } from 'node:module'
import { pathToFileURL } from 'node:url'
import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { runCall } from './call.mjs'

const cli = process.argv[2]
const local = createRequire(cli)
const load = name => import(new URL(name, pathToFileURL(cli)))
const abort = new AbortController()
let input = () => {}
const pending = new Map()
let sequence = 0
function workspace(input, turnId) {
  return new Promise(resolve => {
    const rpc = ++sequence
    // Registration can include a 60s Kimaki add, inventory refresh and first prompt.
    const registration = ['create_project', 'link_project'].includes(input?.operation)
    const write = registration || ['create_thread', 'create', 'send', 'queue'].includes(input?.operation)
    const timer = setTimeout(() => {
      pending.delete(rpc)
      resolve(write ? { unknown: true, instruction: 'Check this destination manually. Never retry automatically. Other threads are available.' } : { unavailable: true })
    }, registration ? 150000 : 35000) // The local bridge itself has a 30s timeout.
    pending.set(rpc, value => { clearTimeout(timer); resolve(value) })
    process.send({ rpc, input, turnId })
  })
}
process.on('message', message => {
  if (message === 'stop') abort.abort()
  else if (message.rpc) { pending.get(message.rpc)?.(message.result); pending.delete(message.rpc) }
  else input(message)
})
process.on('disconnect', () => process.exit())

async function lookup(signal) {
  const { stdout } = await promisify(execFile)(process.execPath, [cli, 'session', 'list', '--all', '--active', '--json'], {
    signal, timeout: 8000, maxBuffer: 4 * 1024 * 1024,
  }).catch(error => {
    if (error.code === 1 && error.stdout?.trim() === '[]') return { stdout: '[]' }
    throw error
  })
  const rows = JSON.parse(stdout)
  return { working: rows.filter(row => row.status === 'busy').length, waiting: rows.filter(row => row.status === 'waiting').length }
}

async function main() {
  const [voice, server, live, agent] = await Promise.all(['voice.js', 'opencode-server.js', 'live-call.js', 'voice-agent.js'].map(load))
  const Opus = local('opusscript')
  // Only the two pinned Kimaki provider POSTs. Its agent adds web search
  // unconditionally, so remove that hosted tool at the worker boundary.
  const request = globalThis.fetch
  globalThis.fetch = (url, init) => {
    if (init?.method !== 'POST' || ![live.DEFAULT_LIVE_URLS.calls, agent.DEFAULT_RESPONSES_URL].includes(url)) {
      return Promise.reject(new Error('Unexpected provider request'))
    }
    if (url === agent.DEFAULT_RESPONSES_URL) {
      const body = JSON.parse(init.body)
      body.tools = body.tools.filter(t => t.type === 'function' && ['active_sessions', 'workspace'].includes(t.name))
      init = { ...init, body: JSON.stringify(body) }
    }
    return request(url, { ...init, redirect: 'error' })
  }
  await runCall({
    provider: {
      ...live, createVoiceAgent: agent.createVoiceAgent,
      login: () => voice.chatGPTCredential({ dbFile: server.opencodeDbFile() }),
      decoder: () => new Opus(48000, 2, Opus.Application.VOIP),
    },
    signal: abort.signal, lookup, workspace: process.argv[3] === 'desktop' ? workspace : undefined, receive: handler => { input = handler },
    send: data => { if (!abort.signal.aborted && process.connected) process.send(data) },
  })
}
main().catch(() => process.send?.({ error: 'The isolated Kimaki voice worker failed.' }))
