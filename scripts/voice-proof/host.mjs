import { fork, execFile } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import { homedir } from 'node:os'
import path from 'node:path'
import { samples } from './call.mjs'

const data = process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck')
const manifest = JSON.parse(await readFile(path.join(data, 'kimaki-fork.json'), 'utf8').catch(() => {
  throw new Error('Run npm run kimaki:prepare first.')
}))
if (manifest.protocol !== 1 || manifest.upstreamVersion !== '1.4.0') throw new Error('Unsupported prepared Kimaki version')
const { WebSocketServer } = createRequire(manifest.cli)('ws')
const files = new Map(await Promise.all(['index.html', 'client.js', 'audio.js'].map(async file => [
  file === 'index.html' ? '/' : `/${file}`, await readFile(new URL(file, import.meta.url)),
])))

export async function startProof(desktop = false, workspace) {
  // Keep only bounded, allowlisted routing facts. Never log arguments, titles,
  // provider errors, transcripts, credentials, or message bodies.
  const events = []
  let saving = Promise.resolve()
  function trace(operation, outcome) {
    if (!desktop || !workspace) return
    events.push({ at: new Date().toISOString(), operation, outcome })
    if (events.length > 100) events.shift()
    saving = saving.then(() => writeFile(path.join(data, 'voice-actions.json'), JSON.stringify(events), { mode: 0o600 })).catch(() => {})
  }
  let capability = randomBytes(32).toString('hex')
  let origin, validUntil = 0, disposed = false
  if (desktop) {
    files.set('/native', Buffer.from('<!doctype html><script type="module" src="/native.js"></script>'))
    for (const name of ['media','native']) files.set(`/${name}.js`, await readFile(new URL(`../../shared/voice/${name}.js`,import.meta.url)))
  }
  const sockets = new WebSocketServer({ noServer: true, maxPayload: samples * 2, perMessageDeflate: false })
  let owner, host
  const server = createServer((req, res) => {
    const body = files.get(req.url)
    if (!body || req.method !== 'GET' || req.headers.host !== host || (desktop && ['/','/client.js'].includes(req.url))) return res.writeHead(404).end()
    res.writeHead(200, {
      'Content-Type': ['/', '/native'].includes(req.url) ? 'text/html; charset=utf-8' : 'text/javascript',
      'Cache-Control': 'no-store', 'Referrer-Policy': 'no-referrer',
      'Content-Security-Policy': `default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src ws://${host}; frame-ancestors 'none'; base-uri 'none'`,
    }).end(body)
  })
  server.on('upgrade', (req, socket, head) => {
    if (disposed || owner || (desktop && Date.now() >= validUntil) || req.url !== '/call' || req.headers.host !== host || req.headers.origin !== (origin ?? `http://${host}`) ||
        req.headers['sec-websocket-protocol'] !== capability) return socket.destroy()
    sockets.handleUpgrade(req, socket, head, ws => {
      validUntil = 0
      // Whitelist the environment, never pass provider API keys or debugging flags.
      const env = Object.fromEntries(['PATH', 'HOME', 'XDG_DATA_HOME', 'KIMAKI_DATA_DIR', 'OPENCODE_DB', 'KIMAKI_OPENCODE_SERVICE_FILE']
        .filter(key => process.env[key]).map(key => [key, process.env[key]]))
      const child = fork(new URL('worker.mjs', import.meta.url), [manifest.cli, ...(workspace ? ['desktop'] : [])], {
        env, execArgv: [], serialization: 'advanced', stdio: ['ignore', 'ignore', 'ignore', 'ipc'],
      })
      owner = child
      let selection = ''
      const selections = new Map()
      const cancel = new AbortController()
      const tools = workspace?.(cancel.signal, ({ announce, ...update }) => {
        if (cancel.signal.aborted || ws.readyState !== ws.OPEN) return
        ws.send(JSON.stringify(update))
        if (announce && child.connected) child.send({ announce })
      })
      let ready = false, stopped = false, alive = true, queued = 0
      const setup = setTimeout(() => stop('Connection timed out.'), 45000)
      const limit = desktop ? undefined : setTimeout(() => stop('Ten-minute proof complete.'), 600000)
      const heartbeat = setInterval(() => {
        if (!alive) return stop('Lost the desktop connection.')
        alive = false
        ws.ping()
      }, 5000)
      function stop(error) {
        if (stopped) return
        stopped = true
        cancel.abort()
        clearTimeout(setup); clearTimeout(limit); clearInterval(heartbeat)
        if (error && ws.readyState === ws.OPEN) ws.send(JSON.stringify({ error }))
        ws.close()
        if (child.connected) child.send('stop')
        setTimeout(() => { if (child.exitCode === null) child.kill('SIGKILL') }, 500).unref()
      }
      ws.on('pong', () => { alive = true })
      ws.on('error', () => stop())
      ws.on('close', () => stop())
      ws.on('message', (frame, binary) => {
        if (!ready || stopped || !child.connected) return
        if (binary && frame.length === samples * 2) {
          if (queued >= 6) return
          queued++
          child.send(frame, error => { queued--; if (error) stop('Audio channel closed.') })
        }
        else if (!binary && desktop && /^select:(?:\d{17,20})?$/.test(frame.toString())) selection = frame.toString().slice(7)
        else if (!binary && ['mute', 'resume'].includes(frame.toString())) child.send(frame.toString())
        else stop('Invalid desktop audio.')
      })
      child.on('message', message => {
        if (stopped || ws.readyState !== ws.OPEN) return
        if (message.capture) { selections.set(message.capture, selection); trace('delegation', selection ? 'selected' : 'no_selection'); return }
        if (message.rpc && tools) {
          const op = message.input?.operation
          const operation = ['projects','active','find','report','read_messages','continue_reading','create_project','link_project','create_thread','create','send','queue'].includes(op) ? op : 'invalid'
          const reply = result => {
            const status = result.thread && typeof result.thread === 'object' ? result.thread : result
            const code = ['model_unavailable','invalid','unsupported','unlinked','busy','bridge_required','configuration'].includes(status.code) ? status.code : null
            const outcome = ['created','linked','accepted','submitted','failed','unknown'].includes(status.state) ? status.state : null
            trace(operation, code ?? outcome ?? (status.unknown ? 'uncertain' : status.unavailable ? 'unavailable' : status.blocked ? 'blocked' : status.clarify ? 'clarify' : 'ok'))
            if (!stopped && child.connected) child.send({ rpc: message.rpc, result })
          }
          void tools(message.input, selections.get(message.turnId) ?? '', message.turnId).then(reply, () => reply({ unavailable: true }))
          return
        }
        if (message.error) return stop(message.error)
        if (message.ready) { ready = true; clearTimeout(setup) }
        if (!Buffer.isBuffer(message)) ws.send(JSON.stringify(message))
        else if (ready && ws.bufferedAmount < 12000) ws.send(message)
      })
      child.on('error', () => stop('Could not run the voice worker.'))
      child.on('close', () => { owner = null; stop('The voice worker stopped.') })
    })
  })
  await new Promise((resolve, reject) => server.once('error', reject).listen(0, '127.0.0.1', resolve))
  host = `127.0.0.1:${server.address().port}`
  return {
    url: `http://${host}/#${capability}`,
    issue(clientOrigin) {
      if (owner || disposed) return null
      capability = randomBytes(32).toString('hex')
      origin = clientOrigin
      validUntil = Date.now() + 45000
      return { port: server.address().port, token: capability }
    },
    close() { disposed = true; for (const ws of sockets.clients) ws.terminate(); server.close() },
  }
}

if (import.meta.main) {
  const proof = await startProof()
  if (process.argv.includes('--open')) {
    execFile('/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe',
      ['-NoProfile', '-NonInteractive', '-Command', `Start-Process '${proof.url}'`],
      error => { if (error) { console.error('Run without --open and open the printed address.'); proof.close() } })
  } else console.log('Private local voice test:', proof.url)
  console.log('ThreadDeck Voice proof · Ctrl+C to stop')
  process.once('SIGINT', proof.close)
  process.once('SIGTERM', proof.close)
}
