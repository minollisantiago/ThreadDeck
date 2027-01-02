# Screen recording prompts on Windows x64

The Electron client opens a sandboxed ThreadDeck window. The Rust client opens the
same recorder using the local Electron runtime, with a one-time authenticated
loopback connection. Closing either owner cancels its recording.

From WSL, `npm run desktop` provisions the Windows Electron runtime, recorder
and `recorder-runtime.txt` for both clients. Run `node scripts/install-screen-speech.mjs`
once for offline transcription. This verifies the Windows x64 [whisper.cpp 1.8.3](https://github.com/ggml-org/whisper.cpp/releases/tag/v1.8.3)
and [multilingual small Q5 model](https://huggingface.co/ggerganov/whisper.cpp) plus
[Silero speech detection weights](https://huggingface.co/ggml-org/whisper-vad)
downloads before installing them under `%LOCALAPPDATA%\ThreadDeck\screen-speech-v2`.
With the speech assets unavailable, you can still select images and type narration.

1. Use the monitor button beside the mic or Ctrl+Shift+R. Select one window or one
   entire display, choose the microphone and start the three-second countdown.
2. Drag the floating strip, pause, resume, discard or stop. Display capture may
   include notifications. A window selection never falls back to a whole display.
3. Click any screenshot to enlarge it, or a speech timestamp to play from that point.
   Seek and choose **Use current frame** to replace or add a screenshot. The × on
   each row excludes only its image. **Add to prompt** appends an editable Markdown
   table with Timestamp and Transcript columns. Each selected JPEG has its own
   timestamped filename row and is added as a removable attachment.
   Edit the draft, add files or record a voice prompt, then explicitly Send or Queue.

MediaRecorder keeps the clip in memory (120 seconds active, 128 MiB, up to
1920×1080 at 15 fps). The offline CLI receives mono PCM over stdin and returns
timed text over stdout. No recording, audio track or transcript file is written.
Closing review releases the media. The transcript, further text edits and unsent
screenshots stay in memory; autosave retains the pre-recording text until you
send or clear the text. Up to eight images fit within the ten-file prompt budget, with
10 MiB per image and 50,000 UTF-16 units of text.

Run `node --test electron/recorder.test.mjs` for timing, frame selection and
export checks. Capture uses Electron desktopCapturer and Chromium MediaRecorder.
The Windows Rust capture probe is a separate development experiment.
