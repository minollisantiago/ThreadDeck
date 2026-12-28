const desktop = window.threaddeckDesktop
function render(state) {
  for (const [phase, value] of Object.entries(state.stages)) {
    const row = document.querySelector(`[data-phase="${phase}"]`)
    if (!row) continue
    row.hidden = value.hidden === true
    row.dataset.state = value.state
    row.querySelector('p').textContent = value.detail
    row.querySelector('.sr-only').textContent = { pending: 'Waiting', working: phase === 'summary' ? 'Preparing' : 'Starting', ready: 'Ready', skipped: 'Skipped', failed: 'Unavailable; continuing startup' }[value.state]
  }
  const visible = Object.values(state.stages).filter(stage => !stage.hidden)
  const ready = visible.filter(stage => ['ready', 'skipped', 'failed'].includes(stage.state)).length
  const count = document.getElementById('ready-count')
  count.textContent = `${String(ready).padStart(2, '0')} / ${String(visible.length).padStart(2, '0')} COMPLETE`
  count.setAttribute('aria-label', `${ready} of ${visible.length} startup tasks complete`)
  document.getElementById('status').textContent = state.error ? 'Startup paused. Your existing services are safe.' : state.connecting ? 'Connecting your dashboard…' : 'Your workspace will open automatically.'
  document.getElementById('error').hidden = !state.error
  document.getElementById('error-message').textContent = state.error ?? ''
  document.getElementById('intro').textContent = state.error ? 'Your workspace could not start.' : 'Getting your workspace ready.'
}
for (const button of document.querySelectorAll('[data-control]')) button.addEventListener('click', () => desktop.control(button.dataset.control))
document.getElementById('retry').addEventListener('click', () => desktop.startupAction('retry'))
document.getElementById('logs').addEventListener('click', () => desktop.startupAction('logs'))
desktop.onStartup(render)
desktop.startupState().then(render)
desktop.onMaximized(maximized => {
  const button = document.querySelector('[data-control="maximize"]')
  button.setAttribute('aria-label', maximized ? 'Restore narrow window' : 'Maximize window')
  button.title = maximized ? 'Restore narrow window' : 'Maximize'
  button.firstElementChild.toggleAttribute('hidden', maximized)
  button.lastElementChild.toggleAttribute('hidden', !maximized)
})

const mark = document.querySelector('.brand-mark svg')
const reducedMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)')
function restEyes() { mark.style.removeProperty('--gaze') }
window.addEventListener('pointermove', event => {
  if (reducedMotion?.matches || event.pointerType === 'touch') return
  const { left, top, width, height } = mark.getBoundingClientRect()
  const dx = event.clientX - (left + width / 2)
  const dy = event.clientY - (top + height * 75.3 / 128)
  // Ease into the full 5.25-unit gaze, keeping both pupils inside their eyes.
  const scale = 5.25 / Math.hypot(dx, dy, 90)
  mark.style.setProperty('--gaze', `translate(${dx * scale}px, ${dy * scale}px)`)
})
document.documentElement.addEventListener('pointerleave', restEyes)
window.addEventListener('blur', restEyes)
window.addEventListener('pointercancel', restEyes)
reducedMotion?.addEventListener('change', restEyes)
