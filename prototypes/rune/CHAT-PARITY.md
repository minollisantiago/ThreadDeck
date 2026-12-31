# Native chat parity

First-pass status. Checked items are implemented, not a claim of pixel-identical
rendering. Keep Electron intact and never add inert buttons for missing workflows.

## 1. Header

- [x] Project badge, truncated title, verified status and stale fallback.
- [x] Acknowledged copy link, Discord action, tooltips and keyboard focus.
- [ ] Exact locale/platform typography and narrow-window comparison.

## 2. Transcript layout

- [x] 800-point content measure, 32-point avatar rail and 16-point gap.
- [x] Group continuations by author ID without merging stable virtual rows.
- [x] Separate local operator prompts, queued labels and stripped bot wrapper.
- [x] Selected Discord profile only for local/matching authors; other initials.
- [x] Approved Hush silhouette, verified working label, timestamps and edits.
- [x] Hush eye/tilt motion: source 4.6-second keyframes, native transforms and
      Reduced Motion calm pose; no application-state animation loop.
- [ ] Exact locale-matched timestamp formatting.

## 3. Message content

- [x] Body/headings, strong text, inline code, lists, rules, tables and quotes.
- [x] Code/diff cards with copy controls and completed-response text copy.
- [x] Clipboard acknowledgement, failure feedback and stale-callback guards.
- [x] Selectable streaming text, wide-content scrolling and safe HTTP(S) links.
- [x] Known Discord conversation links navigate internally.
- [x] Published-Markdown copy includes nested text, separators and embed fields.
- [ ] Exact source syntax palette and quote silhouette/margins. Media URLs stay
      excluded from copy, matching the renderer's published-Markdown serializer.

## 4. Attachments and rich content

- [x] File cards, size, native preview and Open attachment action.
- [x] Lazy bounded inline image thumbnails, loading/failure/size-limit fallbacks.
- [x] Enlarged modal preview, Escape, focus restoration and decode error display.
- [x] Staged attachment chips with removal controls.
- [x] Discord embed cards, accent containers, separators and interaction fallback.
- [x] Cached embed imagery only from allowlisted Discord proxy hosts; no original
      website tracking images. Attachment-backed media is deduplicated.
- [x] Native Save dialog with cancellation, completion/error feedback and a
      50 MiB download cap. Never overwrites existing destinations; Open attachment
      remains available for larger files or browser-managed downloads.

## 5. Compact composer

- [x] Source-derived width, gutters, box, input type, toolbar and focus border.
- [x] Auto-growth (62–180 points), internal scrolling and activity indication.
- [x] Attachment, Send, explicit Queue and keyboard shortcuts.
- [x] Upload/limit feedback and outgoing prompts in transcript delivery states.
- [x] One-shot IDs, uncertain-delivery lock, journal and non-destructive restore.
- [x] Native outgoing Markdown rendering with selectable source-preserving text.

## 6. Conversation states and reading

- [x] Empty workspace, empty thread, loading skeleton and unavailable history.
- [x] Reconnect, stale warning and stale-history submission gate.
- [x] On-demand conversation find, paginated history and stable message reveal.
- [x] Floating Jump to latest and existing reading/tail-follow protection.
- [x] Whole-response unread divider and automatic re-entry for appended/edited
      published messages, with bounded saved checkpoints and read-time fallback.
- [x] Per-thread scroll restoration and measured prepend anchoring (message ID
      plus sub-row offset, not estimated cumulative row heights).
- [x] Bounded in-memory reading cache: eight threads, 5,000 rows/16 MiB per saved
      thread and 32 MiB total accounted content. Cache eviction falls back to latest.
- [x] Discord fallback action directly inside the history error banner.

## 7. Later functional parity

- [x] Capability-gated Stop with confirmation and backend acknowledgement.
- [x] Searchable model/thinking picker; journaled control submissions preserve drafts.
- [x] Searchable command/skill picker, typed invocation routing and model-control aliases.
- [x] Automatic inline slash-popup activation without taking composer focus;
      arrow selection, Tab/Enter completion and Escape dismissal. Explicit
      searchable picker remains available; selection never sends a prompt.
- [x] Expanded native editor and Back to chat / Ctrl P, P transitions, preserving
      the draft and measured conversation reading position.
- [x] Private persistent drafts, caret/selection, restored-file warnings and
      cross-window revision conflicts with explicit Reload / Keep controls.
