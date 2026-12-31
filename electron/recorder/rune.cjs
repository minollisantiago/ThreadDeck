// Standalone entry for the native host. Use a separate, non-persistent session.
const { app } = require('electron')
const { connect } = require('node:net')
const { join } = require('node:path')
const { openRecorder } = require('./host.cjs')
app.setPath('userData', join(process.env.LOCALAPPDATA, 'ThreadDeck', 'Recorder'))
app.on('window-all-closed', () => {})
const port = Number(process.env.TD_RECORDER_PORT)
const token = process.env.TD_RECORDER_TOKEN
delete process.env.TD_RECORDER_TOKEN
if (!token || !port) throw Error('Missing recorder host')
const socket = connect(port, '127.0.0.1', () => socket.write(token))
socket.on('error', () => app.exit(1))
socket.on('close', () => app.exit())
let request = ''
socket.setEncoding('utf8').on('data', async (part) => {
  request += part
  if (request.length > 2048) return socket.destroy()
  if (!request.endsWith('\n')) return
  socket.removeAllListeners('data')
  try {
    await app.whenReady()
    const result = await openRecorder(JSON.parse(request))
    socket.end(JSON.stringify(result))
  } catch {
    socket.destroy()
  }
})
