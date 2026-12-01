# Voice conversations in ThreadDeck

> **Scope corrected:** the requested feature is live spoken conversation, not
> transcript access. The recommendation and transcript experiment below are
> superseded by [the live-voice first-implementation proposal](live-voice-implementation-proposal.md).
> This original investigation remains as supporting architecture evidence only.

Research/design only, 2026-11-25. No application implementation, credentials read,
microphone capture, provider requests, Discord sends, or service restarts.
Unrelated pre-existing prototype changes were left untouched.

## Recommendation

Start with **a read-only voice-conversation pane plus an external call link**,
not audio takeover. Kimaki already publishes completed spoken turns in its
**voice channel's text chat**, not automatically in a linked coding thread.
ThreadDeck's thread-only Stream cannot currently read that channel. Add a narrow
Kimaki-authorized call-channel projection rather than pretending the call is an
OpenCode session. ThreadDeck also already supports recorded audio prompts and
playback; that feature is not a duplex voice call. A native OpenAI Realtime experience is
a separate session/product surface, not an automatic continuation of an existing
Kimaki, OpenCode or ChatGPT Voice session.

See [official voice API/source constraints](voice-api-constraints.md) for the
Kimaki call implementation, OpenAI transports, authentication and retention
evidence. That companion distinguishes the pinned baseline from current upstream.

Crucially, the inspected Kimaki call uses `gpt-live-1-codex` through **private
ChatGPT/Codex subscription endpoints**, with a separate in-process backend agent.
Public OpenAI Realtime/Live API authentication is not a drop-in replacement or a
documented way to join that call. Kimaki's [official call guide](https://kimaki.dev/docs/features/voice-calls)
and `voice-call.ts:393–408` confirm the text-chat publication path.

## 1. What this checkout actually provides

```text
React / Windows Electron
  | same-origin /api/chat/*                 | approved external link
  v                                        v
Node backend (loopback)                  Discord app / browser
  | backend-only Kimaki lock bearer
  v
maintained Kimaki 1.4.0 fork
  | client.snapshot / client.changes <---- published Discord messages
  | client.submit -> publish -> transcribe if audio -> OpenCode dispatch
  v
linked OpenCode session
```

Verified repository seams:

| Area | Evidence | Consequence |
| --- | --- | --- |
| Fork/activation | `scripts/prepare-kimaki-fork.mjs:15–23,54–60` | Pins 1.4.0 and adds a downstream bridge; preparation does not activate or restart a running bot. Pinned source alone does not identify the current call's binary. |
| Transport/auth | `server/chat.ts:15–32,40–69`; `server/index.ts:62`; `server/http.ts:5–10` | Loopback HTTP, Host/Origin checks and backend-only lock bearer; not a remotely authenticated multi-user API. |
| Conversation history | `integrations/kimaki/adapter.mjs:127–132,221–223`; `integrations/kimaki/bridge-core.ts:73–88,164–201` | Stream is real Discord REST history plus message Gateway events/long polling. It does not subscribe to call audio or raw OpenCode messages. |
| Existing voice input | `src/chat/audio-recorder.tsx:11–16,74–106`; `src/chat/composer.tsx:126–128`; `integrations/kimaki/adapter.mjs:151–199` | Record a bounded clip, publish it, transcribe through Kimaki, publish the transcript, then submit text/reference files to the agent. No live spoken model response. |
| Capabilities | `integrations/kimaki/bridge-core.ts:156–219` | `audio-prompt` exists; no active-call discovery, join, media stream, call ID or voice event operation is exposed here. Model picker controls OpenCode models, not a Realtime call. |
| Microphone/shell | `electron/audio-permissions.cjs:1–18`; `electron/main.cjs:111–115,136–148`; `electron/discord.cjs:6–17` | Main trusted frame may use audio; camera/other origins denied. Discord opens externally; webviews are blocked. Do not embed a logged-in Discord client as a shortcut. |
| Search is separate | `server/search.ts:15–19,30–34,86–105` | FTS indexes linked OpenCode user/assistant text. It is not a call registry or proof of a complete call transcript; call text outside OpenCode will not appear automatically. |
| Delivery safety | `integrations/kimaki/bridge-core.ts:31–40,100–145` | Durable receipts and guarded ambiguous delivery must survive any new voice-to-agent handoff. Never replay speech automatically after reconnect. |

