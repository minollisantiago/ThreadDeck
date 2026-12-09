import { useEffect, useRef, useState } from 'react'
import { Pause, Play } from 'lucide-react'
import { BrandLogo } from '../../components/brand-logo'
import { Button } from '../../components/ui/button'
import { shiftDate } from '../../../shared/calendar'
import './loading.css'

// Static fallback preserves the woven identity without requiring a GPU.
const weave = Array.from({ length: 27 }, (_, index) => {
  const vertical = index < 18, offset = vertical ? index * 28 : (index - 18) * 50
  return Array.from({ length: 41 }, (_, step) => {
    const along = step * 12.5, wave = Math.sin(along / 83) * 23 + Math.sin(along / 37) * 7
    return vertical ? `${offset + wave},${along}` : `${along},${offset + wave * .2}`
  }).join(' ')
})

export function CalendarLoading({ from, to, collecting, saved = false, forceFallback = false }: { from: string; to: string; collecting: boolean; saved?: boolean; forceFallback?: boolean }) {
  const [visible, setVisible] = useState(false), [paused, setPaused] = useState(false), [engine, setEngine] = useState<'webgl' | 'fallback'>('fallback')
  const canvas = useRef<HTMLCanvasElement>(null), binding = useRef<{ pause: (paused: boolean) => void; dispose: () => void } | null>(null)
  const pausedRef = useRef(paused); pausedRef.current = paused
  useEffect(() => {
    // Fast cached reads never allocate a GPU context or flash a full loading scene.
    const timer = setTimeout(() => setVisible(true), 180)
    return () => clearTimeout(timer)
  }, [])
  useEffect(() => {
    if (!visible || forceFallback) return
    let cancelled = false
    void import('./loom').then(({ mountCalendarLoom }) => {
      if (cancelled || !canvas.current) return
      binding.current = mountCalendarLoom(canvas.current, value => { if (!cancelled) setEngine(previous => previous === value ? previous : value) })
      binding.current.pause(pausedRef.current)
    }).catch(() => { /* CSS fallback remains fully functional if the shader chunk cannot load. */ })
    return () => { cancelled = true; binding.current?.dispose(); binding.current = null }
  }, [visible, forceFallback])
  useEffect(() => { binding.current?.pause(paused) }, [paused])
  const count = Math.round((Date.parse(to) - Date.parse(from)) / 86_400_000) + 1
  const weekday = new Intl.DateTimeFormat(undefined, { weekday: 'short', timeZone: 'UTC' })
  return <section className="calendar-loading" aria-label="Calendar loading" data-visible={visible} data-paused={paused} data-engine={forceFallback ? 'fallback' : engine}>
    <div className="calendar-loom-fallback" aria-hidden="true"><svg viewBox="0 0 500 500" preserveAspectRatio="none">{weave.map((points, index) => <polyline points={points} key={index} />)}</svg></div>
    <canvas className="calendar-loom-canvas" ref={canvas} aria-hidden="true" />
    <div className="calendar-loading-copy" role="status"><BrandLogo className="calendar-loading-mark" size={38} aria-hidden="true" /><div className="calendar-loading-kicker">{collecting ? 'Collecting activity' : 'Loading report'}</div><h2>{collecting ? 'Building calendar' : 'Loading calendar'}</h2><p>{collecting ? 'Reading session history and Git commits for the selected dates.' : saved ? 'Opening the saved report.' : 'Checking for a saved report.'}</p><p className="calendar-loading-help">You can keep using threads while this runs.</p></div>
    <div className="calendar-loading-days" aria-hidden="true">{Array.from({ length: count }, (_, index) => <span key={index}>{weekday.format(new Date(`${shiftDate(from, index)}T12:00:00Z`))}</span>)}</div>
    <footer className="calendar-loading-footer"><span><i aria-hidden="true" />{collecting ? 'Collecting retained activity' : 'Loading report'}</span><Button type="button" variant="ghost" onClick={() => setPaused(value => !value)} aria-pressed={paused} aria-label={paused ? 'Resume loading animation' : 'Pause loading animation'}>{paused ? <Play size={12} aria-hidden="true" /> : <Pause size={12} aria-hidden="true" />}{paused ? 'Resume animation' : 'Pause animation'}</Button></footer>
  </section>
}
