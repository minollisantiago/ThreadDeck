import { select, associate, payload, stamp } from './timeline.js'
const api = window.recorder
const $ = (s) => document.querySelector(s)
const node = (tag, cls, text) => {
  const el = document.createElement(tag)
  if (cls) el.className = cls
  if (text) el.textContent = text
  return el
}
const icons = {
  window: 'M3 4h18v16H3zM3 9h18M6 6.5h1m2 0h1',
  screen: 'M2 3h20v14H2zM12 17v4M8 21h8',
  mic: 'M9 5a3 3 0 1 1 6 0v6a3 3 0 1 1-6 0ZM5 10v1a7 7 0 0 0 14 0v-1m-7 8v4',
  close: 'M6 6l12 12M6 18L18 6',
  trash: 'M3 6h18M5 6l1 14q0 1 2 1h8q2 0 2-1l1-14M9 6V3h6v3m-5 4v7m4-7v7',
  pause: 'M6 4h4v16H6zM14 4h4v16h-4z',
  play: 'M6 4l13 8-13 8z',
  stop: 'M7 5h10q2 0 2 2v10q0 2-2 2H7q-2 0-2-2V7q0-2 2-2Z',
  grip: 'M9 5h.1M15 5h.1M9 12h.1M15 12h.1M9 19h.1M15 19h.1',
  undo: 'M3 4v7h7M3 11a9 9 0 1 1 2 7',
  add: 'M4 4h16v16H4zM12 8v8M8 12h8',
}
function icon(el, name) {
  el.querySelector('svg')?.remove()
  el.insertAdjacentHTML(
    'afterbegin',
    `<svg aria-hidden="true" viewBox="0 0 24 24" stroke-width="${name === 'grip' ? 3 : 1.8}" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" fill="${['stop', 'play', 'pause'].includes(name) ? 'currentColor' : 'none'}"><path d="${icons[name]}"/></svg>`,
  )
}
document.querySelectorAll('[data-icon]').forEach((el) => icon(el, el.dataset.icon))
let options,
  stage = 'setup',
  generation = 0,
  source,
  kind = 'window',
  capture,
  previous,
  rows = []