- [x] Native drag/drop files and clipboard-image paste, bounded uploads and
      ordinary text-paste preservation.
- [x] Capability-gated durable uploaded-audio prompt selection, explicit Send/Queue
      transcription intent and uncertain-delivery protection.
- [x] Explicit published-audio playback in a separate trusted local-only companion;
      lazy media load, pause, seek, 1/1.5/1.75/2×, volume/mute, published waveform,
      duration, retry/download errors. Opening another player closes the prior host
      across windows in this process; closing the native preview or Escape releases
      the owned host. No microphone permission or app/backend IPC in the player.
- [x] Published-audio Use as prompt: capability-gated, explicit bounded download and
      newly protected upload; never reuse Discord attachment IDs as upload IDs,
      never transcribe/send until separate Send/Queue, preserve draft intent.
- [x] Microphone recording/finalization/preview/protected upload and failed-upload retry.
- [x] Safe rendered HTML preview, pinning and detached windows.
- [ ] Complete expanded-composer Vim parity: native mature-engine core and persisted
      on/off control are implemented; advanced command/search/macro and block UI remain.

## 8. Verification

- [x] Dark/light transcript captures from synthetic native D3D12 fixtures.
- [x] Actual renderer capture and computed styles with matching fixture messages
      (`scripts/capture-chat-reference.mjs`). JetBrains Mono verified via CDP.
- [x] Group identity, operator boundaries, clipboard guards and editor-growth tests.
- [x] Native regression coverage for sends/queues, journals, previews, stale states,
      search, profile, appearance and sidebar motion unit tests.
- [ ] Exact pixel parity across all hover/focus/loading/error/selection states.
- [ ] Real coding-conversation validation with a human (no real prompts sent by tests).

Current source/native differences: timestamp locale (24-hour native versus source
browser locale), minor header/vertical spacing, platform font rasterization,
native explicit Queue action, and the missing workflows/content marked above.

## 9. Published-audio boundary and verification

The new `threaddeck-audio-player.exe` serves only a fixed trusted player document
and bounded media bytes received over stdin. It never renders attachment HTML,
accepts arbitrary URLs, exposes native IPC, or receives backend ports, local file
paths, draft state or upload IDs. This is distinct from the untrusted static HTML
companion: its JavaScript prohibition and exact one-document firewall are unchanged.
Audio uses its own exact two-resource firewall installed before navigation, denies
permissions/popups/downloads, and uses a fresh temporary InPrivate profile.
The renderer does not fetch media before an explicit Play. The parent fetches only
after Preview audio, using the existing validated published-attachment route, no
redirects and a 50 MiB byte cap. Unsupported codecs keep retry/download fallback.
The allowlist matches `shared/audio.ts`, including explicit MIME precedence.
Byte-range/Content-Length responses are necessary: the actual Windows test caught
duration decoding working while seeking silently reset to zero without them.

`scripts/verify-playback.mjs` exercises real Windows WebView2 WAV and WebM/Opus
decoding with silent generated audio, real keyboard play/seek, pause/speed/volume,
waveform, light/dark rendering, malformed/hostile input, speculative network denial,
Escape and input-EOF shutdown. It never opens a microphone. Other allowlisted
codecs are runtime-dependent and are not claimed independently decoded by this test.
`scripts/verify-chat.mjs --playback-only` verifies the real Rune fetch/acknowledgement,
missing-companion and bounded/MIME/error/late-close paths using temporary state and
synthetic loopback attachment bytes. Neither suite transcribes, uploads or submits.
Separate-window player placement intentionally differs from Electron's inline UI;
this is functional progress, not full audio or visual replacement acceptance.

Forwarding uses only the current validated thread/message/attachment route, ignores
remote attachment URLs, rejects redirects/non-200/empty/over-10-MiB data before an
upload, and allocates the existing transactional upload-reference guard for its
new upload. It does not fetch/upload while rendering a card. Unsupported capability,
stale data, an existing audio prompt, ten files, unresolved delivery or draft conflict
block the action. Upload completion belongs to the original draft, not whichever
conversation is subsequently selected. Explicit audio intent survives capability
loss while uploading; Send/Queue validation then refuses instead of silently
submitting an ordinary attachment. Unacknowledged uploads retain conservative guards;
restart never repeats the fetch, upload or prompt. Native `--forward-only` synthetic
checks cover strict acknowledged upload IDs/metadata, one selected audio, separate
Send/Queue with durable-before-POST journals, unsupported restart, redirects/errors,
both reported and actual byte limits, empty data and lost-upload-ack restart.

