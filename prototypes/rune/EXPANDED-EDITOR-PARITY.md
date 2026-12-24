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

1. **Selection loss in Normal mode — fix first.** Start with `one two three`
   and select `two` (anchor 4, head 7). CodeMirror enters Visual mode; `x` or
   `d` leaves `one  three`. With the same native selection in Rune, `x` leaves
   `one twothree` (deletes the following space), and `d` collapses the selection
   and waits for a motion. `yp` also differs. `Editor::import` in `vim_editor.rs`
   sets only the leader at `edit.focus` outside Insert mode. A fix needs to
   convert both endpoints of native half-open ranges to inclusive Vim ranges,
   preserving direction, Unicode boundaries, Escape, undo and registers.
   The Windows DX12 drag probe also exposed a separate range issue: dragging
   across columns 4→7 and 7→4 persisted 4→5 and 7→6 respectively. Check the
   actual selection before testing the operator. These were scripted gestures;
   confirm with a physical mouse as part of Windows acceptance.
2. **Wrapped-line navigation.** Repeat `alpha beta gamma ` 18 times, then append
   a newline and `END`. From offset 0, `j` reached the next logical line (307)
   in both editors. CodeMirror's `gj` moved to the next visible row and `g$`
   to the end of the first visible row. Rune's `gj` jumped to 307 and `g$` to
   99. `Editor::key` supplies a fixed 100×30 viewport with wrapping disabled.
   Compare row boundaries after resizing, not fixed character counts across fonts.
3. **Paired insertion.** On an empty draft, typing `(` in plain mode or `i(`
   from Vim Normal produced `()` with the caret inside in CodeMirror, but only
   `(` in Rune. Check overtyping, paired backspace, undo and IME before adding it.
4. **Macro playback.** On two lines `ab` and `cd`, `qaxqj@a` produced `b` and
   `d` in CodeMirror. Rune reported unavailable commands; the direct `x` changed
   the first line to `b`, but the second stayed `cd`. Any future replay must be
   bounded and restricted to local edits; never route it through app shortcuts.
5. **Dot-repeat caret.** `ciwX<Esc>j0.` on `one two` and `three four` produced
   `X two` and `X four` in both, with the final caret at 6 in CodeMirror and 7
   in Rune. Verify the next edit as well as final text.

Controls: keyboard Visual deletion (`vllld` on `one two three`) and committed
search (`/two<Enter>` on `one two two`) agreed. Rune also paints incremental
regex matches without moving the caret before submission. The Windows probes
used disposable state, with no prompt submissions or uploads. Real coding,
physical IME and screen-reader acceptance remain separate checks.
