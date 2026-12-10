// Private PATH shim for WeekTrace's opencode CLI reads. Never installed globally.
// stdout is inherited unchanged, including WeekTrace's regular-file output workaround.
import { connect } from 'node:net'
import { pathToFileURL } from 'node:url'

async function permit() {
  const port = Number(process.env.THREADDECK_CALENDAR_GATE_PORT)
  const token = process.env.THREADDECK_CALENDAR_GATE_TOKEN || ''
  if (!Number.isInteger(port) || port < 1 || port > 65535 || !/^[a-f0-9]{64}$/.test(token)) throw new Error('Calendar request gate is unavailable')
  const socket = connect({ host: '127.0.0.1', port })
  return new Promise((resolve, reject) => {
    let granted = false, input = ''
    const timer = setTimeout(() => { socket.destroy(); reject(new Error('Calendar request gate timed out')) }, 180_000)
    socket.once('connect', () => socket.write(`${token}\n`))
    socket.on('data', chunk => {
      input += chunk.toString('utf8')
      if (input !== 'go\n') { socket.destroy(); return }
      granted = true; clearTimeout(timer); resolve(socket)
    })
    socket.once('error', error => { clearTimeout(timer); reject(error) })
    socket.once('close', () => { clearTimeout(timer); if (!granted) reject(new Error('Calendar request gate closed')) })
  })
}

let socket
try {
  const args = process.argv.slice(2)
  if (args.length !== 3 || args[0] !== 'api' || args[1] !== 'get' || !args[2].startsWith('/')) throw new Error('Calendar shim accepts OpenCode API GET reads only')
  socket = await permit()
  const { runCommand } = await import(pathToFileURL(process.env.THREADDECK_CALENDAR_PROCESS_ADAPTER).href)
  const result = await runCommand(process.env.THREADDECK_CALENDAR_OPENCODE, args, {}, 1)
  if (result.stderr) process.stderr.write(result.stderr)
} catch (error) {
  process.stderr.write(`${error instanceof Error ? error.message : 'Calendar API request failed'}\n`)
  process.exitCode = 1
} finally { socket?.end() }
