// Copied into the isolated Kimaki fork, next to its own compiled modules.
import { createHash } from 'node:crypto'
import { lstat, readFile, chmod } from 'node:fs/promises'
import path from 'node:path'
import { homedir } from 'node:os'
import { pathToFileURL } from 'node:url'
import { ChatError, createClientBridge, createAgentActions, invocation, modelControls, parseInvocation } from './threaddeck-core.js'
import { sessionDirectory, oc } from './bot.js'
import { switchModel } from './commands/preference-commands.js'
import { runInSession, abort, send } from './prompt.js'
import { startSession } from './sessions.js'
import { readCatalog } from './slash-commands.js'
import { SKIPPED_COMMANDS } from './commands/thread-commands.js'
import { markdownPayloads } from './markdown/components.js'
import { SILENT_MESSAGE_FLAGS } from './format-parts.js'
import { primaryAgents } from './sessions.js'
import { transcribe, voiceMediaType } from './voice.js'
import { preparePromptAudio, supportedAudioName } from './threaddeck-audio.js'
import { scheduleAdapter } from './threaddeck-schedules.js'

function result(value) { if (value instanceof Error) throw value; return value }
export function attachThreadDeckBridge(bot) {
  const memberId = process.env.THREADDECK_DISCORD_USER_ID
  if (memberId && !/^\d{17,20}$/.test(memberId)) throw new Error('THREADDECK_DISCORD_USER_ID must be a Discord user ID')
  const uploads = path.join(process.env.THREADDECK_DATA_DIR || path.join(homedir(), '.local/share/threaddeck'), 'uploads')
  const linked = id => Boolean(bot.store.getState().roots[id])
  async function thread(id) {
    if (!linked(id)) throw new Error('Unlinked thread')
    const channel = await bot.discord.channels.fetch(id)
    if (!channel?.isThread() || !channel.isSendable()) throw new Error('Thread unavailable')
    return channel
  }
  async function files(input) {
    return Promise.all(input.files.map(async file => {
      if (!/^[a-f0-9-]{36}$/.test(file.id)) throw new Error('Invalid upload')
      const metadata = JSON.parse(await readFile(path.join(uploads, `${file.id}.json`), 'utf8'))
      const relative = metadata.path || `${file.id}.bin`
      if (relative !== `${file.id}.bin` && !new RegExp(`^${file.id}\\.file\\.[a-z0-9]{1,12}$`, 'i').test(relative)) throw new Error('Invalid upload path')
      const filename = path.join(uploads, relative)
      const stat = await lstat(filename)
      if (!stat.isFile() || stat.isSymbolicLink() || stat.size > 10 * 1024 * 1024 || metadata.name !== file.name) throw new Error('Invalid upload')
      return { path: filename, name: metadata.name, uri: pathToFileURL(filename).href, audioPrompt: file.audioPrompt }
    }))
  }
  async function projectDirectory(projectId) {
    const project = await bot.db.query.channel_directories.findFirst({ where: { channel_id: projectId } })
    if (!project) throw new ChatError('invalid', 'Project is not registered locally')
    return project.directory
  }
  async function directoryCatalog(directory, controls = false) {
    const entries = result(await readCatalog(bot, directory))
    // readCatalog waits for plugin activation but intentionally hides Kimaki's
    // bundled skills for Discord registration. The desktop has no such limit.
    const skills = result(await oc(bot, 'skill.list', client => client.skill.list({ location: { directory } })))
    return { entries: [
      ...(controls ? modelControls : []),
      ...entries.commands.filter(c => !SKIPPED_COMMANDS.has(c.name)).map(c => ({ kind: 'command', name: c.name, description: c.description })),
      ...skills.data.map(s => ({ kind: 'skill', name: s.id, description: s.description })),
    ] }
  }
  async function catalog(threadId) {
    const directory = result(await sessionDirectory(bot, bot.store.getState().roots[threadId]))
    return directoryCatalog(directory, true)
  }
  async function enabledModels(directory) {
    result(await readCatalog(bot, directory))
    const available = await oc(bot, 'model.list', client => client.model.list({ location: { directory } }))
    return result(available).data.filter(model => model.enabled).map(model => ({ providerID: model.providerID, id: model.id, name: model.name, variants: model.variants.map(variant => variant.id) }))
  }
  async function models(threadId) {
    const sessionId = bot.store.getState().roots[threadId]
    const directory = result(await sessionDirectory(bot, sessionId))
    const [available, session] = await Promise.all([
      enabledModels(directory),
      oc(bot, 'session.get', client => client.session.get({ sessionID: sessionId })),
    ])
    return { current: result(session).model || null, models: available }
  }
  async function modelRoute(input, threadId) {
    if (!threadId || input.files.length || input.delivery === 'queue') throw new ChatError('invalid', 'Model controls require an existing conversation, Send now, and no attachments')
    const available = await models(threadId)
    const args = input.text.trim().split(/\s+/).filter(Boolean)
    const selecting = input.name === 'models' || input.name === 'model'
    const model = selecting ? available.models.find(model => `${model.providerID}/${model.id}` === args[0]) : available.models.find(model => model.providerID === available.current?.providerID && model.id === available.current?.id)
    const variant = selecting ? args[1] : args[0]
    if (!model || !selecting && !variant || args.length > (selecting ? 2 : 1) || variant && variant !== 'default' && !model.variants.includes(variant)) throw new ChatError('invalid', 'Choose an available model and variant from the picker')
    return { kind: 'model', model: { providerID: model.providerID, id: model.id, ...(variant && variant !== 'default' && { variant }) } }
  }
  async function route(input, threadId, directory) {
    let kind = input.kind, name = input.name, text = input.text
    if (kind === 'prompt' && !text.trimStart().startsWith('/')) return { kind: input.delivery === 'queue' ? 'queue' : 'steer', text }
    const entries = (threadId ? await catalog(threadId) : await directoryCatalog(directory)).entries
    if (kind === 'prompt' && text.trimStart().startsWith('/')) {
      const invocation = parseInvocation(text, entries)
      if (!invocation) throw new ChatError('invalid', 'Command or skill is unavailable in this project')
      kind = invocation.kind; name = invocation.name; text = invocation.arguments
    }
    if (kind === 'prompt') return { kind: input.delivery === 'queue' ? 'queue' : 'steer', text }
    if (!entries.some(e => e.kind === kind && e.name === name)) throw new ChatError('invalid', 'Command or skill is unavailable in this project')
    if (kind === 'control') return modelRoute({ ...input, name, text }, threadId)
    if (kind === 'skill') {
      if (input.delivery === 'queue') throw new ChatError('invalid', 'Kimaki skill actions cannot be queued; choose Send now')
      return { kind: 'skill', id: name, arguments: text }
    }
    return { kind: 'command', name, arguments: text, queue: input.delivery === 'queue' }
  }
  const actor = () => ({ id: bot.discord.user.id, username: 'ThreadDeck local operator' })
  const bridge = createClientBridge({
    action: createAgentActions({
      async message(threadId, messageId) { await thread(threadId); return bot.discord.rest.get(`/channels/${threadId}/messages/${messageId}`) },
      botId: () => bot.discord.user.id,
      session: threadId => bot.store.getState().roots[threadId],
      prompts: threadId => bot.store.getState().threads[threadId]?.agentUi || [],
      dismiss(threadId, id, label) { bot.eventLoop.dispatch(threadId, { type: 'kimaki.agent-ui-dismiss', id, result: `clicked "${label}"` }) },
      async send(threadId, text) { result(await send(bot, { threadId, prompt: text, ...(memberId && { user: [memberId] }) })) },
    }),
    schedules: scheduleAdapter(bot),
    async profile(userId = memberId) {
      if (!userId) return { profile: null }
      let user
      try { user = await bot.discord.users.fetch(userId, { force: true }) }
      catch (error) {
        if (error?.code === 10013) throw new ChatError('invalid', 'Discord could not find that user. Copy your personal User ID, not a message or server ID.')
        if (error?.status !== 403) throw new ChatError('unavailable', 'Could not load your Discord profile. Check the Kimaki connection and try again.')
        // Shared Kimaki gateways reject global /users/:id lookups. Stay inside
        // their authorized guild scope rather than bypassing the gateway.
        for (const guild of bot.discord.guilds.cache.values()) {
          try { user = (await guild.members.fetch({ user: userId, force: true })).user; break }
          catch (memberError) {
            if (memberError?.code === 10007 || memberError?.code === 10013 || memberError?.status === 403 || memberError?.status === 404) continue
            throw new ChatError('unavailable', 'Could not load your server profile. Check the Kimaki connection and try again.')
          }
        }
        if (!user) throw new ChatError('invalid', 'That user was not found in a server connected to Kimaki. Check your personal User ID and make sure your account is in the same server as the bot.')
      }
      if (user.bot) throw new ChatError('invalid', 'Choose your Discord user, not a bot account')
      return { profile: { id: user.id, username: user.username, displayName: user.globalName || user.username, avatarUrl: user.displayAvatarURL({ extension: 'png', size: 128 }) } }
    },
    ready: () => bot.discord.isReady() && bot.opencode.connected,
    linked,
    async pendingThreads() {
      const state = bot.store.getState()
      return Object.entries(state.threads).filter(([threadId, thread]) => thread.agentUi?.some(prompt => prompt.sessionId === state.roots[threadId])).map(([threadId]) => threadId)
    },
    async threads() { return { threads: Object.entries(bot.store.getState().roots).map(([threadId, sessionId]) => ({ threadId, sessionId })) } },
    async history(threadId, before) {
      await thread(threadId)
      return bot.discord.rest.get(`/channels/${threadId}/messages`, { query: new URLSearchParams({ limit: '50', ...(before && { before }) }) })
    },
    async validate(input) {
      try { await files(input) } catch { throw new ChatError('invalid', 'An attached file is unavailable. Remove it and attach it again.') }
      if (input.files.some(file => file.audioPrompt && !supportedAudioName(file.name))) throw new ChatError('invalid', 'Unsupported audio prompt format')
      if (input.threadId) { await thread(input.threadId); await route(input, input.threadId) }
      else {
        const directory = await projectDirectory(input.projectId)
        await route(input, null, directory)
      }
    },
    async create(input) {
      const project = await bot.db.query.channel_directories.findFirst({ where: { channel_id: input.projectId } })
      const created = result(await startSession(bot, { channelId: project.channel_id, directory: project.directory,
        route: { kind: 'steer', text: input.kind === 'prompt' ? input.text : `/${input.name}${input.kind === 'skill' ? '-skill' : ''} ${input.text}` }, author: actor(), messageId: input.requestId,
        startMessageId: null, showInput: false, run: false, threaddeckSetup: true }))
      if (memberId) await (await thread(created.threadId)).members.add(memberId).catch(() => {})
      return created
    },
    async publish(input, threadId, progress) {
      const channel = await thread(threadId)
      if (channel.archived) await channel.setArchived(false)
      const staged = await Promise.all((await files(input)).map(async file => {
        if (!file.audioPrompt) return file
        try { return await preparePromptAudio(file) } catch (error) { throw new ChatError('audio_conversion', error.message) }
      }))
      const prefix = input.kind === 'prompt' ? '' : invocation({ kind: input.kind, name: input.name }, input.kind === 'command' ? (await catalog(threadId)).entries : [])
      const shown = input.kind === 'prompt' ? input.text : `${prefix}${input.text ? ` ${input.text}` : ''}`
      const payloads = markdownPayloads(`**ThreadDeck · local operator${input.delivery === 'queue' ? ' · queued' : ''}**\n\n${shown}`)
      for (const [index, payload] of payloads.entries()) {
        const nonce = createHash('sha256').update(`${input.requestId}:${index}`).digest('hex').slice(0, 24)
        const sent = await channel.send({ ...payload, flags: (payload.flags || 0) | SILENT_MESSAGE_FLAGS,
          files: index === 0 ? staged.map(f => ({ attachment: f.path, name: f.name })) : [], allowedMentions: { parse: [] }, nonce, enforceNonce: true })
        progress(sent.id)
      }
    },
    async transcribe(input, threadId, messageId, progress) {
      const channel = await thread(threadId), sessionId = bot.store.getState().roots[threadId]
      const directory = result(await sessionDirectory(bot, sessionId))
      const agents = result(await primaryAgents(bot, directory))
      const file = await preparePromptAudio((await files(input)).find(file => file.audioPrompt))
      const transcription = await transcribe({ db: bot.db, token: bot.token, opencodeDbFile: bot.opencodeDbFile,
        baseUrls: bot.transcriptionBaseUrls, audio: await readFile(file.path), mediaType: voiceMediaType({ name: file.name, contentType: null }),
        directory, agents: agents.map(agent => ({ name: agent.id, description: agent.description ?? '' })), inSession: true })
      // Do not expose provider bodies/credentials. The posted recording remains recoverable.
      if (transcription instanceof Error) throw new ChatError('transcription_failed', 'Kimaki could not transcribe the audio. Check its transcription provider configuration and logs.')
      const text = [input.text.trim(), transcription.transcription].filter(Boolean).join('\n\n')
      const payloads = markdownPayloads(`**ThreadDeck · local operator${input.delivery === 'queue' ? ' · queued' : ''}**\n\n**Transcription**\n\n${text}`)
      for (const [index, payload] of payloads.entries()) {
        const sent = await channel.send({ ...payload, flags: (payload.flags || 0) | SILENT_MESSAGE_FLAGS,
          ...(index === 0 && { reply: { messageReference: messageId, failIfNotExists: false } }), allowedMentions: { parse: [], repliedUser: false },
          nonce: createHash('sha256').update(`${input.requestId}:transcription:${index}`).digest('hex').slice(0, 24), enforceNonce: true })
        progress(sent.id)
      }
      // The explicit Send/Queue control wins over inferred spoken routing. The audio
      // is already published; only its transcript and reference files reach the model.
      return { ...input, text, transcribedAudio: true, files: input.files.filter(file => !file.audioPrompt) }
    },
    async dispatch(input, threadId, messageId) {
      const channel = await thread(threadId), sessionId = bot.store.getState().roots[threadId]
      const directory = result(await sessionDirectory(bot, sessionId))
      const resolved = input.transcribedAudio ? { kind: input.delivery === 'queue' ? 'queue' : 'steer', text: input.text } : await route(input, threadId)
      if (resolved.kind === 'model') {
        result(await switchModel(bot, { sessionId, model: resolved.model }))
        return
      }
      result(await runInSession(bot, { sessionId, threadId, threadName: channel.name, directory,
        route: resolved, author: actor(), messageId, files: (await files(input)).map(f => ({ uri: f.uri, name: f.name })) }))
    },
    catalog,
    projectCatalog: async projectId => directoryCatalog(await projectDirectory(projectId)),
    initialModels: {
      list: async projectId => enabledModels(await projectDirectory(projectId)),
      async apply(sessionId, model) { result(await switchModel(bot, { sessionId, model })) },
    },
    models,
    async voiceResult(threadId, messageId) {
      const sessionID = bot.store.getState().roots[threadId]
      const page = result(await oc(bot, 'message.list', client => client.message.list({ sessionID, order: 'desc', limit: 100 })))
      const timeline = page.data.slice().reverse()
      const index = timeline.findIndex(m => m.type === 'user' && m.id === `msg_discord_${messageId}`)
      if (index < 0) return { state: 'submitted' }
      // Don't attribute a later user's answer to this prompt or infer success
      // from a quiet session, a tool step or a Discord acknowledgement.
      for (const message of timeline.slice(index + 1)) {
        if (message.type === 'user') return { state: 'unknown' }
        if (message.type !== 'assistant') continue
        if (message.error) return { state: 'failed' }
        if (message.time.completed && message.finish === 'stop') {
          const answer = message.content.filter(p => p.type === 'text').map(p => p.text).join(' ').trim()
          return { state: 'completed', summary: answer.slice(0, 320) }
        }
      }
      return { state: 'running' }
    },
    async subscription(input, threadId) {
      // A provider name or a cached OAuth token alone is not proof of the
      // effective route. Inspect the resolved provider in this exact project.
      const sessionID = threadId && bot.store.getState().roots[threadId]
      if (threadId && !sessionID) return false
      const directory = sessionID ? result(await sessionDirectory(bot, sessionID)) : await projectDirectory(input.projectId)
      const location = { directory }
      const provider = result(await oc(bot, 'provider.get', client => client.provider.get({ providerID: 'openai', location }))).data
      const integration = result(await oc(bot, 'integration.get', client => client.integration.get({ integrationID: 'openai', location }))).data
      if (provider?.id !== 'openai' || provider.integrationID !== 'openai' || provider.package !== '@opencode/ai/providers/openai' ||
          provider.settings?.baseURL !== 'https://chatgpt.com/backend-api/codex' || !provider.headers?.['chatgpt-account-id'] ||
          integration?.connections?.length !== 1 || integration.connections[0].method !== 'oauth') return false
      if (!sessionID) return true
      const session = result(await oc(bot, 'session.get', client => client.session.get({ sessionID })))
      return session.model?.providerID === 'openai' && bot.store.getState().roots[threadId] === sessionID
    },
    async abort(threadId) { result(await abort(bot, { threadId })) },
    async file(input) {
      const channel = await thread(input.threadId)
      if (!/^\d{17,20}$/.test(String(input.messageId)) || !/^\d{17,20}$/.test(String(input.attachmentId))) throw new Error('Invalid attachment')
      const message = await bot.discord.rest.get(`/channels/${channel.id}/messages/${input.messageId}`)
      const attachment = message.attachments?.find(a => a.id === input.attachmentId)
      if (!attachment || attachment.size > 10 * 1024 * 1024) throw new Error('Attachment unavailable or larger than 10 MiB')
      const url = new URL(attachment.url)
      if (url.protocol !== 'https:' || !['cdn.discordapp.com', 'media.discordapp.net'].includes(url.hostname) || url.username || url.password || (url.port && url.port !== '443')) throw new Error('Unsafe attachment URL')
      const response = await fetch(url, { redirect: 'error', signal: AbortSignal.timeout(20_000) })
      if (!response.ok || !response.body) throw new Error('Download unavailable')
      const buffers = []; let size = 0
      for await (const chunk of response.body) { size += chunk.length; if (size > 10 * 1024 * 1024) { await response.body.cancel().catch(() => {}); throw new Error('Attachment too large') } buffers.push(Buffer.from(chunk)) }
      return { name: attachment.filename, type: attachment.content_type || 'application/octet-stream', data: Buffer.concat(buffers).toString('base64') }
    },
  }, path.join(bot.dataDir, 'threaddeck-operations.sqlite'))
  void chmod(path.join(bot.dataDir, 'threaddeck-operations.sqlite'), 0o600).catch(() => {})
  const raw = packet => { if (packet.t?.startsWith('MESSAGE_')) bridge.ingest(packet.t, packet.d) }
  const disconnect = () => bridge.connection(false), reconnect = () => bridge.connection(true)
  bot.discord.on('raw', raw); bot.discord.on('shardDisconnect', disconnect); bot.discord.on('shardReady', reconnect); bot.discord.on('shardResume', reconnect)
  return { handle: bridge.handle, async stop() {
    bot.discord.off('raw', raw); bot.discord.off('shardDisconnect', disconnect); bot.discord.off('shardReady', reconnect); bot.discord.off('shardResume', reconnect)
    await bridge.stop()
  } }
}
