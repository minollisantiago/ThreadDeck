const { contextBridge, ipcRenderer } = require('electron')
contextBridge.exposeInMainWorld('appPreview', {
  state: () => ipcRenderer.invoke('app-preview-state'),
  action: (action, value) => {
    if (['connect', 'reload', 'phone', 'devtools', 'layout', 'minimize', 'maximize', 'close', 'clear-history'].includes(action)) ipcRenderer.send('app-preview-action', action, value)
  },
  onState: callback => ipcRenderer.on('app-preview-state', (_event, state) => callback(state)),
})
