// Shared WSL/Windows fixture plumbing. Keep child processes asynchronous so
// an isolated native client can call back into the loopback server.
import assert from 'node:assert/strict'
import { execFile, execFileSync } from 'node:child_process'
import { createServer } from 'node:http'
import { copyFileSync, statSync } from 'node:fs'
import { join, basename } from 'node:path'
import { once } from 'node:events'
import { inspect, isDeepStrictEqual } from 'node:util'
export { setTimeout as delay } from 'node:timers/promises'

export const equal = isDeepStrictEqual
export const record = (value) => value !== null && typeof value === 'object' && !Array.isArray(value)
export const size = (value) => value.length ?? Object.keys(value).length
export const present = (value) => Boolean(value) && (typeof value !== 'object' || size(value) > 0)
export function check(value, detail) {
  if (!present(value)) assert.fail(detail ? inspect(detail(), { depth: 3 }) : 'Native scenario assertion failed')
}
export const contains = (values, key) => (values.includes ? values.includes(key) : Object.hasOwn(values, key))
export const get = (obj, key, fallback = null) => (Object.hasOwn(obj, key) ? obj[key] : fallback)
export const starts = (value, prefixes) => prefixes.some((prefix) => value.startsWith(prefix))
export const count = (values, token) =>
  typeof values === 'string' ? values.split(token).length - 1 : values.filter((x) => x === token).length
export const concat = (a, b) => (Buffer.isBuffer(a) ? Buffer.concat([a, b]) : Array.isArray(a) ? a.concat(b) : a + b)
export function clear(state) {
  for (const key of Object.keys(state)) delete state[key]
}
export function first(values, ...fallback) {
  const entry = values[Symbol.iterator]().next()
  if (!entry.done) return entry.value
  if (fallback.length) return fallback[0]
  throw Error('Expected a matching fixture entry')
}
export function partition(text, token) {
  const index = text.indexOf(token)
  return index < 0 ? [text, '', ''] : [text.slice(0, index), token, text.slice(index + token.length)]
}
export function range(start, end) {
  if (end === undefined) {
    end = start
    start = 0
  }
  return Array.from({ length: end - start }, (_, i) => start + i)
}
export const zip = (...lists) => range(Math.min(...lists.map((list) => list.length))).map((i) => lists.map((list) => list[i]))
export const lowest = (values, key) => values.reduce((a, b) => (key(a) <= key(b) ? a : b))
export const isoDate = (ms) => new Date(ms).toISOString().slice(0, 10)
export const today = (zone) => Date.parse(new Intl.DateTimeFormat('en-CA', { timeZone: zone }).format(new Date()))
export function midnight(day, zone) {
  const date = Date.parse(day)
  const clock = new Intl.DateTimeFormat('sv-SE', { timeZone: zone, dateStyle: 'short', timeStyle: 'medium' })
  return date + (date - Date.parse(clock.format(date).replace(' ', 'T') + 'Z'))
}

export function pngHeader(width, height, ...fields) {
  const data = Buffer.alloc(height === undefined ? 4 : 8 + fields.length)
  data.writeUInt32BE(width)
  if (height !== undefined) {
    data.writeUInt32BE(height, 4)
    data.set(fields, 8)
  }
  return data
}
export function silence() {
  const audio = Buffer.alloc(32044)
  audio.write('RIFF')
  audio.writeUInt32LE(32036, 4)
  audio.write('WAVEfmt ', 8)
  audio.writeUInt32LE(16, 16)
  audio.writeUInt16LE(1, 20)
  audio.writeUInt16LE(1, 22)
  audio.writeUInt32LE(16000, 24)
  audio.writeUInt32LE(32000, 28)
  audio.writeUInt16LE(2, 32)
  audio.writeUInt16LE(16, 34)
  audio.write('data', 36)
  audio.writeUInt32LE(32000, 40)
  return audio
}

export const output = ([exe, ...args]) => execFileSync(exe, args, { encoding: 'utf8', timeout: 60000 })
export const binary = ([exe, ...args], input) => execFileSync(exe, args, { input, timeout: 60000, maxBuffer: 32 * 1024 * 1024 })
export function which(name) {
  try {
    return output(['which', name]).trim()
  } catch {
    return null
  }
}
export function copy(file, dest) {
  if (statSync(dest, { throwIfNoEntry: false })?.isDirectory()) dest = join(dest, basename(file))
  copyFileSync(file, dest)
  return dest
}
export function run([exe, ...args], options = {}) {
  return new Promise((resolve, reject) => {
    execFile(exe, args, { timeout: (options.timeout ?? 120) * 1000, maxBuffer: 32 * 1024 * 1024 }, (error, stdout, stderr) => {
      if (error && (options.check || error.killed || typeof error.code !== 'number')) reject(error)
      else resolve({ stdout, stderr, returncode: error?.code ?? 0 })
    })
  })
}
export function controller([exe, ...args]) {
  const child = execFile(exe, args, { encoding: 'utf8' })
  const done = new Promise((resolve) => {
    let stdout = '',
      stderr = ''
    child.stdout.on('data', (data) => (stdout += data))
    child.stderr.on('data', (data) => (stderr += data))
    child.on('close', () => resolve([stdout, stderr]))
  })
  return {
    kill: () => child.kill(),
    get returncode() {
      return child.exitCode
    },
    async communicate(timeout) {
      if (!timeout) return done
      let timer
      try {
        return await Promise.race([
          done,
          new Promise((_, reject) => {
            timer = setTimeout(() => reject(Object.assign(Error('Controller timeout'), { code: 'ETIMEDOUT' })), timeout * 1000)
          }),
        ])
      } finally {
        clearTimeout(timer)
      }
    },
  }
}

export function route(target) {
  const url = new URL(target, 'http://127.0.0.1')
  return { path: url.pathname, query: url.search.slice(1) }
}
export function query(text) {
  const params = new URLSearchParams(text)
  return Object.fromEntries([...params.keys()].map((k) => [k, params.getAll(k)]))
}
export class Handler {
  get mode() {
    return this.constructor.mode
  }
  get mutations() {
    return this.constructor.mutations
  }
  get reads() {
    return this.constructor.reads
  }
  get unread() {
    return this.constructor.unread
  }
  get calendar() {
    return this.constructor.calendar
  }
  get busy() {
    return this.constructor.busy
  }
  constructor(req, response, body) {
    this.server = req.socket.server
    this.path = req.url
    this.headers = Object.fromEntries(
      Object.entries(req.headers).map(([k, val]) => [k.replace(/(^|-)[a-z]/g, (c) => c.toUpperCase()), val]),
    )
    this.response = response
    this.body = body
  }
}
export async function serve(Fixture) {
  const server = createServer(async (req, res) => {
    try {
      res.setHeader('Connection', 'close')
      const chunks = []
      for await (const data of req) chunks.push(data)
      const handler = new Fixture(req, res, Buffer.concat(chunks))
      if (req.method === 'GET') await handler.do_GET()
      else if (req.method === 'POST' && handler.do_POST) await handler.do_POST()
      else res.statusCode = 405
      res.end()
    } catch (error) {
      res.destroy()
      console.error(error)
      process.exitCode = 1
    }
  })
  server.on('connect', (req, socket) => {
    const handler = new Fixture(req, { flushHeaders() {} }, Buffer.alloc(0))
    Promise.resolve(handler.do_CONNECT?.()).finally(() => socket.end('HTTP/1.1 502 Bad Gateway\r\n\r\n'))
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  server.unref()
  server.server_port = server.address().port
  return server
}
