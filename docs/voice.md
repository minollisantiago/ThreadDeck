# Voice Assistant · desktop pilot

Use **Plugins → Voice Assistant → Enable Voice Assistant**. Enabling only saves the setting. Start, cancel or end with the sidebar control or **Ctrl+Shift+Space**. Mute leaves playback on. Hang up before recording an audio note. A dropped connection never redials.

## Setup

- Use the prepared Kimaki 1.4.0 fork (`npm run kimaki:prepare`), a working ChatGPT sign-in in OpenCode, and a microphone. Preparation does not restart a running bot. The **running** Kimaki process must use the updated fork for voice submissions and job results. An older bridge cannot submit voice work. Restart into the prepared version when it is safe to interrupt the bot.
- Build the client and restart the ThreadDeck backend. For Rune, build Windows binaries with `prototypes/rune/build-windows.sh` and ship `threaddeck-voice.exe` and `WebView2Loader.dll` beside the executable. The call helper uses a temporary WebView2 profile. Allow microphone access for desktop apps in Windows. Keep loopback forwarding to WSL available.
- Calls use Kimaki's private ChatGPT subscription integration. Availability, limits and entitlement can change. There is no API key or alternate voice route. A connected call is not a billing statement. Audio goes to OpenAI during calls; linked titles, short report excerpts and requests can enter the conversation. Voice stores no audio files or local conversation transcripts. Confirmed coding prompts are ordinary published, durable linked work.

## Try it

- “Read the last three messages in this thread aloud.” Reads recent messages in chronological order. Say “Read the latest assistant reply in the Search thread” or “Read my last prompt” to filter by speaker. Say “Continue reading” for the next part of a long passage.
- Read-aloud uses the existing OpenAI voice call. Requested text is sent to the voice provider, which may vary pronunciation or phrasing. It reads up to five text messages from the latest 50 Discord posts per request, skipping Kimaki status footers and attachment-only posts. Remaining text stays in memory for the call. Use “summarize” for a brief report instead.
- “Create a project called Orchard.” Creates a new folder and registers its Discord channel with Kimaki.
- “Link the existing folder Orchard.” Registers that folder without creating a new one.
- “Create a project called Orchard and build a landing page.” Registers the project, then starts a thread with the requested task. If the task is blocked, the project still exists.
- “Start another thread in Orchard to research competitors.” Starts a thread in an existing project. An unknown project name never creates a folder implicitly.

Voice creates and links visible folders directly under `~/projects` on the Kimaki host. Set `THREADDECK_VOICE_PROJECTS_DIR` to an absolute directory before launching the backend to change this location. For linking, say the exact folder name. Voice skips symbolic links and refuses to register subfolders of existing projects. If multiple Discord servers are configured or you need a different location, use **Add project or channel** (Ctrl+J). If registration is uncertain, check the folder and Discord channel before trying again.

Ask “What is running?” or “What did the search thread last report?” Say “this” for the selected thread and “that” for the previously resolved one. Clear instructions like “Ask this thread to check cold starts” submit immediately, interrupting and redirecting a running agent just like Send in chat. Say “Queue a test run for this thread” to wait until the current work finishes. If the target is unclear, answer the follow-up in your own words. Resolve pending input or permissions manually. The target label opens the linked thread once it appears in inventory.

Voice requires the project's OpenAI OAuth integration to resolve to the ChatGPT Codex endpoint. New sessions use an explicit OpenAI default or `openai/gpt-6.3-astra` for Automatic. Unknown, unsupported or metered routes are blocked. If delivery is uncertain, inspect the thread before issuing a new request. Voice checks the original receipt and never automatically submits again. A completion needs an answer correlated with the published prompt. Ending a call cancels tracking but does not cancel accepted work.

## Troubleshooting and rollback

For failed handoffs, `voice-actions.json` in the ThreadDeck data directory records the last 100 routing events from the current backend runtime, with timestamps, operation names and outcomes only. It does not contain audio, transcripts, prompts, project names or thread titles. An uncertain submission blocks resending to that destination until reconciled, but a separate request can still reach another thread. Voice accepts the same 50,000-character prompt limit as chat.

If setup fails, check desktop microphone permissions and device selection, then refresh the ChatGPT sign-in. For unavailable status, check ThreadDeck's connection and inventory freshness. For missing submissions verify the active bridge version and selected model. To roll back, disable Voice in Plugins, close the client and remove the optional `threaddeck-voice.exe` if desired. Keep the shared WebView2 loader, Calendar, recording helper and Kimaki installation. Voice requires no Discord voice participant; ordinary linked chat still uses the Discord bridge.
