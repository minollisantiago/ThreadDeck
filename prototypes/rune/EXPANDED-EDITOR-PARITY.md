# Expanded editor source presentation

Reference: Electron `src/chat/composer.tsx` uses CodeMirror `basicSetup`, Markdown,
line wrapping and its default highlight style. Its theme sets 14px text, 1.9 line
height, 20px vertical padding, transparent gutters, 35% row active backgrounds,
an accent caret and 18% accent selections.

The Rune expanded composer now adds:

- A non-selectable, accessibility-hidden logical line-number gutter. Wrapped
  continuation rows have no repeated number; blank and trailing lines count.
- An active source-line band spanning soft continuations, including empty lines.
  Native selections suppress it, like CodeMirror's default active-line extension.
- Source-only Markdown heading/strong/emphasis/link/strike presentation, plus
  default separator, URL and HTML token colors. Inline/fenced code stays literal.
- A shared scroll viewport for text and gutter. Source-line heights use Rune's
  text measurer with the same style, spans and available width as the native field,
  including width changes and temporary IME display text.

The original TextEdit, stable field key, clipboard, draft persistence, selections,
undo, Vim engine, native IME and guarded submit routes are unchanged. Gutter digits
never enter authored text, accessibility text or copied selections. Syntax parsing
is capped at 128 KiB and 32,768 parser events; the full draft remains editable.
During IME preedit syntax decorations pause rather than styling uncommitted bytes.
The per-runtime source/width cache avoids reparsing and reshaping on caret moves.

## Verification and limits

`scripts/verify-chat.py --editor-only` exercises native Windows dark/light and
125% scale, Markdown wrapping, empty-line geometry, select-all, long-draft caret
reveal/scrolling, Ctrl+Home, compact restoration and no prompt/upload dispatch.
Unit coverage checks bounded UTF-8 ranges, literal code and styled wrap geometry.

Rune now includes fold controls, HTML completion and matching-bracket
decorations (`editor_folds.rs`, `editor_completion.rs`, `editor_presentation.rs`).
Matching brackets and inserting closing brackets are separate behaviors.

## Expanded editor and Vim audit — 2026-12-24

Compared the CodeMirror extensions from Electron `d30ddab` in Chromium with
the focused Rune composer at `bfd8045` (preview `ffeb11e` uses the same input
router). Each case used a fresh synthetic draft. Offsets below are zero-based;
all examples are ASCII. These observations record gaps, not passing tests.

1. **Selection loss in Normal mode — fixed after audit.** Start with `one two three`
   and select `two` (anchor 4, head 7). CodeMirror enters Visual mode; `x` or
   `d` leaves `one  three`. With the same native selection in Rune, `x` leaves
   `one twothree` (deletes the following space), and `d` collapses the selection
   and waits for a motion. The original import retained only the moving endpoint.
   Also, hiding the active-line highlight removed the input's parent during a
   drag, so Rune dropped pointer capture after the first selected character.
   The field now keeps its parent, and single native selections show Visual mode
   immediately. The next modal key imports both endpoints, converting the upper
   boundary to an inclusive Unicode cursor. Insert/Replace retain native editing.
   `python3 prototypes/rune/scripts/verify-chat.py --vim-selection` checks both
   4→7 and 7→4 on Windows DX12, persisted ranges, block position, `x`, `d`, undo,
   `yp` and Escape. Physical mouse acceptance is separate.
2. **Wrapped-line navigation — fixed after audit.** Repeat `alpha beta gamma ` 18 times, then append
   a newline and `END`. From offset 0, `j` reached the next logical line (307)
   in both editors. CodeMirror's `gj` moved to the next visible row and `g$`
   to the end of the first visible row. Rune's `gj` jumped to 307 and `g$` to
   99. The fixed terminal viewport could not represent soft wraps. Screen motions
   now use Rune's shaped rows at the live editor width, including Markdown styles.
   `gj`, `gk`, `g0`, `g^` and `g$` follow displayed rows; `j` follows logical
   lines. Native tests cover resize, Unicode, blank rows, Visual and operator
   ranges. `python3 prototypes/rune/scripts/verify-chat.py --vim-wrap` checks
   cursor geometry, persisted offsets, counts, deletion and undo at two widths.
3. **Paired insertion — fixed after audit.** Typing `(` in plain mode or `i(`
   from Vim Normal now produces `()` with the caret inside. Single-caret plain
   and Vim Insert editing pair parentheses, brackets, braces and single/double
   quotes, wrap selections and skip generated closers. Backspace removes empty
   pairs. Compact, multi-caret and Replace editing retain native behavior.
   `python3 prototypes/rune/scripts/verify-chat.py --editor-pairs` verifies both
   editors on Windows; native checks also cover reverse Unicode selections,
   literal clipboard and IME input, and undo.
4. **Macro playback — fixed for local editing.** On two lines `ab` and `cd`,
   `qaxqj@a` now produces `b` and `d`. Use `qa` to record, `q` to stop, `qA`
   to append, `@a` to play and `@@` to repeat. Counts apply to playback; `u`
   undoes the invocation. Recordings live only in this editor. Limits: 256 keys
   per named register, 100 repetitions and 1024 replayed keys per invocation.
   Nested calls, command/search prompts and unrecordable native changes discard
   the recording. Playback feeds only the local Vim engine, never app shortcuts.
5. **Dot-repeat caret — fixed after audit.** `ciwX<Esc>j0.` on `one two` and
   `three four` produces `X two` and `X four`, with the final caret at 6 in
   both clients. The following `x` removes `X` instead of the adjacent space.
   `python3 prototypes/rune/scripts/verify-chat.py --vim-replay` checks both
   replay paths, the recording indicator, paired insertion, undo and refusals.

Controls: keyboard Visual deletion (`vllld` on `one two three`) and committed
search (`/two<Enter>` on `one two two`) agreed. Rune also paints incremental
regex matches without moving the caret before submission. The Windows probes
used disposable state, with no prompt submissions or uploads. Real coding,
physical IME and screen-reader acceptance remain separate checks.
