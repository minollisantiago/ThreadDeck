import { useLayoutEffect, useRef, useState } from 'react'
import { Keyboard, X } from 'lucide-react'
import './keyboard-shortcuts.css'
import { CommandReference } from './command-reference'

export function KeyboardShortcuts({ workspace, threadId, close, restoreFocus }: { workspace: boolean; threadId?: string; close: () => void; restoreFocus: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const [section, setSection] = useState<'keys' | 'commands'>('keys')
  useLayoutEffect(() => {
    const panel = dialog.current!
    panel.showModal()
    return () => { panel.close(); restoreFocus() }
  }, [restoreFocus])
  const groups = [
    { title: 'Navigation', shortcuts: [
      ...(workspace ? [
        ['Ctrl / ⌘ K', 'Find a session by title or project. Press again to switch to message history and back.'],
        ['Ctrl / ⌘ N', 'Choose a project for a new session'],
        ['Ctrl / ⌘ Shift N', 'New session in the currently selected project'],
        ['Ctrl / ⌘ J', 'New channel / discover projects'],
        ...(window.threaddeckDesktop ? [['Ctrl Tab', 'Open the session finder (desktop)']] : []),
      ] : []),
      ['Space, Space', workspace ? 'Find a session, outside text fields and controls' : 'Search conversation history, outside text fields and controls'],
      ['↑ / ↓ · Enter', workspace ? 'Choose a session, history result or new session project' : 'Open a history result in Discord'],
    ] },
    ...(workspace ? [{ title: 'Recording and calls', shortcuts: [
      ...(window.threaddeckDesktop ? [
        ['Ctrl R', 'Record an audio prompt. Press again to stop and attach without sending. In the Vim editor, Ctrl+R stays with Vim.'],
        ['Ctrl Shift R', 'Record a screen prompt (Windows desktop with recorder installed)'],
      ] : []),
      ['Ctrl / ⌘ Enter', 'Finish and send a live or paused recording. Queues if the agent is working.'],
      ['Ctrl / ⌘ Shift Space', 'Start or end a live call with the Voice plugin enabled'],
    ] }, { title: 'Drafting', shortcuts: [
      ['Ctrl / ⌘ P', 'Focus the composer'],
      ['Ctrl / ⌘ P, then P', 'Expand or restore the Markdown editor'],
      ['Ctrl / ⌘ Enter', 'Send now (interrupts a working turn), from the composer'],
      ['Ctrl / ⌘ Shift Enter', 'Queue the prompt, from the composer'],
      ['Ctrl / ⌘ V', 'Paste an image into the prompt as an attachment'],
      ['Esc', 'Leave the composer, or return to Normal mode in Vim'],
    ] }, { title: 'Commands and models', shortcuts: [
      ['/', 'Show commands and skills at the start of a prompt'],
      ['↑ / ↓ · Tab or Enter', 'Choose and insert a command or skill without sending'],
      ['↑ / ↓ · Enter', 'Choose and apply a model or variant in the picker'],
      ['Esc', 'Dismiss the picker'],
    ] }] : []),
    { title: 'Sidebar', shortcuts: [
      ['/', 'Focus the sidebar filter from outside a text field'],
      ['Esc', 'Clear and leave the filter'],
      ['Shift F10 / Menu', workspace ? 'Open actions for the focused session or schedule' : 'Open actions for the focused session'],
      ['↑ / ↓ · Home / End', 'Move through actions or jump to the first or last one'],
      ...(workspace ? [['← / →', 'Resize the sidebar when the divider has focus']] : []),
    ] },
    { title: 'Dialogs and previews', shortcuts: [
      ['Esc', workspace ? 'Close a dialog, menu or sidebar drawer, or return from the conversation manager or HTML preview' : 'Close a dialog, menu or the conversation manager'],
      ['Tab / Shift Tab', 'Move between controls in a dialog'],
      ...(workspace && window.threaddeckDesktop?.openAppPreview ? [['↑ / ↓ · Enter', 'Select a recent URL in the App Preview address bar']] : []),
    ] },
  ]
  return <dialog ref={dialog} className="keyboard-shortcuts" aria-labelledby="keyboard-shortcuts-title" onKeyDown={event => { if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close() } }} onCancel={event => { event.preventDefault(); close() }} onClick={event => { if (event.target === dialog.current) close() }}>
    <header><Keyboard aria-hidden="true" size={18} /><h2 id="keyboard-shortcuts-title">Keyboard shortcuts</h2><button autoFocus aria-label="Close keyboard shortcuts" onClick={close}><X size={18} /></button></header>
    {workspace && <div className="keyboard-reference-sections" role="group" aria-label="Help section"><button aria-pressed={section === 'keys'} onClick={() => setSection('keys')}>Keybinds</button><button aria-pressed={section === 'commands'} onClick={() => setSection('commands')}>Commands & skills</button></div>}
    <div className="keyboard-reference-content">{section === 'commands' ? <CommandReference key={threadId} threadId={threadId} /> : <><div className="keyboard-shortcuts-body">{groups.map(group => <section key={group.title}><h3>{group.title}</h3><dl>{group.shortcuts.map(([keys, description]) => <div key={keys}><dt><kbd>{keys}</kbd></dt><dd>{description}</dd></div>)}</dl></section>)}</div>
    {workspace && <footer>Vim navigation applies only inside the expanded editor when Vim is enabled.</footer>}</>}</div>
  </dialog>
}
