import { useLayoutEffect, useRef, type ReactNode } from 'react'
import { createPortal } from 'react-dom'

export function SidebarContextMenu({ x, y, close, label, children }: {
  x: number; y: number; close: (restoreFocus?: boolean) => void; label: string; children: ReactNode
}) {
  const menu = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const panel = menu.current
    if (!panel) return
    const rect = panel.getBoundingClientRect()
    panel.style.left = `${Math.max(8, Math.min(x, window.innerWidth - rect.width - 8))}px`
    panel.style.top = `${Math.max(8, Math.min(y, window.innerHeight - rect.height - 8))}px`
    panel.querySelector('button')?.focus()
    const dismissOutside = (event: Event) => { if (event.target instanceof Node && !panel.contains(event.target)) close() }
    const dismiss = (event: Event) => { if (event.target !== panel) close() }
    const keydown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(true) }
      if (event.key === 'Tab') close()
      if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) {
        event.preventDefault()
        const items = [...panel.querySelectorAll<HTMLElement>('[role="menuitem"]')], index = items.indexOf(document.activeElement as HTMLElement)
        const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1 : (index + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length
        items[next]?.focus()
      }
    }
    document.addEventListener('pointerdown', dismissOutside)
    document.addEventListener('contextmenu', dismissOutside)
    document.addEventListener('focusin', dismissOutside)
    document.addEventListener('keydown', keydown, true)
    window.addEventListener('resize', dismiss)
    window.addEventListener('scroll', dismiss, true)
    return () => {
      document.removeEventListener('pointerdown', dismissOutside)
      document.removeEventListener('contextmenu', dismissOutside)
      document.removeEventListener('focusin', dismissOutside)
      document.removeEventListener('keydown', keydown, true)
      window.removeEventListener('resize', dismiss)
      window.removeEventListener('scroll', dismiss, true)
    }
  }, [x, y, close])
  return createPortal(<div ref={menu} className="session-context-menu" role="menu" aria-label={label} style={{ left: x, top: y }} onContextMenu={event => { event.preventDefault(); event.stopPropagation() }}>{children}</div>, document.body)
}
