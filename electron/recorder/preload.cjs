const { contextBridge, ipcRenderer } = require('electron')
const api = {}
for (const name of ['options', 'sources', 'strip', 'shadow', 'restore', 'speech', 'finish']) {
  api[name] = (value) => ipcRenderer.invoke(`recorder:${name}`, value)
}
api.onClose = (callback) => ipcRenderer.on('recorder:close', () => callback())
contextBridge.exposeInMainWorld('recorder', api)
