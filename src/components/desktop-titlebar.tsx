import { useEffect, useState } from 'react'
import { Maximize2, Minimize2, Minus, Monitor, X } from 'lucide-react'
import { BrandLogo } from './brand-logo'
import { TooltipHint } from './ui/tooltip'
import type { DesktopPreferences } from '../../shared/desktop'

declare global {
  interface Window {
    threaddeckDesktop?: {
      onSnapshot?: (callback: (message: { snapshot?: unknown; error?: boolean }) => void) => () => void
      conversationChanges?: (id: number, threadId: string, cursor: string) => Promise<{ status: number; body: unknown }>
      cancelConversationChanges?: (id: number) => void
      openAppPreview?: () => void
      openThreadWindow?: (id: string) => Promise<boolean>
      screenPromptAvailable?: () => Promise<boolean>
      screenPrompt?: (options: { slots: number; accent: string }) => Promise<{ v: 1; text: string; files: { name: string; data: string }[] } | null>
      control: (action: 'minimize' | 'maximize' | 'close') => void
      onMaximized: (callback: (maximized: boolean) => void) => () => void
      viewing?: (id: string | null) => void
      readReceipts?: (receipts: Record<string, number>) => void
      preferences?: (patch?: Partial<DesktopPreferences>) => Promise<DesktopPreferences | null>
      onPreferences?: (callback: (settings: DesktopPreferences) => void) => () => void
      onOpenSession?: (callback: (id: string) => void) => () => void
      botMode?: () => Promise<'fork' | 'regular' | null>
      reviewSummary?: () => Promise<unknown>
      onBotMode?: (callback: (mode: 'fork' | 'regular' | null) => void) => () => void
    }
  }
}

export function DesktopTitlebar({ hideAppPreview = false }: { hideAppPreview?: boolean } = {}) {
  const [maximized, setMaximized] = useState(false)
  const [botMode, setBotMode] = useState<'fork' | 'regular' | null>(null)
  const desktop = window.threaddeckDesktop
  useEffect(() => desktop?.onMaximized(setMaximized), [desktop])
  useEffect(() => {
    let active = true
    let notified = false
    const update = (mode: 'fork' | 'regular' | null) => { if (active) setBotMode(mode) }
    const unsubscribe = desktop?.onBotMode?.(mode => { notified = true; update(mode) })
    void desktop?.botMode?.().then(mode => { if (!notified) update(mode) }).catch(() => {})
    return () => { active = false; unsubscribe?.() }
  }, [desktop])
  if (!desktop) return null
  return <div className="desktop-titlebar">
    <div className="desktop-drag"><BrandLogo aria-hidden="true" /><span>ThreadDeck</span><TooltipHint label={botMode === 'regular' ? 'Running regular Kimaki—desktop chat unavailable. Discord and session management remain available; drafts are safe.' : undefined}><span className={`desktop-local ${botMode === 'regular' ? 'desktop-chat-off' : ''}`} role={botMode === 'regular' ? 'status' : undefined}>{botMode === 'regular' ? 'REGULAR · CHAT OFF' : 'LOCAL'}</span></TooltipHint></div>
    <div className="desktop-window-controls">
      {!hideAppPreview && desktop.openAppPreview && <TooltipHint label="Local app preview (experimental)"><button aria-label="Open local app preview" onClick={() => desktop.openAppPreview?.()}><Monitor /></button></TooltipHint>}
      <TooltipHint label="Minimize"><button aria-label="Minimize window" onClick={() => desktop.control('minimize')}><Minus /></button></TooltipHint>
      <TooltipHint label={maximized ? 'Restore narrow window' : 'Maximize'}><button aria-label={maximized ? 'Restore narrow window' : 'Maximize window'} onClick={() => desktop.control('maximize')}>{maximized ? <Minimize2 /> : <Maximize2 />}</button></TooltipHint>
      <TooltipHint label="Close"><button aria-label="Close window" onClick={() => desktop.control('close')}><X /></button></TooltipHint>
    </div>
  </div>
}
