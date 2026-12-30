# Narrated screen prompts · Windows desktop preview

**Opt in** on Windows 10 (build 19045) or Windows 11 x64. Install Python 3.12 x64,
then run `py -3.12 screen_prompts/install.py` from this checkout in a Windows
terminal. Allow about 3 GiB for the per-user environment, caches and media.
The installer provisions pinned wheels, checks the four model files (about
486 MB) against SHA-256, runs the local suite and installs one companion shared
by Electron and Rune. The microphone is never opened on installation. First
install needs network access; transcription and review work offline afterwards.
Restart an updated desktop build. Without the companion the button is hidden.

## Record

1. Open a prompt and click the monitor beside the microphone or use Ctrl+Alt+R.
   Select one window or one entire display and a microphone. Display capture
   includes visible notifications. Allow Windows desktop microphone access.
2. Select **Start in 3s**. Drag the top-right strip out of the way. Pause/resume
   freezes both tracks. Stop for review. Discard asks for confirmation.
3. Edit the transcript, seek, use the current frame, or uncheck Include. Preview
   the text. If the model is text-only, uncheck every image. Missing narration
   leaves screenshots available for typed context. Choose **Add to prompt**.
4. Return to the original conversation and Send or Queue. Only then are selected
   JPEGs uploaded. The usual chat bridge publishes the edited text and images
   to the conversation and forwards them to the agent. Recording, playback and
   processing use memory only. Closing review releases the clip. The original
   audio/video is never saved to a file or sent to chat. Send before restarting
   to keep the reviewed text and images.

Limits: 120 seconds active, 128 MiB clip, 4K input scaled to fit 1920×1080
(or portrait equivalent), 15 fps, up to eight screenshots within ten files total,
10 MiB per image, 50,000 UTF-16 units of text. Use a smaller window if capture
fails. Run the installer again to update or repair dependencies and model files.

## Verification and rollback

The install root is `%LOCALAPPDATA%\ThreadDeck\screen-prompts-v1`. Run
`venv\Scripts\python.exe app\windows_smoke.py` there for the generated window
and simulated microphone test. Test live permissions, full-screen overlays,
queue recovery and real agent interpretation separately before default rollout.
No recording directory is needed. Older builds used a `jobs` directory; after
closing both clients you can remove any leftover clips there. Remove the install
root to disable. To roll back companion code, replace `app` with the
previous install's `previous` directory and restart.

Components: windows-capture (MIT), PySide6/Qt (LGPLv3 or commercial), PyAV
(BSD, includes FFmpeg libraries), sounddevice (MIT), NumPy (BSD), Pillow
(HPND), faster-whisper and Whisper (MIT). This installer uses upstream wheels
and the local user's Python. Keep their included licenses; review codec and Qt
redistribution obligations before making bundled installers.
