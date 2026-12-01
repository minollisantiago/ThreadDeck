# Reusing Kimaki's subscription-backed voice call

Investigated 2026-11-25. **Research only: no implementation, live call, provider
request, credential-store read, bot restart, or private-protocol probing.**

## 1. Decision

**Reuse the existing Kimaki call in Discord; keep ThreadDeck as the coding-agent
workspace.** Opening the channel externally and joining as the human user is the
realistic minimum experiment. It uses Kimaki's existing subscription authentication
rather than introducing separately billed OpenAI Realtime usage.

This supersedes the **recommendation**, not the historical observations, in
[the earlier implementation proposal](live-voice-implementation-proposal.md).
An independent Realtime call does not meet this investigation's subscription-reuse
goal and is not the preferred solution.

| Requested path | Finding | Support boundary |
| --- | --- | --- |
| Open/join the existing Discord call from ThreadDeck | **Yes: open the voice-channel link externally, then the human joins in Discord.** | ThreadDeck already supports external Discord channel links. Opening a link is not proof of joining; Discord owns authentication, microphone, mute and disconnect. No current ThreadDeck automatic user-join control was found. |
| Embed the same audio session in ThreadDeck | **No existing supported bridge found.** | Kimaki owns both the Discord connection and server-side provider peer. No browser media offer/answer, participant-join endpoint, audio stream, call-status/control API or exported call handle is exposed. A new Kimaki-side media adapter would be engineering work, not an existing embedding feature. |
| Launch Kimaki/Discord externally while ThreadDeck controls coding-agent handoff | **Yes for the split workflow; partial/manual coupling today.** | Existing ThreadDeck submission/queue/abort/history work for linked coding threads. Voice context, coding-thread context and call lifetime remain separate. Automatic draft transfer, target selection and result-to-speech are not current bridge capabilities. |

“Supported” here distinguishes documented Kimaki/Discord workflows from an OpenAI
public API guarantee: Kimaki documents subscription calls, but its inspected
provider transport is private. A working Kimaki feature is not, by itself,
permission or an entitlement for arbitrary third-party reuse.

## 2. Precisely what was inspected locally

The `kimaki` launcher at `/home/santiago/.kimaki/bin/kimaki` selects:

`/home/santiago/.local/share/threaddeck/kimaki/fork-1.4.0-878688ea423898ea/dist/cli.js`

This is the **launcher-selected installation**, not proof of the running process's
version or the account's current entitlement. Source references below use `K` for
that fork. Its `src/live-call.ts`, `src/voice-call.ts` and `src/voice-agent.ts` are
byte-identical (SHA-256 comparison) to the isolated Kimaki 1.4.0 baseline under
`/home/santiago/.local/share/threaddeck/kimaki/base/node_modules/kimaki`.

The registered local Kimaki project directory contains no checked-out implementation;
the installed package's shipped source is the useful local evidence. The ThreadDeck
fork preparer pins `1.4.0` (`scripts/prepare-kimaki-fork.mjs:15–23`).

Public source counterparts: [live-call.ts][live], [voice-call.ts][call],
[voice-agent.ts][agent], [voice.ts][voice], [lock-routes.ts][routes]. Those
version-pinned package URLs are source evidence, not public service contracts.

## 3. Voice lifecycle, authentication and media

```text
Human Discord client                  Kimaki bot on this machine
  join configured voice channel ------> authorized-user voice-state event
  microphone -- Discord Opus ---------> decode + mix authorized speakers
                                           |
                                           v
                                server-side provider WebRTC peer
                                existing ChatGPT/Codex OAuth login
                                           |
  speaker <--- Discord Opus <---------- generated provider audio

  voice-channel text chat <----------- completed speech transcripts + tool lines
                                           |
                                           v
                                separate subscription-backed tool agent
                                           |
                                      kimaki send
                                           v
ThreadDeck <--- existing bridge ------ linked coding thread / OpenCode session
```

- **Start:** the machine has a voice channel per guild. An authorized human joins;
  Kimaki joins and starts a provider call. One active call per bot/guild, not one
  call per ThreadDeck thread (`K/src/project.ts:168–199`,
  `K/src/voice-call.ts:319–323,348–357,569–628,690–718`).
- **End:** last permitted participant leaves, assistant hangs up, bot leaves,
  provider connection closes, unrecovered Discord disconnect, or Kimaki stops.
  Teardown stops the tool agent, kills tracked shell process groups and closes
  media. Leaving the call is not a general cancellation contract for already
  delegated persistent coding sessions (`voice-call.ts:393–402,654–687,690–707,757–761`).
