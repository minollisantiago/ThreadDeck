# ThreadDeck voice proof — issue 5

Run `node scripts/voice-proof/host.mjs --open` from the WSL checkout (Node 24, prepared Kimaki 1.4.0 fork, current OpenCode ChatGPT login). Without `--open`, open the printed private address in a local browser. The link grants access to this test; don't share it. The page removes the fragment after opening, so reopen the original link or restart the command instead of refreshing. Ctrl+C stops the host.

1. Use headphones. Select **Start call** and allow the microphone. Wait for a greeting.
2. Ask it to count slowly. Interrupt it with “How many coding sessions are running?” Check for **Lookup verified** and listen for the reply. Only aggregate counts are returned to the voice agent. Verify that the interruption feels natural.
3. Toggle Mute. End during playback, then try cancelling during connection. Verify the mic indicator clears and playback stops. Ctrl+Shift+Space toggles the call while the page has focus. One call at a time, up to ten minutes.

This is an isolated browser harness, not the Rune plugin. The loopback host checks the browser origin, host and launch capability. Each call runs in a disposable process loading the prepared fork's voice libraries. A 48 kHz audio worklet replaces the Discord participant; Kimaki handles the subscription connection and delegation. The only tool is a fixed read-only session query. The worker excludes API keys from its environment and removes the built-in search tool. No local audio or transcript files are produced. OpenAI receives call audio and delegation context. The running bot is not restarted.

## Evidence, 2026-12-28

- Node 24.22.0 / Linux WSL, Windows speech synthesis, Playwright 1.64.1 Chromium. Windows could also load the WSL page over loopback.
- With no API key in the worker, Kimaki connected in 2.83 seconds in one live run. Two synthetic prompts were sent, the second during output. The real session query completed, the tool agent returned a result to the call, and non-silent audio arrived afterwards. Lookup confirmation to delegation return took 0.89 seconds in this sample. The browser separately received a real greeting with a synthetic microphone; mute disabled the input track and hangup ended it.
- `node --test scripts/voice-proof/call.test.mjs` exercises the call boundary offline. A separate browser run with a dummy API key and missing login failed closed. A simulated rejection is not evidence of provider billing. No account invoice was inspected. The private route may change.
- The operator tested the two-way call on the desktop and confirmed it worked.
