# Composer model and variant menus

The model picker is now a composer-local panel, using the same surface, rule,
10px panel radius, 6px option radius, compact typography and list treatment as
the inline slash menu. It sits immediately above the chat input at its width,
without the old centered dialog or dark full-window scrim.

This is an intentional design variation requested by the user, not a claim that
Electron's centered model dialog has this layout or motion. Entrance rises 10px
and fades over 180ms using the existing workspace ease-out curve; dismissal uses
120ms. Rune's reduced-motion preference disables the transition.

- Both model and variant/effort menus retain an initially focused search field.
- Model search matches display name, provider and model ID. Variant search
  matches the selected model's variant names, including Default variant.
- Up/Down move the active option; Enter or a click changes only the local
  selection. Apply to session remains an explicit action. Tab reaches the
  action buttons. Escape/outside click cancels and returns focus to the trigger.
- Current/pending choices are visible with a checkmark and selection summary.
  Choosing the same model does not reset its existing variant; choosing another
  model resets the pending variant to Default, as before.
- Loading, retry, empty results and missing-current-model states are retained.
  Long option lists scroll independently. Model-menu and slash suggestions do
  not open on top of each other.
- Slash model/effort invocations open this same panel. Existing catalog
  validation, stale/draft/uncertain-delivery guards and explicit control
  submission are unchanged. Search, highlighting and dismissal never submit a
  prompt, interrupt the agent or apply a model automatically.

The preview is built from committed source plus only this scope, excluding
unfinished Vim/research changes. Continuing the manual-testing workflow, no
Windows visual acceptance or automated test suite is run for this UI pass.
Native rendering, animation and small-window behavior remain for manual review.