- **Provider auth:** Kimaki reads the existing OpenCode OpenAI OAuth credential;
  no public API key is used by this call path. It skips expired credentials and
  deliberately leaves rotating-token refresh to OpenCode. Reading this source did
  not involve opening the actual credential database
  (`voice.ts:502–524`, `voice-call.ts:114–133`).
- **Provider transport:** the source calls private ChatGPT Codex routes with a
  subscription credential, using a server-owned WebRTC connection and a separate
  event/control socket. The voice model is `gpt-live-1-codex`; the backend tool
  agent uses `gpt-6-luna`. These are observed implementation choices, not promised
  public model entitlements (`live-call.ts:1–12,23–33,114–208`,
  `voice-agent.ts:18–23,89–110`). No request recipes or copied auth headers are
  needed for the proposed experiment.
- **Discord audio:** authorized speakers' Opus is decoded to 48 kHz stereo PCM,
  mixed in 20 ms frames and sent through Kimaki's peer; generated Opus is played
  through Discord. Full duplex/barge-in is already part of this path. ThreadDeck
  does not own either media leg (`voice-call.ts:200–221,233–280,551–565,618–627`).
- **Authority:** the voice backend has a shell tool, posting and hangup tools, plus
  web search. It is not merely a passive transcriber or necessarily the same
  permission boundary as a ThreadDeck coding session
  (`voice-call.ts:423–548`, `voice-agent.ts:79–85`). Begin with a read-only task.

## 4. Transcript delivery and coding-agent handoff

Completed user/assistant turns are posted as actual Discord messages in the
**voice channel's text chat**, and added to the voice backend's in-memory context.
These are not automatically a new OpenCode session, the selected ThreadDeck
thread's history, or ChatGPT chat history (`live-call.ts:95–108`,
`voice-call.ts:393–408`, `voice-agent.ts:79–110,181–194`).

Speaker attribution uses the last authorized speaker while audio is mixed; it
is not reliable diarization of overlapping speakers (`voice-call.ts:304–305,553–561`).
No durable call-event archive or raw-audio recorder is visible in these modules.
That does not establish provider/Discord retention policy.

Kimaki's voice agent can start or prompt coding threads through `kimaki send`.
Its shell wrapper observes returned thread IDs and tracks which threads it
started/prompted. On completion:

- All matching-guild completions can inform the active call and post a link.
- An automatic spoken follow-up is triggered for call-tracked threads, unless a
  pending `--wait` will deliver the transcript separately.
- A thread submitted solely through ThreadDeck is **not automatically added** to
  that tracking set. Do not promise automatic read-aloud of every ThreadDeck result
  (`voice-call.ts:496–508,720–735`).

Current ThreadDeck bridge history/actions are restricted to linked roots that are
real Discord **threads** (`integrations/kimaki/adapter.mjs:26–31,127–133`). A voice
channel is not such a thread. Its transcript therefore cannot simply appear in the
current pane by passing the channel ID. `client.snapshot`/`client.changes` enforce
that same target gate (`bridge-core.ts:44–47,73–75,164–201`).

Text from an authorized human in Discord's voice-channel chat goes to the running
call; bot-authored messages are deliberately ignored there
(`K/src/ingress.ts:217–226`). Posting a ThreadDeck bot message would not be a safe
or effective substitute for a call-input API.

## 5. Existing control/media bridge: negative findings

These findings are bounded to the inspected installed version and checkout:

| Surface | Actually available | Not available |
| --- | --- | --- |
| Kimaki voice controller | In-process `register`, `runEnded`, `text`, `stop` | Exported per-call start/join/status/mute/participant controls; start/end are private closures (`voice-call.ts:569,676,742–763`) |
| Provider call wrapper | Internal `append` and `close`, callback-based PCM input/Opus output | Browser participant attachment, media ticket, exported provider call ID (`live-call.ts:48–52,175–177,234–248`) |
| Kimaki localhost command server | Authenticated JSON command request/response | Voice/call routes or media transport in `K/src/lock-routes.ts`; its existence is not a stable third-party media SDK |
| ThreadDeck downstream bridge | Coding-thread submit/queue/abort, messages, files, catalogs; recorded `audio-prompt` transcription | Active-call transport/control/transcripts (`bridge-core.ts:147–219`) |
| ThreadDeck external navigation | Existing channel HTTPS link; desktop tries installed Discord handler then browser | Guaranteed autojoin or two-way Discord voice RPC (`electron/discord.cjs:5–17`, `electron/policy.cjs:1–6`) |

