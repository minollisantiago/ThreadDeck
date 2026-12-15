# Inline recording and playback

## Source and presentation

Rust now owns the visible audio UI inside the conversation/composer; it no longer
opens a separate player or recorder window for these actions. Source references:
`src/chat/audio-message.tsx`, `audio-recorder.tsx`, `audio-waveform.tsx`, `audio.css`.

- Playback: 430px maximum message pill; 44px surface, 24px radius, 30px accent
  play/pause button, 24px waveform/seek track, remaining time, cycling
  1/1.5/1.75/2× speed, vertical volume popup and mute/unmute.
- Capture: inline 44px pill with discard, actual microphone waveform, active-time
  clock, pause/resume and finish/attach controls. Starting/permission, paused,
  finalizing, transfer and failure states remain visible.
- Completed recordings have inline playback and attaching/ready/retry feedback.
  Local preview survives upload acknowledgement while its staged file exists.
- Native focus rings, labels, slider values, arrow/Home/End seek controls,
  volume keyboard stepping, Escape dismissal and trigger-focus return.
- Existing guarded Use as prompt and download remain available for published
  recordings. No audio is fetched or played merely because a card is mounted.

## Engine and ownership

The existing WebView2 companions remain isolated **hidden media engines**, not
embedded browsers. They receive local bounded bytes and typed, bounded media
commands over owned stdio. They never receive a backend address, draft/thread ID,
remote URL, arbitrary script or upload/submission instruction. Fixed trusted HTML
reports validated finite time/state/waveform snapshots through origin-checked IPC.
Snapshots occupy a latest-only mailbox, not an accumulating queue.

Playback denies every permission. Capture allows only a one-shot microphone
permission armed by the explicit native Start command; Windows microphone policy
still applies. The trusted page cannot arm permission itself in inline mode.
The microphone button starts capture; mounting controls or opening an engine does
not. Starting capture stops inline playback. Finishing/discarding/navigation or
connection/capability loss releases the capture host. Playback stops on draft or
workspace navigation, and a new player retires the preceding process-owned host.

Capture retains the 5-active-minute / 10MiB limit, excludes paused time and stops
tracks before transfer. Final bytes still pass the strict one-shot codec/size
protocol and original protected-upload acknowledgement. Failed uploads retain
bytes for explicit retry/discard; closing cannot silently abandon them. No
automatic prompt, transcription, Send/Queue or upload retry was introduced.

Versioned player **and recorder** companions are installed beside the new preview
binary without replacing helpers used by already-running older windows.

## Deliberate differences / acceptance

- The capture arrow is explicitly **Finish and attach**, not an upload-then-auto-
  submit shortcut. Send/Queue stays a separate explicit guarded action.
- Speed/volume currently follow the one active native player, rather than being
  remembered separately for every message card.
- Published waveforms use real Discord peaks; missing peaks remain flat. Local
  previews reuse actual capture-meter history, not a full offline file decode.
- Published downloads remain directly available below the pill.
- Legacy explicit modal-preview code still supports visible companion mode for
  compatibility; ordinary message and composer actions use inline mode.
- Source dimensions/tokens and synthetic states are checked; Windows physical
  microphone/audio output, OS-denied permission, focus/screen-reader speech,
  maximized/DPI visual comparison and human acceptance remain manual review.

Verification: scoped Rust workspace regressions include native pointer controls,
non-autoplay mounts, late-result invalidation, bounded command/telemetry rejection,
latest pause retention and capture-byte preservation. `scripts/verify-inline-audio.mjs`
executes both real engine scripts against synthetic media only (no microphone,
network, window, agent prompt or upload).
