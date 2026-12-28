const $ = selector => document.querySelector(selector)
const token = location.hash.slice(1)
history.replaceState(null, '', '/')
let current

function end(call, reason = '') {
  if (!call || current !== call) return
  current = null
  call.stream?.getTracks().forEach(track => track.stop())
  call.node?.disconnect()
  call.context?.close()
  call.socket?.close()
  clearInterval(call.timer)
  $('#start').hidden = false
  $('#mute').hidden = $('#end').hidden = true
  $('#state').textContent = 'Ended'
  $('#error').textContent = reason
  $('output').textContent = 'Microphone off'
  draw(0, 0)
}

async function start() {
  if (current) return
  if (!token) { $('#error').textContent = 'Open the private link from the launcher again.'; return }
  const call = current = { muted: false, user: 0, assistant: 0, status: '', ready: false }
  $('#error').textContent = ''
  $('#start').hidden = true
  $('#end').hidden = false
  $('#state').textContent = 'Connecting…'
  $('time').textContent = '00:00'
  try {
    const context = call.context = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' })
    await context.resume()
    await context.audioWorklet.addModule('/audio.js')
    if (current !== call) return
    const stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true } })
    if (current !== call) { stream.getTracks().forEach(track => track.stop()); return }
    call.stream = stream
    stream.getAudioTracks()[0].onended = () => end(call, 'Microphone disconnected.')
    $('output').textContent = 'Microphone ready · waiting for Kimaki'
    const node = call.node = new AudioWorkletNode(context, 'call-audio', { outputChannelCount: [1] })
    const socket = call.socket = new WebSocket(`ws://${location.host}/call`, token)
    socket.binaryType = 'arraybuffer'
    socket.onclose = () => end(call, 'Connection closed. Check the launcher or another open call.')
    node.onprocessorerror = () => end(call, 'Audio processing failed.')
    node.port.onmessage = ({ data }) => {
      if (current !== call || call.muted || socket.readyState !== WebSocket.OPEN || socket.bufferedAmount > 12000) return
      socket.send(data)
      const pcm = new Int16Array(data)
      const rms = Math.sqrt(pcm.reduce((sum, value) => sum + value * value, 0) / pcm.length) / 32768
      draw(context.currentTime, Math.min(1, rms * 12 + .03))
    }
    socket.onmessage = ({ data }) => {
      if (current !== call) return
      if (data instanceof ArrayBuffer) { node.port.postMessage(data, [data]); return }
      const event = JSON.parse(data)
      if (event.error) { end(call, event.error); return }
      if (event.ready) {
        context.createMediaStreamSource(stream).connect(node).connect(context.destination)
        call.ready = true
        $('#state').textContent = 'Listening'
        $('#mute').hidden = false
        $('#mute').textContent = 'Mute'
        const since = performance.now()
        call.timer = setInterval(() => {
          const seconds = Math.floor((performance.now() - since) / 1000)
          $('time').textContent = [Math.floor(seconds / 60), seconds % 60].map(v => String(v).padStart(2, '0')).join(':')
        }, 250)
      }
      if (event.turn) call[event.turn]++
      if (event.lookup) call.status = ` · Lookup ${event.lookup}`
      $('output').textContent = `You ${call.user} · Assistant ${call.assistant}${call.status}`
    }
  } catch { end(call, 'Check browser microphone permissions and your audio device.') }
}

$('#start').onclick = start
$('#end').onclick = () => end(current)
$('#mute').onclick = () => {
  const call = current
  if (!call?.ready) return
  call.muted = !call.muted
  call.stream.getAudioTracks()[0].enabled = !call.muted
  call.node.port.postMessage(call.muted)
  call.socket.send(call.muted ? 'mute' : 'resume')
  $('#state').textContent = call.muted ? 'Muted' : 'Listening'
  $('#mute').textContent = call.muted ? 'Unmute' : 'Mute'
  if (call.muted) draw(0, 0)
}
window.onpagehide = () => end(current)
window.onkeydown = event => {
  if (event.code !== 'Space' || !event.ctrlKey || !event.shiftKey || event.repeat) return
  event.preventDefault()
  if (current) end(current)
  else start()
}

// Same tapered strands as Rune's voice_aurora shader, driven by real input.
const g = $('canvas').getContext('2d')
const gradient = g.createLinearGradient(0, 0, 740, 0)
gradient.addColorStop(0, '#787aff'); gradient.addColorStop(.5, '#f58feb'); gradient.addColorStop(1, '#87f2fa')
function draw(t, amplitude) {
  g.clearRect(0, 0, 740, 124)
  g.strokeStyle = gradient
  g.lineWidth = 2
  for (let j = 0; j < 16; j++) {
    const s = j / 15, phase = t * Math.PI / 2
    g.globalAlpha = j === 0 || j === 15 ? .96 : .22
    g.beginPath()
    for (let i = 0; i <= 740; i += 4) {
      const a = 2 * Math.PI * i / 740
      const v = 14 * Math.sin(2*a - 2*phase + 2.3*s) + 7 * Math.cos(4*a + phase + 3.3*s)
      g.lineTo(i, 62 + 2.8 * Math.sqrt(Math.sin(a / 2)) * amplitude * v)
    }
    g.stroke()
  }
}
draw(0, 0)
