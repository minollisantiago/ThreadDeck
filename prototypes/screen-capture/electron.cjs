// Windows Electron main-process probe, separate from the installed profile.
const { app, BrowserWindow } = require('electron')
const { spawn } = require('node:child_process')
const { createWriteStream } = require('node:fs')
const { join } = require('node:path')
const { pipeline } = require('node:stream/promises')
const { once } = require('node:events')

app.setPath('userData', join(__dirname, 'profile'))
app.whenReady().then(async () => {
  const bar = new BrowserWindow({
    show: false, focusable: false, frame: false, alwaysOnTop: true,
    x: 70, y: 100, width: 168, height: 46, backgroundColor: '#ff00ff',
  })
  await bar.loadURL('data:text/html,<body style="background:magenta;text-align:center">TEST OVERLAY</body>')
  bar.showInactive()
  const helper = spawn(join(__dirname, 'threaddeck-capture-proof.exe'), process.argv.slice(-2), {
    windowsHide: true, stdio: ['ignore', 'pipe', 'inherit'], timeout: 14000,
  })
  try {
    const [[code]] = await Promise.all([
      once(helper, 'exit'),
      pipeline(helper.stdout, createWriteStream(join(__dirname, 'frames.bin'), { flags: 'wx' })),
    ])
    app.exit(code ?? 1)
  } finally {
    if (helper.exitCode === null) helper.kill()
  }
}).catch(error => { console.error(error); app.exit(1) })
