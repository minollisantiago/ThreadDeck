import { useCallback, useEffect, useRef, useState } from 'react'
import { calendarStatusSchema, dateInZone, type CalendarRequest, type CalendarStatus } from '../../../shared/calendar'

export async function calendarOperation(operation: string, input: unknown, signal?: AbortSignal) {
  const response = await fetch(`/api/plugins/calendar/${operation}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(input), signal: signal ? AbortSignal.any([signal, AbortSignal.timeout(15_000)]) : AbortSignal.timeout(15_000) })
  const value = await response.json()
  if (!response.ok) throw new Error(value.error || 'Calendar unavailable')
  return calendarStatusSchema.parse(value)
}
export function useCalendar(request: CalendarRequest, savedId: string | null) {
  const [state, setState] = useState<CalendarStatus>({ report: null, refreshing: false, error: null })
  const [loading, setLoading] = useState(true), [revision, setRevision] = useState(0)
  const seenRevision = useRef(0)
  const refresh = useCallback(() => { setRevision(value => value + 1) }, [])
  useEffect(() => {
    const controller = new AbortController()
    const force = revision !== seenRevision.current
    seenRevision.current = revision
    let timer: ReturnType<typeof setTimeout> | undefined
    setLoading(true); setState({ report: null, refreshing: false, error: null })
    const update = (value: CalendarStatus) => { if (!controller.signal.aborted) { setState(value); setLoading(false) } }
    async function poll(value: CalendarStatus) {
      update(value)
      if (value.refreshing && !controller.signal.aborted) timer = setTimeout(() => { void read().catch(fail) }, 1200)
    }
    const fail = (error: unknown) => {
      if (controller.signal.aborted) return
      setLoading(false); setState(previous => ({ ...previous, refreshing: false, error: error instanceof Error ? error.message : 'Calendar unavailable' }))
    }
    async function read() { await poll(await calendarOperation('read', request, controller.signal)) }
    void (async () => {
      if (savedId) { update(await calendarOperation('saved', { id: savedId }, controller.signal)); return }
      const cached = await calendarOperation('read', request, controller.signal)
      update(cached)
      const today = dateInZone(request.timezone)
      const ttl = request.to >= today ? 120_000 : 86_400_000
      if (force || !cached.error && (!cached.report || Date.now() - cached.report.generatedAt > ttl)) {
        await poll(await calendarOperation('refresh', request, controller.signal))
      } else await poll(cached)
    })().catch(fail)
    return () => { controller.abort(); clearTimeout(timer) }
  }, [request, savedId, revision])
  return { ...state, loading, refresh }
}
