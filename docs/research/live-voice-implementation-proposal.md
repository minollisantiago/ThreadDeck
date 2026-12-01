# Live voice in ThreadDeck: first implementation proposal

2026-11-25. Research/design only; no application implementation or live calls.
This supersedes the transcript-first recommendation in the original research.
The requested product is **speaking and hearing the model in ThreadDeck**.

## 1. Decision

Build **a new, independent OpenAI Realtime WebRTC session inside ThreadDeck**,
then add a confirmed handoff into existing Kimaki coding agents. Do not attempt
to embed or take over the existing Discord/Kimaki call in the first version.

Label the UI **ThreadDeck Voice · OpenAI API**, not “Join Kimaki call.” This is a
new conversation with its own model, context, credentials, lifecycle and API
charges. It does not inherit ChatGPT history/subscription entitlements or the
current Kimaki call's in-memory state. Import selected context only with consent.

| Approach | Feasibility | Recommendation |
| --- | --- | --- |
| New ThreadDeck Realtime WebRTC call | Documented browser media and server-authentication path; ThreadDeck already has main-frame microphone permission and a local backend. Needs a new call controller, not a transcript feature. | First implementation. |
| Open existing Discord/Kimaki call externally | Existing approved Discord links can open its voice channel. The user still joins/talks in Discord; opening the link alone does not join. | Optional external fallback, honestly labeled. |
| Same existing Kimaki call, audio inside ThreadDeck | No observed call/media bridge. Kimaki owns Discord audio receive/mix/playback and its private OpenAI connection. Requires a new authenticated media participant/relay and call controller inside the fork. | Separate research spike, not a UI-only feature. |
| Replace Discord with a ThreadDeck frontend for Kimaki's private voice stack | Refactor Kimaki's audio source/sink, participant identity, start/end rules and tool loop. Private subscription endpoint reuse/entitlement remains unsupported by public docs. | Possible engineering direction, but not the reliable first dependency. |

**Why existing-call reuse is materially harder:** `voice-call.ts:569–674` joins
Discord and wires `mixer.read -> startLiveCall -> speaker.play`; `676–707` ends
the call when users leave. `live-call.ts:29–32,48–51` exposes private transport
URLs and only append/close, not a browser media join API. A local browser relay
would have to convert/route audio, handle echo, authorize a non-Discord participant
and decide whether it extends call lifetime. Connecting another Discord bot does
not automatically make its speech an authorized human speaker. Never use a
Discord user token/self-bot or embed a logged-in Discord client to bypass this.

Public OpenAI sideband controls belong to their owning API session; they are not
documented media attachment to Kimaki's private subscription call. The newer
public Live API is another possible **new-session** implementation, not a drop-in
adapter for Kimaki's pinned private protocol. Keep protocols separate.

## 2. Proposed architecture

```text
Windows Electron / browser                 OpenAI Realtime (NEW session)
  getUserMedia -> RTCPeerConnection ========= microphone / spoken response
  remote track -> audio element              ^                 |
  call bar + confirmation cards              |                 |
       | same-origin setup + events          |                 |
       v                                     |                 |
ThreadDeck Node backend -- SDP + API key -----+                 |
  call ownership / timeout / allowlisted tools <--- sideband ---+
       |
       +-- user confirms exact handoff
       v
existing Kimaki submit + durable receipt -> linked coding agent
       ^                                      |
       +----- bounded result/status -----------+
```

### UI and audio

- Add an app-level **Start voice** button and compact persistent call bar:
  connecting/listening/thinking/speaking/reconnecting/error, elapsed time, selected
  context/thread, mute, speaker volume, interrupt, and end. Captions are optional
  feedback/accessibility, not the feature being delivered.
- User gesture requests `getUserMedia({audio: ...})`, initially with echo
  cancellation/noise suppression where supported. Use a microphone **track** in
  `RTCPeerConnection`, not MediaRecorder/chunk uploads. Play the remote audio track
  through an audio element; handle autoplay denial with an explicit Enable audio.
  Device selection can follow the default-device prototype; test headphones and
  speakers. Device enumeration/output routing varies by browser/Electron.
- Use the Realtime `oai-events` data channel for UI events and optional captions.
  Use server VAD initially; verify barge-in actually stops old playback and the
  model's audible context stays aligned. Provide an explicit Interrupt control.
- Only one native voice call/microphone owner per ThreadDeck instance initially.
  Disable clip recording during a call. Thread navigation does not silently change
  the call's target/context; show a persistent badge and require explicit retarget.
  Default ending on window close/reload; do not silently continue in the tray.

