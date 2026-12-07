const api = window.appPreview
const input = document.getElementById('url')
const status = document.getElementById('status')
const phone = document.getElementById('phone')
let fontLoaded = false
let displayedURL = ''
function render(state) {
  if (!state) return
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
  if (state.theme) {
    document.documentElement.style.colorScheme = state.theme.appearance
    for (const [key, value] of Object.entries(state.theme.colors)) document.documentElement.style.setProperty(`--${key}`, value)
    document.documentElement.style.setProperty('--search-border', state.theme.searchBorder)
  }
  if (!fontLoaded && state.fontURL) {
    fontLoaded = true
    void new FontFace('JetBrains Mono', `url("${state.fontURL}")`).load().then(font => document.fonts.add(font)).catch(() => {})
  }
}
api.onState(render)
void api.state().then(render)
document.getElementById('connect').addEventListener('submit', event => { event.preventDefault(); api.action('connect', input.value) })
document.getElementById('reload').addEventListener('click', () => api.action('reload'))
document.getElementById('devtools').addEventListener('click', () => api.action('devtools'))
phone.addEventListener('change', () => api.action('phone', phone.checked))
for (const action of ['minimize', 'maximize', 'close']) document.getElementById(action).addEventListener('click', () => api.action(action))
new ResizeObserver(() => api.action('layout', Math.ceil(document.getElementById('chrome').getBoundingClientRect().height))).observe(document.getElementById('chrome'))