An internal `startLiveCall(readFrame, onOpus, onEvent)` seam means an explicitly
maintained Kimaki fork could conceivably add a local browser media leg. **Inference,
not a supported feature:** it would need authentication, a real participant model,
PCM/Opus routing, mixing/echo/clock/backpressure handling, mute/hangup semantics,
reconnect behavior and a decision about whether browser presence keeps the call
alive after the last Discord human leaves. Keep the existing provider transport
owned by Kimaki rather than duplicating private provider access in ThreadDeck.
Provider permission/support still needs confirmation before shipping such reuse.

An event/control socket is not a second audio participant. Public OpenAI sideband
documentation cannot establish compatibility with this subscription call or grant
a browser another media connection. Likewise, embedding Discord's website in an
Electron view is not a supported voice SDK integration.

## 6. Official support, subscription terms and Discord integration limits

**Kimaki's documented experience:** its [voice-call guide][guide] explicitly says
both models run on the ChatGPT subscription, “with no API credits,” and API keys
are not used. It documents join/leave, interruptions, voice-channel transcripts and
coding-thread completion reporting. This supports trying the existing feature;
it is not an independently verified billing result or an OpenAI service guarantee.

**OpenAI account boundary:** [Codex authentication][codex-auth] distinguishes
ChatGPT subscription sign-in from usage-billed API keys. The [Plus help page][plus]
says API usage is separately billed, but also now permits eligible participating
tools to use the existing allowance with user approval. Connecting another tool
does not create another allowance, and does not permit credential sharing or
reselling access. Therefore neither “subscriptions can never fund third-party
tools” nor “subscription login unlocks every API” is accurate.

The current [Sign in with ChatGPT plan-usage flow][siwc] documents eligible Responses
requests for open-source/locally hosted apps, with separate handling for commercial
or remotely hosted products. Its [preview limitations][siwc-limits] explicitly
exclude audio/video input and transcription. It does **not** establish a supported
subscription voice entitlement. Newer upstream Kimaki at
[`6d1fe67225a14221d16a25da47c9daa49598be86`][upstream-auth] explicitly rejects
ChatGPT **token-sharing** credentials for calls, directing the user to Codex/ChatGPT
browser login. That newer auth guard is **not present in the local 1.4.0 code**;
do not conflate a supported plan-sharing token with the existing Codex OAuth login.

The [ChatGPT Voice FAQ][chatgpt-voice] describes ChatGPT's own voice product, not a
documented external media attachment to its conversations/history. The public
[GPT-Live API guide][public-live] does provide voice integration, but with project
API authentication and duration-based charges, plus separate backend/tool usage.
It is not evidence that ThreadDeck can attach to Kimaki's subscription call.

