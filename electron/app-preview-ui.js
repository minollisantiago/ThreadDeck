const api = window.appPreview
const input = document.getElementById('url')
const status = document.getElementById('status')
const phone = document.getElementById('phone')
let fontLoaded = false
let displayedURL = ''
const historyPanel = document.getElementById('preview-history')
const historyList = document.getElementById('preview-history-list')
let historyEntries = [], historyOpen = false, historyQuery = '', activeHistory = -1
function matchingHistory() {
  const query = historyQuery.trim().toLowerCase()
  return historyEntries.filter(entry => `${entry.name} ${entry.url}`.toLowerCase().includes(query))
}
function renderHistory() {
  const entries = matchingHistory()
  historyPanel.hidden = !historyOpen
  historyPanel.style.width = `${input.getBoundingClientRect().width}px`
  input.setAttribute('aria-expanded', String(historyOpen))
  historyList.replaceChildren()
  activeHistory = Math.min(activeHistory, entries.length - 1)
  entries.forEach((entry, index) => {
    const option = document.createElement('li')
    option.className = 'history-option'; option.id = `preview-history-${index}`
    option.setAttribute('role', 'option'); option.setAttribute('aria-selected', String(index === activeHistory))
    const name = document.createElement('strong'), port = document.createElement('span'), url = document.createElement('span')
    name.className = 'history-name'; name.textContent = entry.name
    const address = new URL(entry.url)
    port.className = 'history-port'; port.textContent = `:${address.port || (address.protocol === 'https:' ? '443' : '80')}`
    url.className = 'history-url'; url.textContent = entry.url
    option.title = `${entry.name} — ${entry.url}`
    option.append(name, port, url)
    option.addEventListener('mousedown', event => event.preventDefault())
    option.addEventListener('click', () => selectHistory(entry))
    historyList.append(option)
  })
  document.getElementById('history-empty').hidden = entries.length > 0
  if (historyOpen && activeHistory >= 0) input.setAttribute('aria-activedescendant', `preview-history-${activeHistory}`)
  else input.removeAttribute('aria-activedescendant')
}
function selectHistory(entry) {
  input.value = entry.url
  input.focus()
  historyOpen = false; activeHistory = -1
  renderHistory()
}
input.addEventListener('focus', () => { historyQuery = ''; activeHistory = -1; historyOpen = historyEntries.length > 0; renderHistory() })
input.addEventListener('input', () => { historyQuery = input.value; activeHistory = -1; historyOpen = historyEntries.length > 0; renderHistory() })
input.addEventListener('keydown', event => {
  const entries = matchingHistory()
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    if (!historyEntries.length) return
    event.preventDefault()
    if (!historyOpen) { historyQuery = ''; activeHistory = -1 }
    historyOpen = true
    const count = matchingHistory().length
    activeHistory = count ? (activeHistory + (event.key === 'ArrowDown' ? 1 : activeHistory < 0 ? 0 : -1) + count) % count : -1
    renderHistory()
    document.getElementById(`preview-history-${activeHistory}`)?.scrollIntoView({ block: 'nearest' })
  }
  if (event.key === 'Enter' && historyOpen && activeHistory >= 0 && entries[activeHistory]) { event.preventDefault(); selectHistory(entries[activeHistory]) }
  if (event.key === 'Tab' && historyOpen && !event.shiftKey) { event.preventDefault(); document.getElementById('clear-history').focus() }
  if (event.key === 'Escape' && historyOpen) { event.preventDefault(); historyOpen = false; renderHistory() }
})
document.getElementById('chrome').addEventListener('focusout', event => {
  if (event.relatedTarget !== input && !historyPanel.contains(event.relatedTarget)) { historyOpen = false; renderHistory() }
})
document.getElementById('clear-history').addEventListener('click', () => { historyOpen = false; input.focus(); historyOpen = false; renderHistory(); api.action('clear-history') })
document.getElementById('clear-history').addEventListener('keydown', event => { if (event.key === 'Tab' && event.shiftKey) { event.preventDefault(); input.focus() } })
window.addEventListener('resize', renderHistory)
function render(state) {
  if (!state) return
  const hush = document.querySelector('.preview-hush img')
  if (!hush.hasAttribute('src')) {
    document.querySelector('.preview-hush source').srcset = `hush/${state.scene}.png`
    hush.src = `hush/${state.scene}.apng`
  }
  // Theme/layout updates must not overwrite a draft while Connect is being clicked.
  if (state.url !== displayedURL) { displayedURL = state.url; input.value = state.url }
  status.textContent = state.status
  document.getElementById('empty-state').hidden = state.connected
  document.querySelector('.empty-copy').hidden = state.loading === true
  document.getElementById('loading-state').hidden = state.loading !== true
  document.getElementById('loading-target').textContent = state.url ? new URL(state.url).host : ''
  document.getElementById('connection-status').hidden = !state.connected
  document.getElementById('connection-status').textContent = state.status
  document.getElementById('reload').disabled = !state.url
  document.getElementById('devtools').disabled = !state.connected
  phone.checked = state.phone
  historyEntries = state.history || []
  if (!historyEntries.length || state.loading) historyOpen = false
  renderHistory()
  document.getElementById('history-warning').textContent = state.historyWarning || ''
  document.getElementById('history-warning').hidden = !state.historyWarning
  if (state.theme) {
    document.documentElement.style.colorScheme = state.theme.appearance
    for (const [key, value] of Object.entries(state.theme.colors)) document.documentElement.style.setProperty(`--${key}`, value)
    document.documentElement.style.setProperty('--search-border', state.theme.searchBorder)
  }
  if (!fontLoaded && state.fontURL) {
    fontLoaded = true
    void new FontFace('Inter', `url("${state.fontURL}")`, { weight: '100 900' }).load().then(font => document.fonts.add(font)).catch(() => {})
  }
}
api.onState(render)
void api.state().then(render)
document.getElementById('connect').addEventListener('submit', event => { event.preventDefault(); historyOpen = false; renderHistory(); api.action('connect', input.value) })
document.getElementById('reload').addEventListener('click', () => api.action('reload'))
document.getElementById('devtools').addEventListener('click', () => api.action('devtools'))
phone.addEventListener('change', () => api.action('phone', phone.checked))
for (const action of ['minimize', 'maximize', 'close']) document.getElementById(action).addEventListener('click', () => api.action(action))
new ResizeObserver(() => api.action('layout', Math.ceil(document.getElementById('chrome').getBoundingClientRect().height))).observe(document.getElementById('chrome'))
