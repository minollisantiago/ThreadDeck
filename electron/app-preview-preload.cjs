const { contextBridge, ipcRenderer } = require('electron')
ipcRenderer.on('window-state', (_event, { maximized, fullscreen }) => {
  document.documentElement?.toggleAttribute('data-windowed', !maximized && !fullscreen)
})
contextBridge.exposeInMainWorld('appPreview', {
  state: () => ipcRenderer.invoke('app-preview-state'),
  action: (action, value) => {
    if (['connect', 'reload', 'phone', 'devtools', 'layout', 'minimize', 'maximize', 'close', 'clear-history'].includes(action)) ipcRenderer.send('app-preview-action', action, value)
  },
  onState: callback => ipcRenderer.on('app-preview-state', (_event, state) => callback(state)),
})
