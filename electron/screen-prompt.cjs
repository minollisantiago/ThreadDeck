const { spawn } = require('node:child_process')
const { existsSync } = require('node:fs')
const { join } = require('node:path')

function screenPrompts(ipcMain, trusted) {
  const root = join(process.env.LOCALAPPDATA || '', 'ThreadDeck', 'screen-prompts-v1')
  const python = join(root, 'venv', 'Scripts', 'python.exe')
  const entry = join(root, 'app', 'main.py')
  const available = () => process.platform === 'win32' && existsSync(python) && existsSync(entry)
  let active = false
  ipcMain.handle('screen-prompt-available', event => Boolean(trusted(event) && available()))
  ipcMain.handle('screen-prompt', async (event, options) => {
    if (!trusted(event) || !available() || active) throw new Error('Screen recorder unavailable or busy.')
    if (!Number.isInteger(options?.slots) || options.slots < 0 || options.slots > 10) throw new Error('Invalid attachment budget')
    active = true
    try {
      return await new Promise((resolve, reject) => {
        const child = spawn(python, ['-E', '-s', entry], { cwd: root, windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'] })
        const cancel = () => child.stdin.end()
        event.sender.once('destroyed', cancel)
        child.stdin.on('error', () => {})
        child.stdin.write(JSON.stringify({ v: 1, slots: options.slots, accent: options.accent }) + '\n')
        const chunks = []
        let total = 0
        child.stdout.on('data', bytes => {
          total += bytes.length
          if (total > 32 * 1024 * 1024) child.kill()
          else chunks.push(bytes)
        })
        child.once('error', reject)
        child.once('close', code => {
          event.sender.removeListener('destroyed', cancel)
          if (code !== 0) return reject(new Error('Screen recorder stopped. Check the local installation.'))
          if (!total) return resolve(null)
          try { resolve(JSON.parse(Buffer.concat(chunks).toString('utf8'))) }
          catch { reject(new Error('Incomplete screen recording result.')) }
        })
      })
    } finally { active = false }
  })
}
module.exports = { screenPrompts }
