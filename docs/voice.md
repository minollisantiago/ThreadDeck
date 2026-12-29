# Voice Hub · desktop pilot

Use **Plugins → Voice Hub → Enable Voice**. Enabling only saves the setting. Start, cancel or end with the sidebar control or **Ctrl+Shift+Space**. Mute leaves playback on. Hang up before recording an audio note. A dropped connection never redials.

## Setup

- Use the prepared Kimaki 1.4.0 fork (`npm run kimaki:prepare`), a working ChatGPT sign-in in OpenCode, and a microphone. Preparation does not restart a running bot. The **running** Kimaki process must use the updated fork for voice submissions and job results. An older bridge cannot submit voice work. Restart into the prepared version when it is safe to interrupt the bot.
- Build the client and restart the ThreadDeck backend. For Rune, build Windows binaries with `prototypes/rune/build-windows.sh` and ship `threaddeck-voice.exe` and `WebView2Loader.dll` beside the executable. The call helper uses a temporary WebView2 profile. Allow microphone access for desktop apps in Windows. Keep loopback forwarding to WSL available.
- Calls use Kimaki's private ChatGPT subscription integration. Availability, limits and entitlement can change. There is no API key or alternate voice route. A connected call is not a billing statement. Audio goes to OpenAI during calls; linked titles, short report excerpts and requests can enter the conversation. Voice stores no audio files or local conversation transcripts. Confirmed coding prompts are ordinary published, durable linked work.

## Try it

Ask “What is running?” or “What did the search thread last report?” Say “this” for the selected thread and “that” for the previously resolved one. Clear instructions like “Ask this thread to check cold starts” or “Start a session in ThreadDeck to investigate search” submit immediately. If the target is unclear, answer the follow-up in your own words. Busy targets use the queue. Resolve pending input or permissions manually. The target label opens the linked thread once it appears in inventory.

Voice requires the project's OpenAI OAuth integration to resolve to the ChatGPT Codex endpoint. New sessions use an explicit OpenAI default or `openai/gpt-6.3-astra` for Automatic. Unknown, unsupported or metered routes are blocked. If delivery is uncertain, inspect the thread before issuing a new request. Voice checks the original receipt and never automatically submits again. A completion needs an answer correlated with the published prompt. Ending a call cancels tracking but does not cancel accepted work.

## Troubleshooting and rollback

If setup fails, check desktop microphone permissions and device selection, then refresh the ChatGPT sign-in. For unavailable status, check ThreadDeck's connection and inventory freshness. For missing submissions verify the active bridge version and selected model. To roll back, disable Voice in Plugins, close the client and remove the optional `threaddeck-voice.exe` if desired. Keep the shared WebView2 loader, Calendar, recording helper and Kimaki installation. Voice requires no Discord voice participant; ordinary linked chat still uses the Discord bridge.
