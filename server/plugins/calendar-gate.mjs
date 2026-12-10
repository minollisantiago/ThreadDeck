// Collector-only admission gate. It sends permission, never history payloads.
// An OS-closed connection releases a crashed caller; FIFO order prevents page starvation.
import { createServer } from 'node:net'
import { randomBytes } from 'node:crypto'

export async function createCalendarGate({ gapMs = 200 } = {}) {
  const token = randomBytes(32).toString('hex')
  const sockets = new Set(), queue = []
  let active = null, timer, nextAt = 0, stopped = false, closing
  const stats = { requests: 0, maxConcurrent: 0, gapMs }
  function pump() {
    clearTimeout(timer)
    if (stopped || active || !queue.length) return
    const delay = nextAt - Date.now()
    if (delay > 0) { timer = setTimeout(pump, delay); return }
    const socket = queue.shift()
    if (socket.destroyed) { pump(); return }
    active = socket; stats.requests++; stats.maxConcurrent = 1
    socket.write('go\n')
  }
  const server = createServer(socket => {
    if (stopped || sockets.size >= 16) { socket.destroy(); return }
    sockets.add(socket)
    let input = '', admitted = false
    const authentication = setTimeout(() => socket.destroy(), 10_000)
    socket.on('error', () => {})
    socket.on('data', chunk => {
      if (admitted) { socket.destroy(); return }
      input += chunk.toString('utf8')
      if (input.length > 128) { socket.destroy(); return }
      if (!input.includes('\n')) return
      if (input !== `${token}\n`) { socket.destroy(); return }
      admitted = true; clearTimeout(authentication); queue.push(socket); pump()
    })
    socket.once('close', () => {
      clearTimeout(authentication); sockets.delete(socket)
      const index = queue.indexOf(socket)
      if (index >= 0) queue.splice(index, 1)
      if (active === socket) { active = null; nextAt = Date.now() + gapMs }
      if (!stopped) pump()
    })
  })
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve) })
  const port = server.address().port
  return {
    port, token, stats,
    close() {
      if (closing) return closing
      stopped = true; clearTimeout(timer)
      for (const socket of sockets) socket.destroy()
      return closing = new Promise(resolve => server.close(resolve))
    },
  }
}
