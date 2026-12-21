import { useId, useLayoutEffect, useRef } from 'react'
import { createPortal } from 'react-dom'
import { pinnedThreadLimit } from '../lib/thread-window'
import { Button } from './ui/button'
import './pin-limit-dialog.css'

export function PinLimitDialog({ close }: { close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null), button = useRef<HTMLButtonElement>(null)
  const titleId = useId(), descriptionId = useId()
  useLayoutEffect(() => {
    const panel = dialog.current, previous = document.activeElement
    panel?.showModal(); button.current?.focus({ preventScroll: true })
    return () => { panel?.close(); if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true }) }
  }, [])
  return createPortal(<dialog ref={dialog} className="pin-limit-dialog" aria-labelledby={titleId} aria-describedby={descriptionId} onCancel={event => { event.preventDefault(); close() }} onKeyDown={event => {
    event.stopPropagation()
    if (event.key === 'Tab') { event.preventDefault(); button.current?.focus() }
  }}>
    <h2 id={titleId}>Pin limit reached</h2>
    <p id={descriptionId}>You can pin up to {pinnedThreadLimit} sessions per project/channel. Unpin a session in this project before pinning another here. You can still pin sessions in other projects or find any session in search.</p>
    <div className="pin-limit-actions"><Button ref={button} onClick={close}>Got it</Button></div>
  </dialog>, document.body)
}