### Backend/authentication

- Proposed routes, **not existing APIs**: `POST /api/voice/calls` (SDP offer ->
  answer + opaque application call ID), call events, confirmed handoff, and end.
  Backend submits SDP plus server-chosen session configuration to
  `POST https://api.openai.com/v1/realtime/calls` using a **server-held OpenAI
  project API key**. Current official example uses `gpt-realtime-2.1` and `marin`;
  verify account access before adopting them. Browser applies the returned SDP
  answer. Media stays direct
  between the Windows/browser client and OpenAI, not through WSL.
- Prefer this server-mediated SDP flow over handing out reusable ephemeral
  credentials for the first version. It keeps the standard key out of the renderer
  and lets the backend choose configuration. It does not make browser events or
  model tool arguments trusted; enforce every privileged action server-side.
- Add a backend sideband WebSocket to that newly created call for tool requests,
  usage/status and authorized server controls. Connect with the same owning
  project's API key. Single execution owner: the backend, never both frontend and
  sideband. Attach promptly; do not assume historical event replay.
- Input ASR/captions are optional and separately billed; leave them off in the
  first speech-to-speech test. Assistant audio has transcript events without
  needing a separate input transcription service.
- Reuse loopback binding/Host/Origin defenses, add per-call ownership, bounded SDP,
  one-call concurrency, setup expiry, cancellation, rate limits and an app-session
  capability/CSRF defense for setup/control routes. No broad Kimaki bearer or
  standard OpenAI key in renderer storage, logs, URLs or generated artifacts.
  Local authentication still does not protect against a hostile same-user process.

### Session lifecycle

```text
idle -> requesting mic -> negotiating -> connected <-> muted
             |                |             |
             +------ failure -+             +-> ending -> ended
                                            +-> disconnected -> explicit retry
```

- Treat setup as a cancellable transaction: stop tracks/close peers on every
  failure; if the provider call was created, close it too. Use setup IDs to prevent
  duplicate creation on repeated clicks; do not retry an ambiguous paid creation
  automatically.
- Keep media connectivity, data-channel readiness and backend-control health
  separate. If the confirmation/control backend disappears, disable handoffs and
  end voice after a short grace period rather than leaving an uncontrolled call.
- Mic mute disables outbound audio; hangup stops all tracks, remote playback,
  peer/data-channel/sideband, clears local audio/caption buffers and asks the
  provider to end the call using `POST /v1/realtime/calls/{call_id}/hangup`.
  Use client cleanup plus backend timeout/watchdog;
  crashes/unload cleanup are best-effort and need orphan-call tests.
- Start with a **60-second prototype timeout**, server-selected response/output
  limits and usage telemetry. Project budget alerts are not a guaranteed hard
  spending cutoff; duration/token limits bound exposure, not an exact dollar cap.
- On network loss or provider expiry, show Ended/Retry. Start a fresh session on
  explicit retry; offer a reviewed context summary. Do not promise seamless
  reattachment, retained audio or replay of pending commands. Track provider IDs
  separately from application call IDs and Kimaki session/thread IDs.
  Public Realtime documents a 60-minute maximum, independent of our shorter
  prototype timeout.

## 3. Confirmed coding-agent handoff

First prototype has **no tools**. The next slice exposes only a narrow
`propose_coding_task` function, not shell, bot administration or generic MCP.

1. Model proposes a prompt; backend validates it against the locally authorized
   project/thread inventory and stores a pending proposal. No agent starts yet.
   Completed argument events can arrive for cancelled responses too; validate
   response/tool state before even offering an approval card.
2. UI shows exact target, editable prompt and **Queue / Send now / Cancel**.
   Queue is recommended for a busy agent; Send now explicitly warns it may
   interrupt. New conversation requires a chosen registered project.
3. A click confirms a backend-held proposal revision/hash. Bind approval to the
   call, exact content, target and delivery mode; expiry/edit/retarget invalidates
   approval. Spoken “yes” is not sufficient in v1. Reject command/control/slash
   invocations on this narrow path rather than accidentally executing them as
   prompts. Never treat tool descriptions/instructions as authorization.
4. Backend uses existing Kimaki submission validation, publication-before-dispatch
   and durable request-ID receipts. Deduplicate provider tool call IDs and reuse
   the same request ID on reconciliation. Unknown delivery remains guarded;
   neither reconnect nor repeated model events may send it twice.
