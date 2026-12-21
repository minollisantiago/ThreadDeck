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

This matches the source presentation rather than embedding CodeMirror: full
CodeMirror language plugins, fold controls, completion and matching-bracket
decorations are not claimed. Actual human coding, mixed-monitor DPI, IME and
screen-reader speech acceptance remain separate checks.
