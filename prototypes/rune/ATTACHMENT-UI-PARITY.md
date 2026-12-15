# Rust attachment UI

This pass changes the Rust client only. References are the production Electron
`attachment-row.tsx` / `.css`, `messages.tsx`, `image-preview.tsx`, `audio-message.tsx`,
`audio.css`, and the attachment/image rules in `workspace.css`.

## Matched source presentation

- Published files and staged non-audio files use quiet full-width 48px rows,
  9px corners, 17px type-specific icons, 11px filenames, 10px size labels and
  30px icon actions. Hover, filename truncation, readiness/warning indicators,
  remove controls and top-side tooltips use the existing Electron tokens.
- Local file sizes use B / ceiling KiB / one-decimal MiB. Size is retained in
  the local draft and recovered operation record, but is deliberately excluded
  from the strict submission wire shape. Old records without size show `—`.
- Staged audio uses the compact filename + Audio prompt checkbox + remove chip.
  The one-audio-prompt rule, explicit Send/Queue requirement, stale/draft guards
  and protected upload removal behavior remain intact.
- Published image cards retain 420px maximum width and 15px corners, but now
  honor the real aspect ratio with a 280px image-height cap instead of forcing
  every thumbnail into 180px. Captions use the source filename/Download row.
- The enlarged image lightbox is mounted above the entire window chrome. It
  centers against the full viewport and uses the source 96vw/94vh dialog limits,
  90vw/80vh image limits, padding, border, radius and dark backdrop. Maximizing
  or resizing recomputes the fit; there is no fixed 840×650 dialog or 440px image.
  Preview decoding retains up to 4096px rather than reducing every image to 800px.
- Published audio uses a 430px waveform pill, 44px track surface, 30px circular
  play affordance, real published duration/waveform when provided, and the
  existing guarded Use as prompt action. Missing waveform data stays flat;
  decorative random peaks are never fabricated.

## Audio boundary

The original attachment pass used a separate player. The subsequent
`AUDIO-INLINE-PARITY.md` pass replaces ordinary message/composer actions with
native inline playback/recording controls over isolated hidden media engines.
That document records the current boundaries and remaining acceptance work.

The companion's actual play/pause, waveform seek, remaining time, cycling speed
and volume popover have been restyled to the Electron pill and now receive the
active client palette. Color metadata is bounded and restricted to known token
names and hex colors; it cannot carry URLs, CSS or scripts. Its fixed-origin
media firewall, input size bounds, CSP, no microphone permission and explicit
Play behavior remain unchanged. The companion uses the available monospace
fallback if JetBrains Mono is not installed in Windows.

Versioned audio companions are installed next to the new preview executable so
running older clients and player windows keep their existing helper unchanged.

## Preserved behavior and manual review

- No automatic uploads, prompts, transcription, resends or browser launches.
- Thumbnail fetches still require bounded first-party attachment identities;
  cached external previews still use the existing Discord-host allowlist.
- Save retains its 50MiB bound and create-new/no-overwrite behavior. Larger
  downloads use an explicit first-party browser download action. Native text
  preview remains available through the filename, and HTML has its Eye action.
- Escape/outside dismissal and focus return remain on the image lightbox.
  Source loading shimmer is not ported; loading/failure states remain explicit.
- Scoped workspace tests cover size/wire compatibility, absent/invalid waveform
  evidence, bounded audio theme metadata and existing safety regressions.
  Native Windows visual/playback acceptance is left for manual review; no claim
  of pixel-identical text rendering, real audio playback or human accessibility
  acceptance is made by the build.

The scoped preview excludes the paused Vim and research changes.
