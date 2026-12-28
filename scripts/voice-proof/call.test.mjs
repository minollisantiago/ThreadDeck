import { test } from 'node:test'
import assert from 'node:assert/strict'
import { runCall, samples } from './call.mjs'

function fixture(overrides = {}) {
  const events = [], cleanup = [], controller = new AbortController()
  const session = { append: value => events.push(value), close: () => cleanup.push('connection') }
  const callbacks = {}
  const provider = {
    login: async () => ({ accessToken: 'fixture' }),
    decoder: () => ({ delete: () => cleanup.push('decoder'), decode: packet => packet }),
    createVoiceAgent({ tools }) {
      assert.deepEqual(Object.keys(tools), ['active_sessions'])
      return { stop: () => cleanup.push('agent'), run: async () => JSON.stringify(await tools.active_sessions.execute()) }
    },
    startLiveCall: async options => { Object.assign(callbacks, options); return session },
    ...overrides,
  }
  const start = () => runCall({ provider, signal: controller.signal, send: data => events.push(data),
    receive: fn => { callbacks.input = fn }, lookup: async () => ({ working: 2, waiting: 1 }) })
  return { start, callbacks, events, cleanup, session, controller }
}

test('missing or expired subscription cannot fall back to an API key', async t => {
  t.mock.property(process, 'env', { ...process.env, OPENAI_API_KEY: 'dummy' })
  for (const login of [null, new Error('private details')]) {
    const f = fixture({ login: async () => login, startLiveCall: () => assert.fail('unexpected call') })
    await f.start()
    assert.deepEqual(f.events, [{ error: 'Kimaki needs a current ChatGPT sign-in in OpenCode.' }])
  }
})

test('rejected setup closes resources once and strips provider details', async () => {
  const f = fixture({ startLiveCall: async () => new Error('HTTP 403: private provider message') })
  await f.start()
  f.controller.abort()
  assert.deepEqual(f.events, [{ error: 'Kimaki could not connect to voice (HTTP 403).' }])
  assert.deepEqual(f.cleanup, ['agent', 'decoder'])
})

test('cancel during setup closes a late connection without a greeting', async () => {
  const f = fixture({ startLiveCall: () => { f.controller.abort(); return f.session } })
  await f.start()
  assert.deepEqual(f.cleanup, ['agent', 'decoder', 'connection'])
  assert.deepEqual(f.events, [])
})

test('bounded mono/stereo conversion, mute flush and no post-hangup audio', async () => {
  const f = fixture()
  await f.start()
  const { input, readFrame, onOpus } = f.callbacks
  for (let i = 1; i <= 8; i++) input(Buffer.alloc(samples * 2, i))
  assert.deepEqual(readFrame(), Buffer.alloc(samples * 4, 3))
  input('mute'); input(Buffer.alloc(samples * 2, 42)); input('resume')
  assert.equal(readFrame(), null)
  const mono = Buffer.alloc(samples * 2)
  mono.writeInt16LE(-4000, 20)
  input(mono); onOpus(readFrame())
  assert.deepEqual(f.events.at(-1), mono)
  f.controller.abort()
  onOpus(Buffer.alloc(8))
  assert.deepEqual(f.events.at(-1), mono)
  assert.deepEqual(f.cleanup, ['agent', 'decoder', 'connection'])
})

test('a status result returns to the right delegation and no late result is spoken', async () => {
  const f = fixture()
  await f.start()
  const ask = id => f.callbacks.onEvent({ type: 'delegation', id, text: 'Check status' })
  ask('one')
  await new Promise(resolve => setImmediate(resolve))
  assert.ok(f.events.some(event => event.delegationId === 'one' && JSON.parse(event.text).working === 2))
  ask('two')
  f.controller.abort()
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(f.events.some(event => event.delegationId === 'two'), false)
})