## 10. Trusted recording companion boundary

`threaddeck-audio-recorder.exe` is a distinct fixed trusted document, not a mode
of the untrusted HTML renderer or microphone-free player. Its exact one-document
request firewall is installed before navigation. CSP denies network, frames,
objects and forms; only blob media previews and its fixed nonce script are allowed.
There is no backend port, draft/upload identity, URL, path or arbitrary HTML input.
Only a one-byte theme enters stdin; EOF, Escape or window close destroys the host.
Only explicit Start recording arms a single microphone permission request, using
WebView2's default permission prompt; all other permission kinds are denied.
The temporary InPrivate profile is removed on orderly exit.

The fixed UI supports pause/resume, a real disconnected signal analyser, 300 active
seconds excluding pauses, a 10 MiB bound, track/context release and cancellation
generation guards. Finish releases capture and offers a local blob preview.
Separate Attach transfers one bounded recording using strict sequenced IPC into
the helper and length-prefixed metadata/bytes on stdout, then exits. It has no
submission/upload capability of its own. Rune integration below owns uploads.

`scripts/verify-recorder.mjs` uses only a temporary `ThreadDeck-Rune-Verify.exe`
and generated WebAudio streams substituted before any Start click. Actual native
WebView2 tests verify WebM/Opus output, signal, keyboard start/pause/resume/finish,
paused clock, released tracks, dark/light previews, explicit bounded Attach,
denial errors, the production active-time limit, Escape/EOF and zero speculative
network sink requests. No actual microphone permission, hardware capture, upload,
transcription or agent prompt is exercised. OS permission-dialog behavior and
screen-reader speech remain human/platform acceptance work.

The composer now opens this host only with fresh files/audio-prompt capability,
no pending delivery/upload, valid draft storage, room among ten files and no
existing audio prompt. Opening the host alone never captures audio. Capture
cancels on draft/workspace navigation or connection/capability loss. Only an
explicit Attach produces a bounded validated recording in the parent. It uploads
through the existing transactional reference guard and strict uploader, then
checks UUID/name/availability acknowledgement before adding explicit
`audioPrompt:true` to the original draft. Capability loss during upload never
downgrades that intent. Cross-window draft CAS and one-shot Send/Queue journals
remain unchanged. There is no automatic transcription or submit-on-stop.

Failed/unacknowledged uploads retain the original bounded bytes in memory for
local-only player preview, explicit new protected upload retry, or discard.
Retry never repeats a prompt; an earlier uncertain upload's conservative owner
guard remains retained. Pending/retained capture blocks Send/Queue for its draft;
in-flight uploads block submission until acknowledged. Graceful close/quit and
storage cleanup refuse to discard a pending recording; Discard is disabled while
uploading. Completed recording bytes are not persisted to disk: a process crash
loses unattached bytes, but restart never recaptures/reuploads/resends. A saved
acknowledged file restores with the existing reattachment requirement.

`verify-chat.mjs --recording-only` drives the real Rune helper with generated silent
WebM bytes (no hardware/OS permission request), then verifies protected upload,
strict durable-before-POST Send/Queue, failed-byte preview/retry controls, identical
retry bytes/new owner, no send before upload ACK, original-target completion after
navigation, unsupported restart, denied/cancelled capture, missing helper and
invalid/lost ACK. Workspace unit tests, Windows cross-build and the complete
native synthetic regression pass. This is a separate-window functional recording
workflow, not Electron's inline waveform/visual parity or human mic acceptance.

## 11. Expanded-composer modal editing foundation

The expanded native field now has an independent Rust-owned Vim on/off preference,
defaulting on when absent in legacy preferences, like Electron's `threaddeck:vim`.
The compact composer remains ordinary native editing. Toggling never changes the
draft, caret/selection, files, delivery state or Electron localStorage; a failed
preference write retains the previous mode and announces the error. Escape belongs
to Vim, including repeated Normal-mode presses; Tab keeps native focus traversal.
Ctrl P, P and explicit Ctrl+Enter/Queue retain their existing app contracts.