The older [audio research](audio-prompts-kimaki.md) describes a proposal that has
since largely shipped; use [current local-chat documentation](../local-chat.md#audio-prompts-and-playback)
and current code, not its old permission/playback limitations.

## 2. Architecture options

| Option | Feasibility / architecture | Scope and limits |
| --- | --- | --- |
| **A. Reuse conversation/transcript** | Add a separate, read-only call conversation source: Kimaki resolves its own voice channel IDs, projects their published text history and follows message Gateway changes. Capability-negotiate it; do not loosen the existing linked-thread authorization gate. | Recommended. Completed turns already exist in Discord, but not in today's ThreadDeck session inventory/search. Call backend history is in memory, separate from OpenCode. Mixed-audio speaker attribution is approximate. Keep transcript, tool lines and delegated coding threads distinct. |
| **B. Open/link into Kimaki** | Keep call media in Discord; open the associated authorized channel/thread using existing external-link support. A new call-start action, if desired, needs a supported Kimaki bridge operation. | Smallest useful UX. Opening a channel is not joining/starting a call. Do not pretend a thread URL identifies the voice channel; obtain/verify their association. No extra model credential required by ThreadDeck. |
| **C. Expose the same live Kimaki call** | Requires Kimaki-owned call discovery/lifecycle and a new media/control adapter; bridge only sanitized IDs/state/text. Browser media would need a deliberate relay or a redesigned media endpoint owned by Kimaki. | Not provided by today's client bridge. Private subscription endpoint reuse/entitlement and second-client attachment are unverified. Public sideband is not a supported handoff into Kimaki's private call. Preserve one media owner, explicit takeover policy and participant consent. |
| **D. Native ThreadDeck voice** | Main-frame microphone/speaker via WebRTC to a **new** OpenAI Realtime call; local backend establishes/authenticates it and optionally maintains a sideband control/tool connection. Reuse selected conversation text as explicit seed context. | Best native UX, more work/cost. Separate voice identity/lifecycle from coding model. WebSocket is an alternative server/audio relay, not the current 20-second JSON long poll. SIP is for telephony, not this desktop/browser surface. |

OpenAI now also documents a distinct public **Live** session/attach protocol;
evaluate it independently for a new native experience. It is not the private
`/v1/live/{rtc_id}` protocol in pinned Kimaki. Both public APIs require explicit
application authorization and tool ownership; do not mix their endpoints/events.

For D, a safe tool handoff is an explicit, confirmed `send_to_thread` action using
the existing durable Kimaki submit path. Read-only discussion should not interrupt
the coding agent. Seed a bounded, user-selected summary; don't silently upload the
whole project, tool output or private reasoning. Voice-model function calls must
not bypass OpenCode permissions, execute arbitrary shell, or impersonate Discord
users.

```text
Optional future native mode (new session, not existing-call attachment)

ThreadDeck mic/speaker <====== WebRTC media ======> OpenAI Realtime
       |                                                ^
       +-- local backend: session setup/auth -----------+
                    | optional sideband + tool policy
                    v
          confirmed Kimaki submission -> linked coding session
```

## 3. Privacy and authorization

- **Existing clip path is not private-to-device:** recording and transcript are
  published to Discord; audio also goes to Kimaki's configured transcription
  provider/fallback. Local uploads are another copy. Submitted/legacy files are
  protected from normal unused-file cleanup, not guaranteed to expire in ten
  days (`server/upload-store.ts:7,33–42,53–64,108–113`).
- **Live calls:** show who is present, whether a mic is active, where audio/text
  goes, whether captions are persisted, and which thread receives handoffs.
  No ambient recording or automatic attachment to a call; obtain appropriate
  participant consent before relaying/recording third-party speech.
- **Audience boundaries:** a private call transcript must not automatically become
  a shared Discord thread message or searchable project history. Authorize the
  call-to-thread association and audience before publication. Reusing text for
  display must not itself dispatch that text as a new agent instruction.
- **Secrets:** keep Discord bot tokens, Kimaki lock bearer and standard OpenAI
  API keys out of the renderer/logs. Use server-mediated SDP setup or short-lived
  client credentials for Realtime; a call ID is not authorization. Existing
  display-profile selection is not Discord authentication (`README.md:62–69`).
- **Local trust:** current origin/loopback defenses do not authenticate individual
  OS users or hostile local programs. Do not tunnel/expose voice setup or call
  controls without real authentication, session ownership, origin checks, expiry,
  concurrency/rate limits and spending controls.
- **Persistence:** default new native-call raw audio/captions to memory-only;
  separately opt in to transcript saving, Discord publication and search indexing.
  A deletion policy must cover Discord, local uploads/indexes, Kimaki and provider
  storage separately. API policy is not the same as ChatGPT consumer policy; see
  the companion note's official OpenAI data controls.

## 4. Minimal experiment (proposed, not performed)

**First prove transcript reuse without building a voice stack.**

1. With user approval, identify the running Kimaki version and the current call's
   authorized guild/channel, related thread/session and call transport. Inspect
   only metadata; do not dump secrets or existing private conversation contents.
2. In a disposable authorized call, say one non-sensitive marker and request a
   short spoken reply. Observe when/where human text, assistant text and any
   summary are published: during the call, at turn end, or only at hangup.
3. Confirm the voice-channel messages are absent from ThreadDeck's linked-thread
   inventory as source predicts. Check the actual voice-channel Discord link;
   do not substitute a delegated coding thread's link.
4. If approved for a subsequent prototype, expose **only that Kimaki-resolved
   channel's last 20 published messages** through a read-only backend projection
   (snapshot plus message changes, no tools or audio). Render it as a distinct
   voice conversation; verify message IDs/roles/order, live updates and reload.
   Success: the marker/reply appear exactly once, while the original Discord call
   continues unchanged and no second OpenAI connection is introduced. Existing
   message events carry completed turns, not live word-by-word captions.

Only if native voice is the real goal, separately approve a **60-second, new
WebRTC call** with a strict spend cap, no tools, no persisted audio and one
explicitly selected context sentence. Verify first audio, interruption, mic
denial, hangup/track cleanup and credential isolation in both browser and Windows
Electron. This answers native transport viability; it does not prove attachment
to the current Kimaki call. Do not combine both experiments or incur API charges
without approval.

## Evidence limits

Repository/source/docs inspection establishes integration boundaries, not live
call availability. This investigation deliberately did not inspect the user's
active audio, running-call memory, provider credentials or private transcripts.
The exact active call's model/transport, transcript publication and participant
mapping remain a runtime verification step. No application tests were run because
only research documentation was added.
