import { connectMedia } from './media.js'
const call = connectMedia({ port: location.port, token: location.hash.slice(1) }, '/audio.js',
  event => window.ipc.postMessage(JSON.stringify(event)))
window.muteVoice = value => call.mute(value)
window.selectVoice = thread => call.select(thread)
