const { contextBridge, ipcRenderer } = require('electron')
ipcRenderer.on('window-state', (_event, { maximized, fullscreen }) => {
  document.documentElement?.toggleAttribute('data-windowed', !maximized && !fullscreen)
})
// Custom schemes do not reliably emit will-navigate. Cancel their default
// navigation in the isolated preload and let the main process validate handoffs.
function openLink(event) {
  if (event.button !== 0 && event.button !== 1) return
  const anchor = event.target instanceof Element ? event.target.closest('a[href]') : null
  if (!anchor) return
  const url = new URL(anchor.href)
  if (url.origin === location.origin) return
  event.preventDefault()
  ipcRenderer.send(anchor.hasAttribute('data-chat-external') ? 'open-chat-link' : 'open-discord', url.href)
}
window.addEventListener('click', openLink, true)
window.addEventListener('auxclick', openLink, true)
function previewTheme() {
  const root = document.documentElement, style = getComputedStyle(root)
  return { appearance: root.dataset.appearance === 'light' ? 'light' : 'dark',
    colors: Object.fromEntries(['ground', 'surface', 'row', 'hover', 'text', 'muted', 'subtle', 'rule', 'accent', 'accent-ink', 'warning', 'danger'].map(key => [key, style.getPropertyValue(`--${key}`).trim()])),
    searchBorder: document.querySelector('.search-field input') ? getComputedStyle(document.querySelector('.search-field input')).borderColor : 'transparent',
  }
}
window.addEventListener('DOMContentLoaded', () => {
  if (location.protocol !== 'http:') return
  const syncAppearance = () => {
    const mode = document.documentElement.dataset.appearance
    if (mode === 'dark' || mode === 'light') ipcRenderer.send('appearance-changed', mode)
    ipcRenderer.send('app-preview-theme', previewTheme())
  }
  syncAppearance()
  new MutationObserver(syncAppearance).observe(document.documentElement, { attributes: true, attributeFilter: ['data-appearance', 'data-palette', 'data-light-theme', 'data-dark-theme'] })
})
contextBridge.exposeInMainWorld('threaddeckDesktop', {
  onSnapshot: callback => {
    const listener = (_event, message) => callback(message)
    ipcRenderer.on('live-snapshot', listener)
    ipcRenderer.send('live-snapshot-subscribe')
    return () => {
      ipcRenderer.removeListener('live-snapshot', listener)
      ipcRenderer.send('live-snapshot-unsubscribe')
    }
  },
  conversationChanges: (id, threadId, cursor) => ipcRenderer.invoke('live-changes', id, threadId, cursor),
  cancelConversationChanges: id => ipcRenderer.send('live-changes-cancel', id),
  openAppPreview: () => ipcRenderer.send('open-app-preview', previewTheme()),
  openThreadWindow: id => ipcRenderer.invoke('open-thread-window', id),
  screenPromptAvailable: () => ipcRenderer.invoke('screen-prompt-available'),
  screenPrompt: options => ipcRenderer.invoke('screen-prompt', options),
  viewing: id => ipcRenderer.send('desktop-viewing', id),
  readReceipts: receipts => ipcRenderer.send('desktop-receipts', receipts),
  preferences: patch => ipcRenderer.invoke('desktop-preferences', patch),
  onPreferences: callback => {
    const listener = (_event, settings) => callback(settings)
    ipcRenderer.on('desktop-preferences', listener)
    return () => ipcRenderer.removeListener('desktop-preferences', listener)
  },
  onOpenSession: callback => {
    const listener = (_event, id) => callback(id)
    ipcRenderer.on('open-session', listener)
    ipcRenderer.send('desktop-ready')
    return () => ipcRenderer.removeListener('open-session', listener)
  },
  botMode: () => ipcRenderer.invoke('bot-mode'),
  onBotMode: callback => {
    const listener = (_event, mode) => callback(mode)
    ipcRenderer.on('bot-mode', listener)
    return () => ipcRenderer.removeListener('bot-mode', listener)
  },
  startupState: () => ipcRenderer.invoke('startup-state'),
  reviewSummary: () => ipcRenderer.invoke('review-summary'),
  startupAction: action => { if (['retry', 'logs'].includes(action)) ipcRenderer.send('startup-action', action) },
  onStartup: callback => {
    const listener = (_event, state) => callback(state)
    ipcRenderer.on('startup-progress', listener)
    return () => ipcRenderer.removeListener('startup-progress', listener)
  },
  control: action => { if (['minimize', 'maximize', 'close'].includes(action)) ipcRenderer.send('window-control', action) },
  onMaximized: callback => {
    const listener = (_event, { maximized }) => callback(maximized)
    ipcRenderer.on('window-state', listener)
    return () => ipcRenderer.removeListener('window-state', listener)
  },
})
