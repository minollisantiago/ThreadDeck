import { useEffect, useRef, useState } from 'react'
import { changesSchema, historySchema, type PublishedMessage } from '../../shared/chat'
import { chatRequest } from './api'
import { reconciliationIntervalMs } from '../../shared/update-timing'

export function mergeMessages(previous: PublishedMessage[], messages: PublishedMessage[], deleted: string[] = []) {
  const map = new Map(previous.map(message => [message.id, message]))
  for (const id of deleted) map.delete(id)
  for (const message of messages) map.set(message.id, message)
  return [...map.values()].sort((a, b) => BigInt(a.id) < BigInt(b.id) ? -1 : 1)
}
function delay(ms: number, signal: AbortSignal) {
  return new Promise<void>(resolve => { const done = () => { clearTimeout(timer); signal.removeEventListener('abort', done); resolve() }; const timer = setTimeout(done, ms); signal.addEventListener('abort', done, { once: true }); if (signal.aborted) done() })
}
export function useConversation(threadId?: string, retry = 0) {
  const [messages, setMessages] = useState<PublishedMessage[]>([])
  const [before, setBefore] = useState<string | null>(null), [error, setError] = useState(''), [loading, setLoading] = useState(Boolean(threadId)), [stale, setStale] = useState(false)
  const controller = useRef<AbortController | null>(null)
  useEffect(() => {
    if (!threadId) return
    setError(''); setLoading(true)
    const abort = new AbortController(); controller.current = abort
    let cursor = '', retries = 0, reconcile = true, initialized = false
    let latestId: string | undefined
    let poll: AbortController | undefined
    const refresh = () => { reconcile = true; poll?.abort() }
    const visible = () => { if (!document.hidden) refresh() }
    const timer = setInterval(refresh, reconciliationIntervalMs)
    window.addEventListener('focus', visible)
    window.addEventListener('online', refresh)
    document.addEventListener('visibilitychange', visible)
    void (async () => {
      while (!abort.signal.aborted) {
        try {
          if (!cursor || reconcile) {
            reconcile = false
            const page = await chatRequest(`threads/${threadId}/messages`, historySchema, { signal: abort.signal })
            let messages = page.messages, before = page.before
            // After a long absence, the latest 50 messages may not overlap our
            // loaded history. Fill the gap before advancing the live cursor.
            while (initialized && latestId && before && messages.length && BigInt(messages[0].id) > BigInt(latestId)) {
              const earlier = await chatRequest(`threads/${threadId}/messages?before=${before}`, historySchema, { signal: abort.signal })
              if (earlier.before && BigInt(earlier.before) >= BigInt(before)) throw new Error('History pagination did not advance')
              messages = mergeMessages(earlier.messages, messages); before = earlier.before
            }
            if (abort.signal.aborted) return
            // REST is authoritative for this window, including missed edits and
            // deletes. Keep older loaded pages outside the refreshed window.
            if (initialized) {
              setMessages(previous => before && messages.length
                ? mergeMessages(previous.filter(m => BigInt(m.id) < BigInt(messages[0].id)), messages)
                : messages)
              if (!before) setBefore(null)
            } else { setMessages(messages); setBefore(before); initialized = true }
            latestId = messages.at(-1)?.id
            setStale(page.stale); cursor = page.cursor; setError(''); setLoading(false)
            if (reconcile) continue
          }
          poll = new AbortController()
          const delta = await chatRequest(`threads/${threadId}/changes?cursor=${encodeURIComponent(cursor)}`, changesSchema, { signal: AbortSignal.any([abort.signal, poll.signal]) })
          poll = undefined
          if (abort.signal.aborted) return
          setError(''); setStale(delta.stale); retries = 0
          if (delta.resync) { cursor = ''; continue }
          cursor = delta.cursor
          if (delta.changes.length) {
            const messages = delta.changes.flatMap(c => c.type === 'upsert' ? [c.message] : [])
            for (const message of messages) if (!latestId || BigInt(message.id) > BigInt(latestId)) latestId = message.id
            setMessages(previous => mergeMessages(previous, messages, delta.changes.flatMap(c => c.type === 'delete' ? [c.id] : [])))
          }
        } catch (error) {
          if (abort.signal.aborted) return
          if (poll?.signal.aborted) { poll = undefined; continue }
          setError(error instanceof Error ? error.message : 'Conversation unavailable'); setLoading(false); setStale(true)
          poll = new AbortController()
          await delay(Math.min(30_000, 1000 * 2 ** retries++), AbortSignal.any([abort.signal, poll.signal])); poll = undefined; cursor = ''
        }
      }
    })()
    return () => {
      abort.abort(); clearInterval(timer)
      window.removeEventListener('focus', visible)
      window.removeEventListener('online', refresh)
      document.removeEventListener('visibilitychange', visible)
    }
  }, [threadId, retry])
  async function earlier() {
    if (!threadId || !before) return
    const signal = controller.current?.signal
    const page = await chatRequest(`threads/${threadId}/messages?before=${before}`, historySchema, { signal })
    if (signal?.aborted) return
    setMessages(previous => mergeMessages(page.messages, previous)); setBefore(page.before)
  }
  return { messages, before, error, loading, stale, earlier }
}
