// Shared by Electron's main frame and the dedicated, one-call Rune media helper.
export function connectMedia(ticket, worklet, update) {
  let socket, context, stream, node, stopped = false, muted = false
  // Each voice owns its own attack, release and travel clock. Short gaps
  // between syllables keep a wave moving; a new turn starts at its edge.
  function envelope() {
    let level = 0, time = 0
    return rms => {
      const target = Math.min(1, Math.max(0, (rms - .005) * 13))
      level += (target - level) * (target > level ? .66 : .29)
      if (level < .025) level = 0
      time = level ? time + .04 : 0
      return { level, time }
    }
  }
  let micLevel = envelope()
  const agentLevel = envelope()
  const timeout = setTimeout(() => stop('Voice connection timed out.'), 50000)
  function stop(error) {
    if (stopped) return
    stopped = true
    clearTimeout(timeout)
    stream?.getTracks().forEach(track => track.stop())
    node?.disconnect()
    context?.close()
    socket?.close()
    window.removeEventListener('pagehide', leave)
    update({ ended: true, error })
  }
  const leave = () => stop()
  window.addEventListener('pagehide', leave)
  async function start() {
    context = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' })
    await context.resume()
    await context.audioWorklet.addModule(worklet)
    if (stopped) return
    const mic = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true } })
    if (stopped) { mic.getTracks().forEach(track => track.stop()); return }
    stream = mic
    mic.getAudioTracks()[0].onended = () => stop('Microphone disconnected.')
    node = new AudioWorkletNode(context, 'call-audio', { outputChannelCount: [1], processorOptions: { relay: true } })
    node.onprocessorerror = () => stop('Audio processing failed.')
    socket = new WebSocket(`ws://127.0.0.1:${ticket.port}/call`, ticket.token)
    socket.binaryType = 'arraybuffer'
    socket.onclose = () => stop('Voice connection closed.')
    node.port.onmessage = ({ data }) => {
      if (stopped || socket.readyState !== WebSocket.OPEN) return
      if (data instanceof ArrayBuffer) {
        if (!muted && socket.bufferedAmount <= 12000) socket.send(data)
        return
      }
      const user = micLevel(muted ? 0 : data.mic), agent = agentLevel(data.agent)
      update({ level: user.level, micTime: user.time, output: agent.level, agentTime: agent.time })
    }
    socket.onmessage = ({ data }) => {
      if (stopped) return
      if (data instanceof ArrayBuffer) {
        node.port.postMessage(data, [data]); return
      }
      const event = JSON.parse(data)
      if (event.error) return stop(event.error)
      if (event.ready) {
        clearTimeout(timeout)
        context.createMediaStreamSource(stream).connect(node).connect(context.destination)
        update({ ready: true })
      }
      if (event.action) update({ ...event, thread: event.thread })
    }
  }
  start().catch(() => stop('Check microphone permission and audio devices.'))
  return {
    stop: leave,
    select(thread = '') { if (!stopped && socket?.readyState === WebSocket.OPEN) socket.send(`select:${thread}`) },
    mute(value) {
      if (stopped || socket?.readyState !== WebSocket.OPEN) return
      muted = value
      stream.getAudioTracks()[0].enabled = !muted
      node.port.postMessage(muted)
      socket.send(muted ? 'mute' : 'resume')
      micLevel = envelope()
      update({ muted, level: 0, micTime: 0 })
    },
  }
}
