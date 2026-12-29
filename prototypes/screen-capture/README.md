# Screen prompts · Windows capture proof (#14)

Use a **local Rust companion** shared by Electron's main process and Rune. Both
can drive the same Windows Graphics Capture code over private child pipes. This
keeps one capture clock and permission policy, including when the chat backend is
remote. The desktop host owns the source picker, the compact bar and the draft.
It sends a one-use choice from the current picker, never an arbitrary window
handle supplied by a web page. Revalidate the source identity before recording.

## Reproduce the probe

The proof reads only a generated 640×360 timer window with matching title nonce
and process ID. It enumerates monitors without reading their contents. The
Python driver generates audio tones. It requires no microphone or user video.

1. Build the pinned crate with `cargo build --locked --target x86_64-pc-windows-gnu`
   from this directory. For WSL with Rune's LLVM-MinGW install, run the following
   with `RUNE` pointing to the other checkout's `prototypes/rune` directory:

   ```sh
   export THREADDECK_LLVM_MINGW="$HOME/.cache/threaddeck-rune/llvm-mingw-20261202-ucrt-ubuntu-22.04-x86_64"
   export PATH="$HOME/.cargo/bin:$THREADDECK_LLVM_MINGW/bin:$PATH"
   export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$RUNE/scripts/windows-link.sh"
   export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C dlltool=$THREADDECK_LLVM_MINGW/bin/x86_64-w64-mingw32-dlltool"
   cargo build --locked --target x86_64-pc-windows-gnu
   ```

2. From WSL, use Python with PyAV and NumPy, the Rune install's `libunwind.dll`
   and the repo's `ffmpeg-static` (or set `FFMPEG_BIN`). Run `python verify.py`
   and `python verify.py --electron` sequentially. Set `ELECTRON_BIN` to the WSL
   path of the Windows executable if using a different Electron installation.
3. Inspect `artifacts/screen-capture/{native,electron}.mp4`. The Electron host
   puts a non-focusable magenta test bar over the fixture. The probe rejects
   leaked magenta pixels and any frames in the scheduled pauses [1,2) and
   [3.5,4.5) seconds. Six seconds become four. In both files, expect green and
   440 Hz at 2.5 s, and no 1 kHz pause tone. The visual marker comes from the
   Windows frame timestamp; the audio marker comes from a generated sample clock.

This tests a Rust process directly and through Electron, not the Rune UI or an
installed recording feature. Raw test frames cross the pipe for inspection only.
At 640×360 the proof transfers 921,600 bytes per frame. A 1080p stream at 15 fps
would exceed 118 MiB/s. Encode on-device in the companion with a bounded queue,
and pass handles and progress only to each host.

## Shared desktop behavior

| State | Transition and ownership |
| --- | --- |
| Idle → selecting | The neutral screen button next to the mic and proposed Ctrl+Alt+R open the same picker. No recording grant until Start. Default to Window; switching to Entire screen clears selection. |
| Countdown | Bind a job to the originating draft and selected source. Reserve the mic exclusively against Voice and audio notes. Cancel, rejection, device busy or disappearing target releases it. Never widen a window to a display. |
| Recording ⇄ paused | Compact draggable bar on the chosen display, always visible. Use monotonic presentation timestamps on both tracks. Drop paused samples, including partial buffers, before encoding. Subtract accumulated pauses from subsequent timestamps; keep initial mic offsets. Show confirmed state, freeze elapsed time, and flush stale queued frames before resume. |
| Discard | Pause immediately. Cancel stays paused. Confirmation deletes job files and releases devices. Preserve typed text and unrelated attachments. |
| Finalizing | Stop from active or paused once. Source close, lock, lost mic, control loss or limit ends capture. Release devices before processing. Offer a valid partial clip or explain recovery. Host exit must end the child and close the devices. |
| Processing → review | Extract locally. Navigation cannot retarget a job. Ignore late events after cancellation or retry. Provide edit, remove, restore and frame replacement. Narrow layout places the image above its timestamp and text. |
| Send/Queue | Export only selected images and corrected narration on explicit submission. Keep local review on failure; clean up after acknowledgement, discard or expiry. Never publish the clip, audio, local paths, titles of other windows or dropped frames. |

## Proposed private protocol v1

One JSON object per line. The host issues a unique job ID for every attempt.
Handles are opaque to renderers and scoped to that job. Times are integer
milliseconds on the paused-time-removed timeline. The following **example** is
for a narrated clip; the tone fixture has no transcript.

```jsonl
{"v":1,"job":"j1","op":"start","source":"choice-2","mic":"input-1"}
{"v":1,"job":"j1","state":"recording","elapsedMs":0}
{"v":1,"job":"j1","op":"pause"}
{"v":1,"job":"j1","state":"paused","elapsedMs":1000}
{"v":1,"job":"j1","op":"resume"}
{"v":1,"job":"j1","op":"stop"}
{"v":1,"job":"j1","state":"finalized","recording":"clip-1","durationMs":4000}
{"v":1,"job":"j1","op":"process","recording":"clip-1","maxImages":8}
{"v":1,"job":"j1","state":"processing","stage":"transcribe","progress":0.6}
{"v":1,"job":"j1","state":"review","spans":[{"startMs":2200,"endMs":3000,"text":"Watch this label."}],"frames":[{"atMs":2500,"full":"image-1","thumbnail":"thumb-1"}]}
```

`{"v":1,"job":"j1","op":"cancel"}` interrupts processing, invalidates
pending results and requires a terminal `cancelled` acknowledgement. A failure
such as `{"v":1,"job":"j1","state":"failed","code":"model_missing","retryable":true}`
preserves a finalized local clip for retry. Reject unknown versions, mismatched
jobs and invalid transitions. A private per-job directory owns raw and derived
files; clean abandoned jobs on startup. Never remove a user's imported original.

## Limits and remaining device tests

- Proposed first release: Windows desktop, 120 s active, 1080p bounding box,
  15 fps, one capture and one analysis job, 128 MiB clip ceiling. Validate
  against high-motion clips before committing limits. Separately cap selected
  images at eight within the existing ten-file/10 MiB-per-file submission budget.
- Use a pinned, integrity-checked local speech model with explicit first download,
  offline reuse and retry. The experimental multilingual small weights alone are
  483,546,902 bytes. Preserve image-only review when speech is unavailable.
- On a consenting Windows test desktop, check both real hosts with a chosen mic,
  microphone denial and release, a full display, pointer, mixed-DPI monitors,
  sleep and actual user pause/resume. Test capture exclusion on the full display
  separately; if unsupported, move controls to a different display or disclose
  that controls will be visible before Start. Keep unsupported clients on normal
  attachment input. Other OS capture backends remain unverified.
