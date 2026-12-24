import { useCallback, useEffect, useRef, useState } from 'react'
import { calendarStatusSchema, dateInZone, type CalendarRequest, type CalendarStatus } from '../../../shared/calendar'

export async function calendarOperation(operation: string, input: unknown, signal?: AbortSignal) {
  const response = await fetch(`/api/plugins/calendar/${operation}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(input), signal: signal ? AbortSignal.any([signal, AbortSignal.timeout(15_000)]) : AbortSignal.timeout(15_000) })
  const value = await response.json()
  if (!response.ok) throw new Error(value.error || 'Calendar unavailable')
  return calendarStatusSchema.parse(value)
}
export function useCalendar(request: CalendarRequest, savedId: string | null) {
  const key = JSON.stringify({ request, savedId })
  const empty = { report: null, refreshing: false, error: null, loading: true }
  const [state, setState] = useState<CalendarStatus & { key: string; loading: boolean }>({ ...empty, key })
  const [revision, setRevision] = useState(0)
  const seenRevision = useRef(0)
  const refresh = useCallback(() => { setRevision(value => value + 1) }, [])
  useEffect(() => {
    const controller = new AbortController()
    const force = revision !== seenRevision.current
    seenRevision.current = revision
    let timer: ReturnType<typeof setTimeout> | undefined
    setState(previous => previous.key === key ? { ...previous, loading: true, error: null } : { ...empty, key })
    const update = (value: CalendarStatus, loading = false) => { if (!controller.signal.aborted) setState({ ...value, loading, key }) }
    async function poll(value: CalendarStatus) {
      update(value)
      if (value.refreshing && !controller.signal.aborted) timer = setTimeout(() => { void read().catch(fail) }, 1200)
    }
    const fail = (error: unknown) => {
      if (controller.signal.aborted) return
      setState(previous => ({ ...previous, loading: false, refreshing: false, error: error instanceof Error ? error.message : 'Calendar unavailable' }))
    }
    async function read() { await poll(await calendarOperation('read', request, controller.signal)) }
    void (async () => {
      if (savedId) { update(await calendarOperation('saved', { id: savedId }, controller.signal)); return }
      const cached = await calendarOperation('read', request, controller.signal)
      const today = dateInZone(request.timezone)
      const ttl = request.to >= today ? 120_000 : 86_400_000
      if (force || !cached.error && (!cached.report || Date.now() - cached.report.generatedAt > ttl)) {
        // Keep the toolbar busy through the handoff from cache read to refresh.
        update({ ...cached, error: null }, true)
        await poll(await calendarOperation('refresh', request, controller.signal))
      } else await poll(cached)
    })().catch(fail)
    return () => { controller.abort(); clearTimeout(timer) }
  }, [request, savedId, revision])
  return { ...(state.key === key ? state : empty), refresh }
}
