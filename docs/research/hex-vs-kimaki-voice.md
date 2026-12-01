# Hex versus Kimaki voice

Investigated 2026-11-25. Research only: no installation, credentials, live audio or
application changes. Sources describe current upstream, not a locally verified Hex
release. Companion: [Kimaki subscription-call reuse](kimaki-subscription-call-reuse.md).

## 1. Conclusion

**Hex is relevant for speaking prompts into ThreadDeck, but it is not the same
experience as Kimaki's two-way voice call.** OpenCode's [official product page][product]
links [Hex][site] as “on-device voice dictation for any app.”

| | Hex | Kimaki voice |
| --- | --- | --- |
| Core path | Microphone → local speech recognition → text at cursor | Microphone ↔ conversational voice model through Discord |
| Spoken model response | No conversational speech-output/call feature established in reviewed docs | Existing full-duplex speech, interruption and delegation |
| Subscription needed for speech recognition | No: downloaded local speech models | Existing ChatGPT/Codex OAuth login for the call |
| ThreadDeck integration today | Dictate into its focused composer, review, then Send/Queue | Keep Discord voice external and coding work in ThreadDeck |
| Programmatic integration | Documented authenticated local transcription/control API and TypeScript SDK | No existing external call/media bridge found in inspected Kimaki |

Sources: [Hex README][readme], [CLI reference][cli], [Kimaki voice guide][kimaki].

## 2. What Hex actually provides

The README documents hold/tap dictation, on-device recognition, automatic paste,
history and optional output-processing steps. Models include Parakeet, Whisper,
Qwen3-ASR and others. Desktop downloads cover Windows, Linux and macOS. Model
availability, hardware performance and exact release capabilities require testing.

**Windows caveat:** the [Windows guide][windows] contains conflicting maturity
statements: installer/control instructions coexist with an untested Rune UI warning
and a missing local-service/SDK-host entry. The general CLI guide describes broader
API support. Verify the installed release before promising native SDK integration;
the zero-code composer-paste experiment is the less coupled starting point.

The [TypeScript SDK][sdk] distinguishes a host-spawned local transcriber (explicit
native helper command required) from connecting to running desktop Hex's capture.
Its microphone PCM tap is **input audio**, not generated assistant speech. The
[desktop streaming API][streams] accepts PCM and emits partial/segment/final text;
this is live ASR, not a two-way audio conversation. The embedded helper's final-only
transcription contract should not be generalized to the desktop streaming path.

It also documents screen-and-speech **Annotate** captures and a meeting-transcription
lab. Recording/transcribing a meeting is not joining or creating a conversational
AI audio session. Do not mistake documentation's word “stream” for generated speech.

The [CLI][cli] exposes dictation start/stop/cancel, `dictation stop --print`,
file transcription and capture routing. `hex transcribe` supports audio/video files
and prints text without paste/history/output processing. `dictation stop --print`
instead applies normal output processing unless dictation was started raw.
Some commands/platform behavior differ; the reference recommends querying runtime
capabilities and contains historical transport details that should not be treated
as a universal installed-release guarantee.

Optional **OpenCode rewrite** is distinct from local speech recognition: do not
promise the complete workflow is offline or free of provider usage when this or
custom network-capable processing is enabled. Keeping rewrite/scripts off is the
clean initial local-dictation experiment. The coding agent's own subscription/API
billing remains separate from Hex's local recognition.

## 3. Smallest ThreadDeck experiment

1. With the user's approval, install/run the official Windows Hex alongside the
   Windows ThreadDeck application, not merely in its WSL backend.
2. Download a suitable local speech model and grant required microphone/paste
   permissions. Leave optional OpenCode rewrite and custom scripts off.
3. Focus ThreadDeck's composer, dictate one read-only repository question, and
   verify Hex inserts text without submitting it.
4. Review/edit the text, then use ThreadDeck's existing Send/Queue path. Confirm
   the ordinary coding-thread result. No Discord voice or Realtime API is needed.

This tests **voice input** without implementation. If the requirement is to hear
and interrupt an assistant, continue with the existing Kimaki Discord call; Hex
does not establish a replacement or an embedding bridge for that call.

For a future integrated record button, the documented Hex local API/SDK is a more
appropriate seam than automating paste. Keep its authentication in a native/local
backend and preserve ThreadDeck's existing reviewed submission path rather than
letting a separate capture-routing feature bypass Kimaki.

[product]: https://opencode.ai/product
[site]: https://anoma.ly/hex
[readme]: https://github.com/anomalyco/hex/blob/main/README.md
[cli]: https://github.com/anomalyco/hex/blob/main/docs/cli.md
[kimaki]: https://kimaki.dev/docs/features/voice-calls
[windows]: https://github.com/anomalyco/hex/blob/main/docs/windows.md
[sdk]: https://github.com/anomalyco/hex/blob/main/sdk/typescript/README.md
[streams]: https://github.com/anomalyco/hex/blob/dev/docs/streams.md