**Terms:** [OpenAI's terms][terms] prohibit account credential sharing and impose
restrictions including reverse engineering and circumvention. Eligible authorized
third-party use is not categorically forbidden; nor does working private-route
code prove that a distributable/multi-user voice product is authorized. Kimaki's
Discord role permission is not an OpenAI licensing grant. Exact account/workspace
terms and confirmation from OpenAI are needed before offering shared subscription
voice access. No account entitlement, rate limit, debit bucket, retention guarantee
or production permission was verified here. Keep this experiment with the account
owner; do not turn it into a service for other users.

**Discord has official controls, but not an established drop-in embed:**

- [Local Discord RPC][rpc] supports authorized native IPC and commands such as
  `SELECT_VOICE_CHANNEL`, `GET_SELECTED_VOICE_CHANNEL` and `SET_VOICE_SETTINGS`.
  Apps require approval or listed testers (up to 50 while developing). This is a
  potential future **join/mute/control** path, not absent functionality, but needs
  integration/eligibility work and controls the external Discord client. Deprecated
  WebSocket RPC is not a general browser solution. In this Windows/WSL deployment,
  native IPC belongs alongside the Windows Discord client, not automatically the
  Linux backend. Moving someone already in a call requires their approval.
- [Social SDK voice][social-voice] has real raw-audio callbacks, but the documented
  calls require an active SDK **lobby** and lobby membership. Supplying Kimaki's
  existing guild voice-channel ID is not a documented way to attach to that call.
  [Production communication access][social-access] has review, rate-limit and game
  integration requirements; eligibility for ThreadDeck is unconfirmed.
- [Discord Activities][activities] embed **your app inside Discord**, not Discord's
  voice client inside ThreadDeck. This could be a different deployment concept,
  not the requested external-media embed.
- [Self-bots are forbidden][selfbots]. Do not extract user tokens, automate private
  user protocols, or forge a human participant through the bot identity.

## 7. Minimum experiment: existing subscription call, zero implementation

1. **Use the existing environment.** In Discord locate this machine's Kimaki voice
   channel. If subscription sign-in is missing, the account owner uses Kimaki's
   documented `kimaki login openai` flow; do not copy tokens or add an API key.
   Do not restart/reconfigure the running bot merely for this experiment.
2. **Open and join externally.** Open its ordinary Discord channel URL; the existing
   ThreadDeck external-link helper can handle that URL if exposed as a normal link.
   Manually opening Discord is sufficient for the first test. The human explicitly
   joins and owns mute/disconnect. Use headphones; do not capture Discord's output
   again through ThreadDeck recording.
3. **Prove genuine speech-to-speech.** Speak, hear an answer, interrupt it once,
   and verify both completed turns appear in the voice channel text chat. This is
   the existing Kimaki call, not voice notes, TTS playback or a new Realtime call.
4. **Prove existing call-driven handoff.** Give the exact project/thread URL and ask
   the voice assistant to send one harmless read-only repository question there
   (for example, identify the test command; no edits). Open that same linked thread
   in ThreadDeck. Verify exactly one coding prompt/result and an appropriate spoken
   follow-up; inspect Discord for any permission interactions.
5. **Separately test ThreadDeck-owned confirmation.** Discuss another task in the
   call, explicitly ask the assistant *not to execute it*, then manually copy/review
   the agreed instruction and submit it once through ThreadDeck. Verify the normal
   receipt/history path. Do not have the voice agent also submit the same task.
   Ask verbally or in Discord voice-channel text for a result summary if it is not
   automatically spoken. Manual transfer is intentional in this zero-code test.
6. **Leave and check boundaries.** Disconnect as the last authorized human and
   verify call-end text. Confirm delegated coding-session lifetime separately; do
   not assume ending voice cancelled coding. Record missing convenience features
   and observed latency/entitlement errors without logging auth data.

**Success:** subscription-backed full-duplex audio stays in Discord; ThreadDeck
shows/controls the same linked coding work without new Realtime credentials or
API charges for the voice path. Existing coding sessions can use other configured
providers and retain their own billing. No assertion of unlimited/free usage is
part of this success criterion.

If this workflow is useful, the smallest subsequent proposal is an **Open Kimaki
voice in Discord** affordance with an explicit coding-thread handoff target.
Automatic reviewed-draft transfer/result-to-speech would need a narrow new
Kimaki-side text/control capability. Browser-native media embedding is a separate,
larger decision, not a prerequisite for this experiment.

[live]: https://unpkg.com/kimaki@1.4.0/src/live-call.ts
[call]: https://unpkg.com/kimaki@1.4.0/src/voice-call.ts
[agent]: https://unpkg.com/kimaki@1.4.0/src/voice-agent.ts
[voice]: https://unpkg.com/kimaki@1.4.0/src/voice.ts
[routes]: https://unpkg.com/kimaki@1.4.0/src/lock-routes.ts
[guide]: https://kimaki.dev/docs/features/voice-calls
[codex-auth]: https://developers.openai.com/codex/auth/
[plus]: https://help.openai.com/en/articles/6950777-what-is-chatgpt-plus
[siwc]: https://developers.openai.com/siwc/token-sharing-open-source
[siwc-limits]: https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations
[upstream-auth]: https://github.com/remorses/kimaki/blob/6d1fe67225a14221d16a25da47c9daa49598be86/kimaki/src/voice-call.ts#L80-L91
[chatgpt-voice]: https://help.openai.com/en/articles/8400625-voice-mode-faq
[public-live]: https://developers.openai.com/api/docs/guides/live
[terms]: https://openai.com/policies/terms-of-use/
[rpc]: https://docs.discord.com/developers/topics/rpc
[social-voice]: https://docs.discord.com/developers/discord-social-sdk/development-guides/managing-voice-chat
[social-access]: https://docs.discord.com/developers/discord-social-sdk/core-concepts/communication-features
[activities]: https://docs.discord.com/developers/activities/overview
[selfbots]: https://support.discord.com/hc/en-us/articles/115002192352-Automated-User-Accounts-Self-Bots