The grammar and editing engine are pinned **modalkit 0.0.32**, not a handwritten
approximation of Vim: https://docs.rs/modalkit/0.0.32/modalkit/ . Operators, counts,
motions, text objects, registers, yank/paste, character/line Visual editing,
insert/replace and dot-repeat use that engine. All mutations still enter the
existing native TextEdit/private draft CAS path. Unicode byte/character mapping
keeps native selections valid; an engine-only trailing newline never enters a
draft. Native clipboard/IME text imports as a local edit without discarding
modal undo/registers. Active composition is left to Rune. A replaced/consumed draft
resets the shadow history so `u` cannot resurrect a submitted prompt. Switching
drafts never exports another conversation's modal buffer. The engine cannot submit,
execute shell commands, open files/windows or perform filesystem completion.

The separate native command/search line now owns a window-local TextEdit, with
distinct accessible forward/backward-search and Ex names, visible focus and local
Enter/Escape guidance. Its text/selection/IME/clipboard never enter draft storage.
Enter applies the exact engine-provided search action with the engine-restored
operator/count/direction/Visual context; Escape restores the previous mode without
executing it. Regex `/` and `?`, empty-pattern reuse, `n`/`N`, operator searches and
Visual searches use modalkit, not a second homemade search grammar. Invalid regex
errors are announced without changing the draft. Command text is bounded to 4 KiB
at execution. Ctrl+Enter in this field cannot send/queue. Navigation drops the local
command buffer; it never exports stale command text into another draft.

Ex now uses modalkit's real `CommandDescription` parser with a closed local-edit
allowlist, **not** its default host-command dispatcher. `:undo`/`:u`, `:redo`/`:red`,
`:delete`/`:del`/`:d`, `:yank`/`:y`, `:join`/`:j` and `:join!` use the existing
engine buffer/history/registers. Numeric/current/last/whole-draft addresses,
offsets, comma and semicolon ranges and bare line-address navigation are supported.
All addresses/arguments validate before any selection/text changes; out-of-draft,
reversed and unsupported ranges fail closed. Shell, files, write/quit, application
commands and command chains remain refused; Enter/Ctrl+Enter never submit prompts.
No host dispatcher or external executable is present. Explicit `/pattern/` and
`?pattern?` Ex addresses,
 substitution/global, numeric/regex-key sorting, confirmation and Ex repeat are
not implemented. In particular, upstream modalkit 0.0.32's default substitution
handlers themselves return unimplemented; this integration does not claim otherwise.

Ex mark addresses now resolve through the same engine cursor store used by normal
`m`/jump commands, including named buffer/global marks, Visual marks and address
offsets. They remain editor/draft-local; missing, reversed and out-of-draft marks
fail before mutation. Marks follow the engine's text adjustments (including its
behavior when marked text is deleted/undone), not saved native byte offsets. The
host publishes the engine's sorted Visual endpoints as the conventional `<`/`>`
marks; `:` from Visual prefills `'<,'>` in the native command line. Character, line
and block selections all address full lines in Ex. Cancel never applies the range;
explicit Enter uses the existing allowlist and returns to Normal.

Local Ex delete/yank accept an optional whitespace-separated named (`a`–`z`),
append (`A`–`Z`), unnamed (`"`) or blackhole (`_`) register followed by an optional
positive line count. A leading quote on a named register is accepted too. Join
accepts only a count. These use the existing engine register/update context and
line-edit actions, not a second clipboard or text model. A count starts at the final
address of a supplied range, as in Vim, and is limited to 1–10000 and the remaining
draft lines. Full argument/range validation precedes selection/text/register changes.
Numbered-register arguments, compact `a2` syntax, clipboard/expression/file registers,
trailing commands, and counts/arguments on undo/redo are refused, not approximated.

Block Visual editing now exports real per-row native selections instead of one
flattened highlight through line endings. Unicode columns map to valid UTF-8
ranges and short rows clamp at EOL without selecting their newline. The moving
endpoint comes from the engine cursor (its selection API returns sorted endpoints,
not head/anchor). Block Insert exports the engine's follower carets, and Escape
clears secondary carets. Native copy/cut can use Rune's actual multi-selection API;
unit coverage exercises cut/import/undo, but exhaustive OS clipboard/IME behavior
is not claimed. Windows Ctrl+V remains native paste; **Ctrl+Q** is the conventional
Windows Vim alias translated into the engine's block-selection grammar in editing
modes. Mode labels now distinguish VISUAL BLOCK/LINE, SELECT BLOCK/LINE and REPLACE.

