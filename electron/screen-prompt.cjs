const { openRecorder } = require('./recorder/host.cjs')

function screenPrompts(ipcMain, trusted) {
  ipcMain.handle('screen-prompt-available', event => Boolean(trusted(event) && process.platform === 'win32'))
  ipcMain.handle('screen-prompt', (event, options) => {
    if (!trusted(event) || process.platform !== 'win32') throw Error('Recorder unavailable')
    return openRecorder(options, event.sender)
  })
}
module.exports = { screenPrompts }