5. Return “queued/submitted” and the actual linked thread, not “work complete.”
   Follow normal ThreadDeck status; optionally read a bounded final result into
   the live session after consent. Do not dump private reasoning/tool logs. If the
   voice call ends, coding continues unless the user separately stops the agent.

Backend policy/confirmation is additional to—not a substitute for—normal coding
agent permissions. Chat/voice content and agent results are untrusted input.

## 4. Privacy/security defaults

- Pre-call disclosure: live microphone audio goes to **OpenAI API**, separate from
  Kimaki/Discord. Default no local raw-audio recording, caption persistence,
  Discord publication or search indexing. Explicitly selected agent handoffs are
  published through Kimaki to the destination thread, with that audience.
- No automatic import of the current Kimaki call, project files, full history,
  credentials or global agent instructions. Start empty or with a short reviewed
  context selection. Do not create an ambient bridge between two live calls.
- Public API data is not trained on by default; abuse-monitoring retention can
  still apply. Do not promise zero retention or transfer that policy to private
  ChatGPT/Codex endpoints. Separate app cleanup from provider retention.
- Keep Electron's trusted-main-frame audio-only permission policy; no blanket
  permission grants, webviews, camera or external-origin capture. WSL has no need
  to access the microphone. Public/remote deployment is out of scope until real
  user authentication, TLS and per-user call/tool authorization exist.

## 5. Minimum prototype milestones / go-no-go gates

1. **Real voice round trip:** new API WebRTC call, default mic/speaker, Start/Mute/
   End, 60-second limit, no tools/context/persistence. Pass in browser **and Windows
   Electron**: natural spoken reply, barge-in, permission denial, blocked playback,
   device loss, disconnect and released mic after hangup. No Discord dependency.
2. **Lifecycle/security:** sideband, single-call ownership, repeated-click/setup
   cancellation, renderer/backend exit, expiry, usage visibility and cleanup.
   Verify no standard keys in renderer/devtools responses/logs; no unowned calls
   after cancellation. Document any crash-time orphan limitation.
3. **Confirmed handoff:** one disposable project/thread, editable confirmation
   card, Send/Queue, cancellation, backend validation and duplicate-event/restart
   tests. Pass when one approval produces exactly one durable operation; ambiguous
   delivery is visibly unresolved, not silently replayed.
4. **Result return:** continue speaking while an agent runs; announce receipt vs
   completion correctly; opt-in bounded completion summary. End voice without
   stopping coding; thread switching cannot change the handoff target invisibly.

## 6. Explicit unknowns before implementation

- Actual account Realtime model access, price/rate limits and supported voice at
  implementation time; choose from current official model docs, not Kimaki's
  private `gpt-live-1-codex` name. API entitlement is not subscription entitlement.
- Windows Electron/WSL ICE/firewall/proxy behavior, device routing, autoplay,
  speaker echo and real interruption latency; repository mic tests prove none of
  these end-to-end transport properties.
- Provider session limits, call shutdown/final-usage behavior, event ordering and
  reconnect semantics; implement against the selected **Realtime** contract, not
  similarly named public Live or Kimaki private events.
- Exact active Kimaki binary/call state, private endpoint reuse permission,
  non-Discord participant authorization, media relay and second-client attachment.
  None were live-probed. Existing-call reuse remains a separate risky option.

## Sources and repository seams

- [Official OpenAI WebRTC flow](https://developers.openai.com/api/docs/guides/voice-webrtc?api=realtime)
  and [server-side controls](https://developers.openai.com/api/docs/guides/voice-server-controls?api=realtime).
- [OpenAI API data controls](https://developers.openai.com/api/docs/guides/your-data).
- [Kimaki voice calls](https://kimaki.dev/docs/features/voice-calls) and
  [source-pinned API/transport research](voice-api-constraints.md), including source
  lines, private/public protocol differences and lifecycle addendum.
- `server/chat.ts:15–32,40–69,110–115`; `server/http.ts:5–10`;
  `server/index.ts:61–62`: current local backend/auth/submit boundaries.
- `integrations/kimaki/bridge-core.ts:31–40,100–145` and
  `integrations/kimaki/adapter.mjs:85–101,151–199`: delivery receipts, command
  routing and agent dispatch. Plain-text handoff must not accidentally route `/`.
- `electron/audio-permissions.cjs:1–18`; `electron/main.cjs:111–148`;
  `src/chat/audio-recorder.tsx:74–106`: trusted mic permission/capture precedent,
  not an existing WebRTC call implementation.
