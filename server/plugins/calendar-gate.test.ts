import { connect, type Socket } from 'node:net'
import { afterEach, expect, it } from 'vitest'
import { createCalendarGate } from './calendar-gate.mjs'

const gates: Awaited<ReturnType<typeof createCalendarGate>>[] = [], sockets: Socket[] = []
afterEach(async () => { sockets.splice(0).forEach(socket => socket.destroy()); await Promise.all(gates.splice(0).map(gate => gate.close())) })
async function setup() { const gate = await createCalendarGate({ gapMs: 35 }); gates.push(gate); return gate }
function client(gate: Awaited<ReturnType<typeof createCalendarGate>>, token = gate.token) {
  const socket = connect({ host: '127.0.0.1', port: gate.port }); sockets.push(socket)
  socket.on('error', () => {})
  const ready = new Promise<void>(resolve => socket.once('connect', () => { socket.write(`${token}\n`); resolve() }))
  const granted = new Promise<number>(resolve => socket.once('data', () => resolve(Date.now())))
  return { socket, ready, granted }
}
it('admits one request at a time in FIFO order and adds a quiet gap after completion', async () => {
  const gate = await setup(), first = client(gate)
  await first.granted
  const second = client(gate); await second.ready
  const third = client(gate); await third.ready
  expect(gate.stats.requests).toBe(1)
  const finished = Date.now(); first.socket.end()
  expect(await second.granted - finished).toBeGreaterThanOrEqual(30)
  expect(gate.stats.requests).toBe(2)
  second.socket.end(); await third.granted
  expect(gate.stats).toEqual({ requests: 3, maxConcurrent: 1, gapMs: 35 })
})
it('rejects unauthenticated connections and skips abandoned queued requests', async () => {
  const gate = await setup(), bad = client(gate, 'wrong')
  await new Promise(resolve => bad.socket.once('close', resolve))
  expect(gate.stats.requests).toBe(0)
  const active = client(gate); await active.granted
  const cancelled = client(gate); await cancelled.ready; cancelled.socket.destroy()
  const next = client(gate); await next.ready
  active.socket.destroy(); await next.granted
  expect(gate.stats.requests).toBe(2)
})
