const { app, BrowserWindow, WebContentsView, ipcMain } = require('electron')
const { appPreview } = require('../electron/app-preview.cjs')
app.whenReady().then(() => {
  const owner = new BrowserWindow({ show: false })
  const preview = appPreview({ BrowserWindow, WebContentsView, ipcMain, owner, dashboardPort: 43127,
    historyFile: process.env.THREADDECK_PREVIEW_HISTORY_FILE })
  globalThis.preview = preview
  preview.open()
})
// Keep the test process alive long enough to assert WebContents disposal.
app.on('window-all-closed', () => {})
