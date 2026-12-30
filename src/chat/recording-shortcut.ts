import { useEffect, useEffectEvent } from 'react'

// These combinations belong to Reload / Hard Reload in ordinary browser tabs.
export function useRecordingShortcut(kind: 'audio' | 'screen', action: () => void) {
  const run = useEffectEvent(action)
  useEffect(() => {
    if (!window.threaddeckDesktop) return
    const shortcut = (event: KeyboardEvent) => {
      if (!event.ctrlKey || event.altKey || event.metaKey || event.shiftKey !== (kind === 'screen') || event.code !== 'KeyR') return
      if (event.defaultPrevented || event.repeat || event.isComposing || event.getModifierState('AltGraph')) return
      if (document.querySelector('dialog[open], [popover]:popover-open, [role="menu"], .chat-manager.drawer[data-open="true"], .slash-picker')) return
      const target = event.target
      if (target instanceof HTMLElement) {
        if (target.closest('input,textarea,select,[contenteditable]') && !target.closest('.chat-composer')) return
        if (kind === 'audio' && target.closest('.cm-content') && target.closest('.chat-composer')?.querySelector('.chat-vim-mode')) return
      }
      event.preventDefault()
      event.stopPropagation()
      run()
    }
    window.addEventListener('keydown', shortcut, true)
    return () => window.removeEventListener('keydown', shortcut, true)
  }, [kind])
}