The native command/search field now has bounded window/draft-local history: plain
Up/Down recalls submitted lines matching the unfinished line's text. `/` and `?`
share search history; Ex history is separate. Down after the newest match restores
the unfinished text and selection. Recall retains native field focus and never
executes a command or changes the draft. Editing a recalled line starts a new prefix
search. Cancelled, empty and over-limit lines are not added; adjacent duplicates are
collapsed, with at most 100 entries of at most 4 KiB per history. Refused Ex commands
can be recalled but must pass the same allowlist again on explicit Enter. History is
not persisted and is dropped with the modal editor on navigation/reset/toggle.

This is **core modal editing progress, not full CodeMirror Vim parity**. Named
macros support bounded local edits and single-invocation undo (`--vim-replay`).
Nested macros and application commands are refused. Wrapped-screen motions follow
Rune's measured rows (`--vim-wrap`). Native clipboard behavior in every modal shape,
advanced Ex/incremental search/macro integration and broader IME/human
acceptance still need completion. The overall Vim backlog stays open. Repeat/count
and local text expansion have explicit bounds; ordinary editing remains available
by turning Vim off. There is no external Vim/Neovim executable or webview editor.

Verification uses only temporary state and `ThreadDeck-Rune-Verify.exe`: native
D3D12 core modes, durable modal edits, Unicode insertion, repeated Escape/focus,
visual delete/undo, persisted toggle/restart, dark/light captures, draft navigation,
command refusal and one-shot Send/consumed-draft undo. Additional native checks cover
distinct command/search input, local regex application, Escape caret/focus restoration,
Visual search/delete, command-buffer navigation isolation, light/dark command fields
and shell-command refusal even with Ctrl+Enter. Native Ex checks cover durable
line delete/undo/redo, whole-draft yank plus ordinary modal paste, Unicode range
join and invalid-range refusal. Native block checks cover dark/light row highlights,
correct moving-endpoint draft selection, rectangular delete/undo, Unicode block
Insert/follower carets and REPLACE labels. Rust tests exercise operators,
text objects/counts, dot, yank/paste, exact newlines, Unicode selection, native edit
import/undo, counted/change/Visual search, Unicode regex/repeat/direction, invalid
patterns, empty-pattern reuse, command size bounds, Ex addresses/ranges/offsets,
line edits/history/registers, pre-mutation argument/range validation, unsafe Ex refusal,
Unicode/short-row rectangles, exact native multi-selection cut/import/undo, block
Insert follower cleanup and replace labels. No real
agent prompts or actual app installation.
Command-history verification additionally covers native prefix recall, direction
sharing, unfinished-line restoration with focus in light theme, separate inert Ex
recall, explicit local replay and history isolation on draft navigation. Unit tests
cover Unicode scratch selections, edited recall, history bounds/deduplication,
cancel/empty/oversize exclusions and fresh-editor isolation. An initial native
history-restoration check caught TextEdit replacement losing focus; using native
`replace_text` preserves focus and content revision, and the same check passes.
Additional mark-address coverage verifies native named local/global ranges,
Visual prefill/focus and durable line deletion; unit checks also cover mark offsets,
missing/reversed marks, adjusted positions after insertion, remembered Visual marks,
block-to-Ex line ranges and new-editor isolation. Marks on deleted text retain the
upstream engine's adjustment/undo semantics, not an independent mark-history model.
Register/count verification covers native Unicode named-register yank/paste, count
origin at the final range address and pre-mutation out-of-draft refusal. Unit checks
also cover uppercase append, blackhole, quoted register, counted joins with/without
space, shared undo and unchanged registers on invalid/overflowing/unsafe arguments.
Native collapsed-caret groups in Insert/Replace now import in full after external
text or caret changes: native multicaret paste retains followers for the next
engine key, while pointer collapse clears stale followers even without a text diff.
This preserves the same engine undo/register store. Three regression unit tests
first reproduced lost paste followers, stale pointer followers and ignored added
Unicode carets, then passed with group synchronization. Native checks exercise the
real Rune paste path, continued modal typing, exact single undo and pointer-collapse
typing. This is not a claim of exhaustive native selection/Visual/IME-shape parity;
Normal/Visual pointer selection and active compositions still require broader audit.
Repeated-search Ex addresses (`\/` and `\?`) now resolve through the mature parser,
shared last-search register and rope regex search. They search after/before the
current line, wrap, accept offsets, and honor comma versus semicolon search origins.
Resolution does not move the draft caret or mutate registers/marks; the complete
range and arguments must validate before editing. Missing, invalid or unmatched
patterns fail closed. Explicit delimited patterns, substitute-pattern addresses
and other advanced Ex commands remain unavailable. Unit coverage includes Unicode,
same-line exclusion, forward/backward wrap, offsets, range origins and atomic
refusal; native checks cover durable Unicode deletion and missing-pattern refusal.
Native noncollapsed Insert/Replace selections now keep ordinary text replacement,
Backspace/Delete, Enter and selected/Shift navigation in Rune's own field instead
of applying Vim insertion at only the selection's moving endpoint. The next modal
key imports the native edit into the same engine undo/register store. Escape imports
all moving endpoints without deleting selected text or retaining stale block-Insert
followers. Native select-all replacement reproduced red before this fix, as did a
unit check through the actual composer key router. Regression checks cover Unicode
replacement plus exact one-step undo, Shift selection deletion/newlines, light
Replace focus and unchanged text on Escape. This does not implement arbitrary
Normal/Visual native selection semantics or claim exhaustive OS IME acceptance.
Oversized numeric Ex addresses/offsets are now refused before entering the upstream
parser: modalkit 0.0.32 otherwise panics on an overflowing `usize` parse. A regression
unit test reproduced that exact panic before the guard; tests now preserve text,
carets and named registers for oversized single/range/offset forms and verify later
editing/undo. Native Windows checks confirm announced refusal without a crash,
durable draft preservation and subsequent local editing. The guard bounds numeric
runs in the current closed local Ex grammar, which has no accepted numeric string
literals; it does not catch panics or mutate the dependency checkout.
Committed search regexes now paint native input glyph matches in both themes, using
Rune's paint-only text highlights rather than changing selections or splitting text.
Patterns come from the same engine last-search register. An exact-text/pattern cache
invalidates after native paste/IME edits too; ranges are UTF-8 byte ranges over the
actual draft, never the sentinel newline. Invalid/empty patterns and zero-width
matches do not invent highlighted characters. Painting inspects at most 4096 matches
and skips drafts over 1 MiB, with an explicit status note; navigation is unchanged.
Local `:noh`, `:nohl` and `:nohlsearch` clear painting without clearing the regex or
changing text/carets. New submitted searches, `n`/`N` and word-search actions resume
it. Unsupported ranges/bangs/arguments fail closed. Highlight state is draft/window
local and not persisted. This is committed-search painting, not incremental search.
Unit/render tests cover Unicode offsets, actual input glyph geometry in both themes,
native-text cache invalidation, invalid/zero-width/dense/oversized matches, inert clear,
repeat/word-search resumption and fresh-editor isolation. Native dark/light captures
verify two painted Unicode matches and clear/resume. Two initial full attempts failed
at unchanged recorder/player readiness checks; each companion suite passed separately,
no orphan verification processes remained, and a subsequent unchanged complete run
passed. Those failed attempts are not passing evidence; no timing/assertion was relaxed.
The Rust workspace passes 158 client + 2 recorder + 2 player + 2 HTML + 1 adapter
tests; Windows cross-build and the complete native D3D12 regression pass.
The paused/restarted earlier full attempts were interrupted, not passing evidence;
the final uninterrupted full run completed all assertions.

Local `:sort`/`:sor` now transforms a completely validated line range (the whole
draft if omitted), with stable lexical ordering, `!` reverse, `i` Unicode-lowercase
keys and `u` key deduplication retaining the first spelling. Native empty final
lines are real lines, not an engine sentinel: sorting may move that empty line;
no trailing newline is silently stripped or introduced. The existing mature Ex
parser resolves ranges/marks/repeated searches; replacement enters the same modal
buffer through blackhole native-edit import, preserving registers and one-step
undo/redo. Work is limited to drafts of 1 MiB and ranges of 10000 lines. Numeric,
regex-key and other flags, arguments and command chains refuse before mutation;
this is not complete Vim sort syntax or OS-locale collation. Unit checks cover
stable Unicode dedup/reverse, exact newlines, bounds, register preservation,
atomic refusal and shared undo/redo. Native dark/light checks cover durable range
sorting, exact undo and unsupported-flag refusal without delivery. The first new
light fixture clicked the theme button after focusing the editor, so subsequent
keys correctly did not edit; moving that fixture-only theme selection before
composer focus fixes the test without changing product input routing or pacing.