const video = $('video')
// Pass clicks on the shadow through to the demonstrated app. Windows forwards
// mouse moves so the bar can receive clicks again as soon as the pointer returns.
let outside = false
document.addEventListener('mousemove', (event) => {
  if (!document.body.classList.contains('floating')) return
  const shadow = !event.target.closest('section')
  if (shadow === outside) return
  outside = shadow
  api.shadow(outside)
})
function show(id) {
  hidePreview()
  if (micMenu.matches(':popover-open')) micMenu.hidePopover()
  stage = id
  const floating = id === 'strip' || (id === 'confirm' && previous === 'strip')
  document.body.classList.toggle('floating', floating)
  if (!floating) outside = false
  for (const el of document.querySelectorAll('section')) el.hidden = el.id !== id
}
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const preview = $('#sourcePreview')
let previewTimer
function hidePreview() {
  clearTimeout(previewTimer)
  preview.hidden = true
  preview.querySelector('img').removeAttribute('src')
}
function previewSource(target, item) {
  hidePreview()
  if (!item.image || micMenu.matches(':popover-open')) return
  previewTimer = setTimeout(() => {
    const rect = target.getBoundingClientRect()
    preview.querySelector('img').src = item.image
    preview.querySelector('span').textContent = item.title
    preview.hidden = false
    const x = rect.left + (rect.width - preview.offsetWidth) / 2
    const y = rect.top > preview.offsetHeight + 12 ? rect.top - preview.offsetHeight - 9 : rect.bottom + 9
    preview.style.left = `${Math.max(8, Math.min(x, innerWidth - preview.offsetWidth - 8))}px`
    preview.style.top = `${Math.max(8, Math.min(y, innerHeight - preview.offsetHeight - 8))}px`
  }, 450)
}
$('#targets').onscroll = hidePreview
window.addEventListener('resize', hidePreview)
async function list(type) {
  hidePreview()
  const serial = ++generation
  source = null
  kind = type
  $('#start').disabled = true
  document
    .querySelectorAll('[data-type]')
    .forEach((el) => el.setAttribute('aria-pressed', String(el.dataset.type === type)))
  const grid = $('#targets')
  grid.classList.toggle('displays', type === 'screen')
  grid.replaceChildren(node('span', 'empty', 'Loading previews…'))
  try {
    const sources = await api.sources(type)
    if (serial !== generation) return
    grid.replaceChildren()
    for (const item of sources) {
      const target = node('label', 'target'),
        radio = node('input'),
        tile = node('span', 'tile'),
        caption = node('span', 'caption')
      radio.type = 'radio'
      radio.name = 'source'
      radio.onchange = () => {
        hidePreview()
        source = item.id
        $('#start').disabled = false
      }
      if (item.image) {
        const img = node('img')
        img.alt = ''
        img.src = item.image
        tile.append(img)
      } else tile.textContent = 'Preview unavailable'
      if (item.icon) {
        const img = node('img')
        img.alt = ''
        img.src = item.icon
        caption.append(img)
      }
      caption.append(item.title)
      target.onpointerenter = () => previewSource(target, item)
      target.onpointerleave = hidePreview
      radio.onfocus = () => {
        if (radio.matches(':focus-visible')) previewSource(target, item)
      }
      radio.onblur = hidePreview
      target.append(radio, tile, caption)
      grid.append(target)
    }
    if (!sources.length) grid.append(node('span', 'empty', 'No sources available.'))
  } catch {
    if (serial === generation) grid.replaceChildren(node('span', 'empty', 'Could not load previews.'))
  }
}
const mic = $('#mic'), micMenu = $('#microphones')
micMenu.addEventListener('toggle', (event) => {
  if (event.newState !== 'open') return
  hidePreview()
  micMenu.querySelector('[aria-checked="true"]')?.focus()
})
mic.onkeydown = (event) => {
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    micMenu.showPopover()
  }
}
micMenu.onkeydown = (event) => {
  const items = [...micMenu.children]
  const index = items.indexOf(document.activeElement)
  const next = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: items.length - 1 }[event.key]
  if (next === undefined) return
  event.preventDefault()
  items[(next + items.length) % items.length].focus()
}
micMenu.onfocusout = (event) => {
  if (event.relatedTarget && !micMenu.contains(event.relatedTarget) && event.relatedTarget !== mic) micMenu.hidePopover()
}
async function microphones() {
  const inputs = (await navigator.mediaDevices.enumerateDevices()).filter(
    (d) => d.kind === 'audioinput' && d.deviceId !== 'communications',
  )
  if (!inputs.length) inputs.push({ deviceId: '', label: 'Default microphone' })
  const selected = inputs.find((d) => d.deviceId === mic.value) || inputs[0]
  micMenu.replaceChildren()
  inputs.forEach((device, index) => {
    const isDefault = device.deviceId === 'default' || !device.deviceId
    const label = device.label || (isDefault ? 'Default microphone' : `Microphone ${index + 1}`)
    // Windows adds a localized default prefix, input type and USB identifiers.
    const clean = label.replace(/\s*\([\da-f]{4}:[\da-f]{4}\)$/i, '')
    const name = clean.match(/(?:micrófono|microphone|mic) \((?:\d+- )?([^()]+)\)$/i)?.[1] || clean
    const button = node('button'), text = node('span', '', isDefault ? 'System default' : name)
    if (isDefault || name !== clean) text.append(node('small', '', isDefault ? name : clean))
    button.setAttribute('role', 'menuitemradio')
    button.tabIndex = -1
    button.title = label
    icon(button, isDefault ? 'screen' : 'mic')
    button.append(text)
    micMenu.append(button)
    function choose() {
      mic.value = device.deviceId
      mic.querySelector('span').textContent = name
      mic.title = label
      mic.setAttribute('aria-label', `Microphone: ${label}`)
      for (const option of micMenu.children) option.setAttribute('aria-checked', String(option === button))
    }
    button.setAttribute('aria-checked', 'false')
    if (device === selected) choose()
    button.onclick = () => {
      choose()
      micMenu.hidePopover()
      mic.focus()
    }
  })
}
document.querySelectorAll('[data-type]').forEach((btn) => (btn.onclick = () => list(btn.dataset.type)))
function release() {
  if (!capture) return
  clearInterval(capture.timer)
  for (const stream of [capture.mic, capture.display]) for (const track of stream?.getTracks() || []) track.stop()
  capture.audio?.close()
  capture.live?.pause()
  capture = null
}
function finish(result = null) {
  release()
  return api.finish(result)
}
function close() {
  const modal = $('dialog[open]')
  if (modal) return modal.close()
  if (stage === 'confirm') return $('#back').click()
  if (stage === 'strip' || stage === 'review') {
    if (stage === 'strip' && capture?.recorder?.state === 'recording') pause()
    video.pause()
    previous = stage
    show('confirm')
    $('#back').focus()
  } else finish()
}
api.onClose(close)
document.onkeydown = (e) => {
  if (e.key !== 'Escape' || $('dialog[open]') || micMenu.matches(':popover-open')) return
  if (!preview.hidden) hidePreview()
  else close()
}
for (const id of ['cancelTop', 'cancel', 'abort', 'discard', 'delete']) $('#' + id).onclick = close
$('#erase').onclick = () => finish()
$('#back').onclick = () => show(previous)
$('#done').onclick = () => $('#summary').close()
const player = $('#player')
$('#return').onclick = () => player.close()
player.onclose = () => video.pause()
$('#playback').onclick = () => playback(0, null, true)
async function playback(ms, row, play) {
  const button = $('#replace')
  button.hidden = !row
  button.disabled = true
  player.showModal()
  try {
    await seek(ms)
    if (!player.open) return
    if (play) await video.play()
    button.disabled = false
    button.onclick = () => {
      video.pause()
      if (video.seeking) return
      if (!row.include && rows.filter((r) => r.include).length >= Math.min(8, options.slots)) {
        player.close()
        $('#notice').textContent = 'Exclude a screenshot first.'
        return
      }
      row.frame = Math.round(video.currentTime * 1000)
      row.image = screenshot()
      row.include = true
      player.close()
      renderRow(row, $('#rows').children[rows.indexOf(row)])
      count()
    }
  } catch {
    player.close()
    $('#notice').textContent = 'Could not play recording.'
  }
}
function progress(text, { captionDesk = false } = {}) {
  $('#caption-desk').hidden = !captionDesk
  show('wait')
  $('#progress').textContent = text
}
async function fail(message) {
  release()
  await api.restore(false)
  show('setup')
  $('#error').textContent = message
  await list(kind)
}
function elapsed(c) {
  return Math.round(c.past + (c.paused ? 0 : performance.now() - c.started))
}
const levels = new Array(8).fill(0)
function drawLevel(value) {
  const meter = $('#meter')
  meter.setAttribute('aria-valuenow', String(Math.round(value * 100)))
  levels.shift()
  levels.push(value)
  const ctx = meter.querySelector('canvas').getContext('2d')
  ctx.clearRect(0, 0, 60, 36)
  ctx.fillStyle = options.accent
  levels.forEach((v, i) => {
    const height = Math.round(4 + Math.sqrt(v) * 30)
    ctx.fillRect(i * 8, (36 - height) / 2, 4, height)
  })
}
function pause() {
  const c = capture
  if (!c || c.stopping) return
  if (c.paused) {
    c.started = performance.now()
    c.recorder.resume()
  } else {
    c.past = elapsed(c)
    c.recorder.pause()
  }
  c.paused = !c.paused
  $('#strip').classList.toggle('paused', c.paused)
  $('#pause').title = $('#pause').ariaLabel = c.paused ? 'Resume' : 'Pause'
  icon($('#pause'), c.paused ? 'play' : 'pause')
  $('time').textContent = stamp(c.past).slice(0, 5)
  levels.fill(0)
  drawLevel(0)
}
$('#pause').onclick = pause
$('#stop').onclick = () => stop()
$('#start').onclick = async () => {
  if (!source || stage !== 'setup') return
  const deviceId = $('#mic').value
  for (let i = 3; i > 0; i--) {
    progress(`Recording in ${i}…`)
    await delay(1000)
  }
  const c = (capture = { samples: [], parts: [], bytes: 0, past: 0, paused: false })
  let message = 'Check microphone access and try again.'
  try {
    if (!source) throw Error('No source selected')
    c.mic = await navigator.mediaDevices.getUserMedia({
      audio: deviceId ? { deviceId: { exact: deviceId } } : true,
      video: false,
    })
    message = 'Source unavailable. Select it again.'
    await api.strip(source)
    c.display = await navigator.mediaDevices.getDisplayMedia({
      video: { width: { max: 1920 }, height: { max: 1080 }, frameRate: { max: 15 } },
      audio: false,
    })
    const stream = new MediaStream([...c.display.getVideoTracks(), ...c.mic.getAudioTracks()])
    c.live = node('video')
    c.live.muted = true
    c.live.srcObject = c.display
    await c.live.play()
    message = 'Could not start recording.'
    c.audio = new AudioContext()
    const meter = c.audio.createAnalyser()
    meter.fftSize = 256
    c.audio.createMediaStreamSource(c.mic).connect(meter)
    const waveform = new Float32Array(meter.fftSize)
    const canvas = node('canvas')
    canvas.width = 192
    canvas.height = 108
    const ctx = canvas.getContext('2d', { willReadFrequently: true })
    const recorder = (c.recorder = new MediaRecorder(stream, {
      mimeType: 'video/webm;codecs=vp8,opus',
      videoBitsPerSecond: 5000000,
    }))
    recorder.ondataavailable = (e) => {
      c.bytes += e.data.size
      if (c.bytes > 128 * 1024 * 1024) {
        c.parts = []
        if (c === capture) fail('Recording too large. Try a shorter clip.')
        return
      }
      c.parts.push(e.data)
      if (c.bytes > 125 * 1024 * 1024 && c === capture) stop()
    }
    recorder.onerror = () => {
      if (c === capture) fail('Recording interrupted.')
    }
    recorder.onstop = () => {
      if (c === capture) processClip(c).catch(() => fail('Could not read recording.'))
    }
    for (const track of stream.getTracks())
      track.onended = () => {
        if (c === capture) stop()
      }
    $('#targets').replaceChildren()
    $('#strip').classList.remove('paused')
    icon($('#pause'), 'pause')
    $('#pause').title = $('#pause').ariaLabel = 'Pause'
    show('strip')
    recorder.start(500)
    c.started = performance.now()
    const sample = () => {
      if (c.paused) return
      const ms = elapsed(c)
      if (ms >= 120000) return stop()
      $('time').textContent = stamp(ms).slice(0, 5)
      meter.getFloatTimeDomainData(waveform)
      drawLevel(Math.min(1, Math.max(Math.max(...waveform), -Math.min(...waveform)) * 6))
      ctx.drawImage(c.live, 0, 0, 192, 108)
      c.samples.push({ ms, pixels: ctx.getImageData(0, 0, 192, 108).data })
    }
    c.timer = setInterval(sample, 120)
    sample()
  } catch {
    await fail(message)
  }
}
function stop() {
  const c = capture
  if (!c?.recorder || c.stopping) return
  c.stopping = true
  clearInterval(c.timer)
  progress('Processing…')
  if (c.recorder.state !== 'inactive') c.recorder.stop()
  for (const track of [...c.mic.getTracks(), ...c.display.getTracks()]) track.stop()
}
async function speech(blob) {
  const context = new OfflineAudioContext(1, 1, 16000)
  const audio = await context.decodeAudioData(await blob.arrayBuffer())
  const samples = audio.getChannelData(0)
  if (!samples.some((v) => Math.abs(v) > 0.002)) return []
  const pcm = Int16Array.from(samples, (v) => Math.max(-32768, Math.min(32767, Math.round(v * 32767))))
  return api.speech(new Uint8Array(pcm.buffer))
}
function waitVideo(event) {
  return new Promise((resolve, reject) => {
    const clear = () => {
      clearTimeout(timer)
      video.removeEventListener(event, ok)
      video.removeEventListener('error', bad)
    }
    const ok = () => {
        clear()
        resolve()
      },
      bad = () => {
        clear()
        reject(Error('Unavailable frame'))
      }
    const timer = setTimeout(bad, 10000)
    video.addEventListener(event, ok)
    video.addEventListener('error', bad)
  })
}
async function seek(ms) {
  video.pause()
  const ready = waitVideo('seeked')
  video.currentTime = ms / 1000
  await ready
}
function screenshot() {
  const canvas = node('canvas')
  canvas.width = video.videoWidth
  canvas.height = video.videoHeight
  canvas.getContext('2d').drawImage(video, 0, 0)
  return canvas.toDataURL('image/jpeg', 0.91)
}
async function processClip(c) {
  release()
  await api.restore(true)
  progress('Transcribing locally…', { captionDesk: true })
  const blob = new Blob(c.parts, { type: 'video/webm' })
  c.parts = []
  let phrases = []
  try {
    phrases = await speech(blob)
    $('#notice').textContent = phrases.length ? '' : 'No speech detected. Add context below.'
  } catch {
    $('#notice').textContent = 'Transcription unavailable. Add context below.'
  }
  progress('Choosing screenshots…', { captionDesk: true })
  const frames = select(c.samples, options.slots, phrases)
  c.samples = []
  const loaded = waitVideo('loadeddata')
  if (video.src) URL.revokeObjectURL(video.src)
  video.src = URL.createObjectURL(blob)
  await loaded
  // MediaRecorder's live WebM lacks a duration until Chromium reads the end.
  if (!Number.isFinite(video.duration)) await seek(1e9)
  rows = associate(phrases, frames)
  $('#rows').replaceChildren()
  for (const row of rows) {
    if (row.frame != null) {
      await seek(row.frame)
      row.image = screenshot()
      row.include = true
    }
    renderRow(row)
  }
  const duration = Number.isFinite(video.duration) ? Math.round(video.duration * 1000) : c.past
  $('#playback').append(stamp(duration).slice(0, 5))
  count()
  show('review')
}
function count() {
  const total = rows.filter((r) => r.include).length
  if ($('#notice').textContent === 'Exclude a screenshot first.' && total < Math.min(options.slots, 8))
    $('#notice').textContent = ''
  $('#count').textContent = `${total} screenshot${total === 1 ? '' : 's'} · Video stays local`
}
function renderRow(row, previousLine) {
  const line = node('div', 'sample'),
    right = node('div', 'edit'),
    actions = node('div', 'actions'),
    edit = node('textarea')
  const jump = node('button', 'jump', stamp(row.ms))
  icon(jump, 'play')
  jump.title = 'Play from this timestamp'
  jump.onclick = () => playback(row.ms, options.slots ? row : null, true)
  actions.append(jump)
  if (row.image) {
    const shot = node('button', 'shot'),
      img = node('img'),
      toggle = node('button', 'toggle')
    img.src = row.image
    img.alt = `Screenshot at ${stamp(row.frame)}`
    shot.append(img, node('span', 'frame-time', stamp(row.frame)))
    shot.title = 'Enlarge or change screenshot'
    line.append(shot)
    shot.onclick = () => playback(row.frame, row, false)
    const update = () => {
      toggle.title = toggle.ariaLabel = `${row.include ? 'Exclude' : 'Restore'} screenshot at ${stamp(row.frame)}`
      icon(toggle, row.include ? 'close' : 'undo')
      line.classList.toggle('excluded', !row.include)
    }
    toggle.onclick = () => {
      if (!row.include && rows.filter((r) => r.include).length >= Math.min(8, options.slots)) {
        $('#notice').textContent = 'Exclude a screenshot first.'
        return
      }
      row.include = !row.include
      update()
      count()
    }
    update()
    actions.append(toggle)
  } else if (options.slots) {
    const add = node('button', 'toggle')
    icon(add, 'add')
    add.title = add.ariaLabel = 'Add screenshot at ' + stamp(row.ms)
    add.onclick = () => playback(row.ms, row, false)
    actions.append(add)
  }
  edit.value = row.text
  edit.placeholder = 'Add context…'
  edit.ariaLabel = `Transcript at ${stamp(row.ms)}`
  edit.oninput = () => (row.text = edit.value)
  right.append(actions, edit)
  line.append(right)
  if (previousLine) previousLine.replaceWith(line)
  else $('#rows').append(line)
}
async function submit(preview) {
  try {
    const result = payload(rows, options.slots)
    if (preview) {
      $('pre').textContent = result.text
      $('#summary').showModal()
    } else await finish(result)
  } catch (e) {
    $('#notice').textContent = e.message.startsWith('Error invoking') ? 'Could not add recording.' : e.message
  }
}
$('#preview').onclick = () => submit(true)
$('#attach').onclick = () => submit(false)
api.options().then((data) => {
  options = data
  document.documentElement.style.setProperty('--accent', options.accent)
  list('window')
  microphones().catch(() => ($('#error').textContent = 'Check microphone access.'))
})
