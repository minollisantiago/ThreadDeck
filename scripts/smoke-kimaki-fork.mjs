// Exercises the actual prepared adapter and Kimaki prompt/skill code with in-memory
// transports. Never logs in to Discord, starts OpenCode, or reads conversation data.
import assert from 'node:assert/strict'
import { EventEmitter } from 'node:events'
import { mkdtemp, mkdir, readFile, writeFile, rm } from 'node:fs/promises'
import { randomUUID } from 'node:crypto'
import { homedir } from 'node:os'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { createServer } from 'node:http'
import { createRequire } from 'node:module'
import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import ffmpegPath from 'ffmpeg-static'

const data = process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck')
const manifest = JSON.parse(await readFile(path.join(data, 'kimaki-fork.json'), 'utf8'))
const { attachThreadDeckBridge } = await import(pathToFileURL(path.join(path.dirname(manifest.cli), 'threaddeck-adapter.js')).href)
const { emptyView } = await import(pathToFileURL(path.join(path.dirname(manifest.cli), 'thread-reducer.js')).href)
const scratch = await mkdtemp('/tmp/opencode/threaddeck-adapter-test-')
let transcriptionRequests = 0
const provider = createServer(async (request, response) => {
  let body = ''
  for await (const chunk of request) body += chunk
  const input = JSON.parse(body)
  assert.equal(input.model, 'gpt-audio-1.5')
  transcriptionRequests++
  if (transcriptionRequests === 2) {
    const audio = input.messages[0].content.find(part => part.type === 'input_audio').input_audio
    assert.equal(audio.format, 'wav')
    assert.equal(Buffer.from(audio.data, 'base64').subarray(0, 4).toString(), 'RIFF')
  }
  response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify({ choices: [{ finish_reason: 'stop', message: { tool_calls: [{ function: { name: 'transcriptionResult', arguments: JSON.stringify({ transcription: '/review this spoken task as text', route: 'btw', agent: 'plan' }) } }] } }] }))
})
await new Promise(resolve => provider.listen(0, '127.0.0.1', resolve))
const providerUrl = `http://127.0.0.1:${provider.address().port}`
const originalData = process.env.THREADDECK_DATA_DIR
process.env.THREADDECK_DATA_DIR = scratch
const id = '100000000000000001', sessionId = 'ses_synthetic', sent = [], received = [], interrupted = []
const modelChanges = []
let currentModel = { providerID: 'test', id: 'model', variant: 'medium' }
let sequence = 100000000000000010n
const discord = new EventEmitter()
discord.user = { id: '100000000000000099' }
discord.isReady = () => true
const profileRequests = []
// Exercise the real discord.js manager signature, not a permissive imitation.
const { Client, Guild } = createRequire(manifest.cli)('discord.js')
const profileClient = new Client({ intents: [] })
const profileGuild = new Guild(profileClient, { id: '100000000000000088', name: 'Synthetic guild', features: [] })
profileClient.guilds.cache.set(profileGuild.id, profileGuild)
discord.guilds = profileClient.guilds
let profileName = 'Synthetic User'
let profileFailure = null
let guildScopedProfiles = false
profileClient.rest.get = async route => {
  profileRequests.push(route)
  assert.match(route, /^(\/users\/\d{17,20}|\/guilds\/\d{17,20}\/members\/\d{17,20})$/)
  if (guildScopedProfiles && route.startsWith('/users/')) throw { status: 403, code: 'REST route is outside the authorized guild scope' }
  if (profileFailure) throw profileFailure
  const user = { id: route.split('/').at(-1), username: 'synthetic-user', global_name: profileName, discriminator: '0', avatar: 'a'.repeat(32), bot: route.endsWith(discord.user.id) }
  return route.startsWith('/guilds/') ? { user, roles: [], joined_at: '2026-01-01T00:00:00Z' } : user
}
discord.users = profileClient.users
const buttonId = '0123456789abcdef', customId = `action_button:${buttonId}:0`
const agentUi = [{ id: buttonId, sessionId, buttons: [{ label: 'Adaptive shimmer' }] }]
const dismissals = []
discord.channels = { fetch: async () => ({ id, parentId: id, members: { add: async () => {} }, name: 'Synthetic test', isThread: () => true, isSendable: () => true,
  send: async payload => { sent.push(payload); return { id: String(sequence++) } },
}) }
discord.rest = { get: async route => {
  const message = { id: '100000000000000002', channel_id: id, content: 'Published Discord payload', timestamp: '2026-10-24T00:00:00Z', author: { id: discord.user.id, username: 'Fake Kimaki', bot: true } }
  return route === `/channels/${id}/messages/${message.id}` ? { ...message, components: [{ type: 1, components: [{ type: 2, custom_id: customId }] }] } : [message]
} }
const client = {
  integration: { list: async () => ({ data: [] }) }, agent: { list: async () => ({ data: [] }) },
  command: { list: async () => ({ data: [{ name: 'review' }, { name: 'docs:find', description: 'MCP documentation prompt' }, { name: 'models' }] }) }, skill: { list: async () => ({ data: [{ id: 'research', description: 'Test skill' }, { id: 'kimaki-debug', description: 'Bundled skill' }] }) },
  model: { list: async () => ({ data: [{ providerID: 'test', id: 'model', name: 'Synthetic model', enabled: true, variants: [{ id: 'medium' }, { id: 'high' }] }, { providerID: 'test', id: 'disabled', name: 'Disabled model', enabled: false, variants: [] }] }) },
  session: {
    get: async () => ({ location: { directory: '/synthetic' }, model: currentModel, metadata: { kimaki: { dataDir: scratch, lockPort: 29988 } } }),
    switchModel: async value => { modelChanges.push(value); currentModel = value.model },
    interrupt: async value => { interrupted.push(value) },
    prompt: async value => { received.push(value) }, command: async value => { received.push(value) },
  },
}
const view = { ...emptyView({ sessionId, channelId: id, directory: '/synthetic', isNew: false }), agentUi }
const bridge = attachThreadDeckBridge({ discord, store: { getState: () => ({ roots: { [id]: sessionId }, threads: { [id]: view } }) }, dataDir: scratch, lockPort: 29988,
  features: { withSleepLock: async () => [], waitForPlugin: async () => {} },
  opencode: { connected: true, endpoint: { client } }, eventLoop: { dispatch: (thread, event) => {
    if (event.type === 'kimaki.agent-ui-dismiss') { dismissals.push({ thread, ...event }); agentUi.length = 0 }
  } },
  db: { query: { channel_directories: { findFirst: async ({ where }) => where.channel_id === id ? { channel_id: id, directory: '/synthetic' } : null }, bot_tokens: { findFirst: async () => ({ bot_mode: 'self_hosted', token: 'fake', app_id: discord.user.id, api_keys: { openai_api_key: 'sk-synthetic-test', gemini_api_key: null } }) } } },
  token: 'fake', opencodeDbFile: path.join(scratch, 'missing-credentials.db'), transcriptionBaseUrls: { openai: providerUrl, chatgpt: providerUrl, gemini: providerUrl },
})
const call = async (route, input = {}) => {
  const result = await bridge.handle(route, input, new AbortController().signal)
  assert.equal(result.data.ok, true, JSON.stringify(result.data))
  return result.data.value
}
async function submit(input) {
  const requestId = randomUUID()
  await call('submit', { requestId, threadId: id, delivery: 'send', ...input })
  const deadline = Date.now() + 3000
  for (;;) {
    const receipt = await call('operation', { id: requestId })
    if (receipt.state === 'submitted') return { requestId, receipt }
    assert.ok(!['unknown', 'failed'].includes(receipt.state), JSON.stringify(receipt))
    assert.ok(Date.now() < deadline, 'Synthetic operation timed out')
    await new Promise(resolve => setTimeout(resolve, 10))
  }
}
try {
  assert.equal((await call('info')).protocol, 1)
  assert.equal((await call('info')).ready, true)
  assert.ok((await call('info')).capabilities.includes('agent-buttons'))
  const profileId = '100000000000000021'
  assert.deepEqual(await call('profile', { userId: profileId }), { profile: { id: profileId, username: 'synthetic-user', displayName: 'Synthetic User', avatarUrl: `https://cdn.discordapp.com/avatars/${profileId}/${'a'.repeat(32)}.png?size=128` } })
  assert.deepEqual(profileRequests, [`/users/${profileId}`])
  profileName = 'Updated Name'
  assert.equal((await call('profile', { userId: profileId })).profile.displayName, profileName)
  assert.deepEqual(profileRequests, [`/users/${profileId}`, `/users/${profileId}`])
  const botProfile = await bridge.handle('profile', { userId: discord.user.id }, new AbortController().signal)
  assert.equal(botProfile.data.ok, false)
  assert.match(botProfile.data.error.message, /not a bot account/)
  profileFailure = { code: 10013 }
  const missingProfile = await bridge.handle('profile', { userId: profileId }, new AbortController().signal)
  assert.equal(missingProfile.data.error.code, 'invalid')
  assert.match(missingProfile.data.error.message, /could not find that user/)
  profileFailure = new Error('Synthetic Discord outage')
  const unavailableProfile = await bridge.handle('profile', { userId: profileId }, new AbortController().signal)
  assert.equal(unavailableProfile.data.error.code, 'unavailable')
  assert.match(unavailableProfile.data.error.message, /Check the Kimaki connection/)
  profileFailure = null
  guildScopedProfiles = true
  assert.equal((await call('profile', { userId: profileId })).profile.displayName, profileName)
  assert.equal(profileRequests.at(-1), `/guilds/${profileGuild.id}/members/${profileId}`)
  profileName = 'Refreshed gateway profile'
  assert.equal((await call('profile', { userId: profileId })).profile.displayName, profileName)
  profileFailure = { status: 404, code: 10007 }
  const missingMember = await bridge.handle('profile', { userId: profileId }, new AbortController().signal)
  assert.equal(missingMember.data.error.code, 'invalid')
  assert.match(missingMember.data.error.message, /server connected to Kimaki/)
  profileFailure = null
  assert.equal((await bridge.handle('profile', { userId: discord.user.id }, new AbortController().signal)).data.error.code, 'invalid')
  guildScopedProfiles = false
  const catalog = await call('catalog', { threadId: id })
  assert.ok(catalog.entries.some(entry => entry.kind === 'control' && entry.name === 'models'))
  assert.ok(catalog.entries.some(entry => entry.kind === 'command' && entry.name === 'docs:find'))
  assert.ok(catalog.entries.some(entry => entry.kind === 'skill' && entry.name === 'kimaki-debug'))
  const projectCatalog = await call('project-catalog', { projectId: id })
  assert.ok(projectCatalog.entries.some(entry => entry.name === 'research'))
  assert.ok(!projectCatalog.entries.some(entry => entry.kind === 'control'))
  const projectModels = await call('project-models', { projectId: id })
  assert.deepEqual(projectModels.models.map(model => model.id), ['model'])
  assert.equal(projectModels.current, null)
  const disabled = await bridge.handle('submit', { requestId: randomUUID(), projectId: id, text: 'Do not start', delivery: 'send', initialModel: { providerID: 'test', id: 'disabled' } }, new AbortController().signal)
  assert.equal(disabled.data.error.code, 'model_unavailable')
  const snapshot = await call('snapshot', { threadId: id })
  assert.equal(snapshot.messages[0].content, 'Published Discord payload')
  discord.emit('raw', { t: 'MESSAGE_UPDATE', d: { id: snapshot.messages[0].id, channel_id: id, content: 'Gateway edit' } })
  assert.equal((await call('changes', { threadId: id, cursor: snapshot.cursor })).changes[0].message.content, 'Gateway edit')
  const skill = await submit({ kind: 'skill', name: 'research', text: 'Inspect primary sources' })
  assert.deepEqual(received.at(-1).skills, [{ id: 'research' }])
  assert.equal(received.at(-1).text, 'Inspect primary sources')
  assert.equal(received.at(-1).id, `msg_discord_${skill.receipt.messageIds[0]}`)
  assert.ok(sent[0].content.includes('ThreadDeck · local operator'))
  assert.ok(sent[0].content.includes('/research-skill'))
  assert.deepEqual(sent[0].allowedMentions, { parse: [] })
  const count = sent.length
  await call('submit', { requestId: skill.requestId, threadId: id, delivery: 'send', kind: 'skill', name: 'research', text: 'Inspect primary sources' })
  assert.equal(sent.length, count)
  const interrupts = interrupted.length
  await submit({ text: 'Run this later', delivery: 'queue' })
  assert.equal(received.at(-1).delivery, 'queue'); assert.equal(interrupted.length, interrupts)
  await submit({ text: '/docs:find react "server components"', delivery: 'queue' })
  assert.equal(received.at(-1).name, 'docs:find')
  assert.equal(received.at(-1).text, 'react "server components"')
  await submit({ text: '/command models args' })
  assert.equal(received.at(-1).name, 'models')
  const promptsBeforeModel = received.length, interruptsBeforeModel = interrupted.length
  assert.equal((await call('models', { threadId: id })).models.length, 1)
  const changed = await submit({ kind: 'control', name: 'models', text: 'test/model high' })
  assert.deepEqual(modelChanges.at(-1), { sessionID: sessionId, model: { providerID: 'test', id: 'model', variant: 'high' } })
  await call('submit', { requestId: changed.requestId, threadId: id, delivery: 'send', kind: 'control', name: 'models', text: 'test/model high' })
  assert.equal(modelChanges.length, 1)
  await submit({ text: '/effort medium' })
  assert.equal(currentModel.variant, 'medium')
  assert.equal(received.length, promptsBeforeModel)
  assert.equal(interrupted.length, interruptsBeforeModel)
  for (const input of [{ kind: 'control', name: 'models', text: 'test/disabled' }, { text: '/effort impossible' }, { text: '/thinking high', delivery: 'queue' }, { kind: 'skill', name: 'research', text: 'queued', delivery: 'queue' }, { text: '/unknown-command' }]) {
    const before = sent.length
    const rejected = await bridge.handle('submit', { requestId: randomUUID(), threadId: id, delivery: 'send', ...input }, new AbortController().signal)
    assert.equal(rejected.data.ok, false)
    assert.equal(rejected.data.error.code, 'invalid')
    assert.equal(sent.length, before)
  }
  const uploadId = randomUUID()
  await mkdir(path.join(scratch, 'uploads'))
  await writeFile(path.join(scratch, 'uploads', `${uploadId}.file.png`), 'synthetic image bytes')
  await writeFile(path.join(scratch, 'uploads', `${uploadId}.json`), JSON.stringify({ name: 'screenshot.png', path: `${uploadId}.file.png` }))
  await submit({ text: 'Inspect this screenshot', files: [{ id: uploadId, name: 'screenshot.png' }] })
  assert.ok(received.at(-1).files[0].uri.endsWith('.png'))
  assert.equal(received.at(-1).files[0].name, 'screenshot.png')
  assert.ok((await call('info')).capabilities.includes('audio-prompt'))
  const audioId = randomUUID()
  await writeFile(path.join(scratch, 'uploads', `${audioId}.file.wav`), 'synthetic wav bytes')
  await writeFile(path.join(scratch, 'uploads', `${audioId}.json`), JSON.stringify({ name: 'voice.wav', path: `${audioId}.file.wav` }))
  const beforeAudio = sent.length, beforeInterrupt = interrupted.length
  const audio = await submit({ text: '', delivery: 'queue', files: [{ id: audioId, name: 'voice.wav', audioPrompt: true }] })
  assert.equal(transcriptionRequests, 1)
  assert.equal(sent.length, beforeAudio + 2)
  assert.equal(sent[beforeAudio].files[0].name, 'voice.wav')
  assert.ok(sent.at(-1).content.includes('**Transcription**'))
  assert.equal(sent.at(-1).reply.messageReference, audio.receipt.messageIds[0])
  assert.equal(received.at(-1).text, '/review this spoken task as text')
  assert.equal(received.at(-1).delivery, 'queue')
  assert.equal(interrupted.length, beforeInterrupt)
  assert.equal(received.at(-1).files?.length || 0, 0)
  await call('submit', { requestId: audio.requestId, threadId: id, text: '', delivery: 'queue', files: [{ id: audioId, name: 'voice.wav', audioPrompt: true }] })
  assert.equal(transcriptionRequests, 1)
  // Kimaki's native M4A path also discovers the exact same packaged executable,
  // even though its prism-media dependency lives in the isolated fork.
  const prism = createRequire(pathToFileURL(manifest.cli))('prism-media')
  assert.equal(prism.FFmpeg.getInfo().command, ffmpegPath)
  const m4aId = randomUUID(), m4aPath = path.join(scratch, 'uploads', `${m4aId}.file.m4a`)
  await promisify(execFile)(ffmpegPath, ['-nostdin', '-hide_banner', '-loglevel', 'error', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=0.2', '-c:a', 'aac', m4aPath], { timeout: 10_000 })
  await writeFile(path.join(scratch, 'uploads', `${m4aId}.json`), JSON.stringify({ name: 'voice.m4a', path: `${m4aId}.file.m4a` }))
  await submit({ text: '', delivery: 'queue', files: [{ id: m4aId, name: 'voice.m4a', audioPrompt: true }] })
  assert.equal(transcriptionRequests, 2)
  const choice = { threadId: id, messageId: '100000000000000002', customId }
  const beforeChoice = received.length
  assert.deepEqual(await call('action', choice), { submitted: true })
  assert.deepEqual(dismissals, [{ thread: id, type: 'kimaki.agent-ui-dismiss', id: buttonId, result: 'clicked "Adaptive shimmer"' }])
  assert.equal(received.at(-1).text, 'User clicked: Adaptive shimmer')
  assert.equal((await bridge.handle('action', choice, new AbortController().signal)).data.error.code, 'expired')
  assert.equal(received.length, beforeChoice + 1)
  console.log('Prepared fork smoke passed: published history, Gateway edits, typed skills, canonical echo, idempotency, native queue and media file extension.')
  console.log('Packaged FFmpeg verified: native Kimaki M4A converts to WAV without requiring system ffmpeg.')
  console.log('Slash controls verified: full project catalog, bundled skills, MCP prompts, collision routing, enabled models, variant switching, deduplication and validation without prompting or interrupting the agent.')
  console.log('Only fake transports were used. Running Kimaki and OpenCode were untouched.')
  console.log('Discord profiles verified with the real discord.js UserManager: refresh bypasses cache, bot accounts are rejected, and lookup failures have actionable errors.')
} finally {
  await bridge.stop()
  await profileClient.destroy()
  provider.closeAllConnections()
  await new Promise(resolve => provider.close(resolve))
  if (originalData === undefined) delete process.env.THREADDECK_DATA_DIR; else process.env.THREADDECK_DATA_DIR = originalData
  await rm(scratch, { recursive: true, force: true })
}
