import type { z } from 'zod'
export class ChatRequestError extends Error { constructor(public code: string, message: string) { super(message) } }
let liveRequestId = 0

async function request(url: string, options?: RequestInit) {
  const desktop = window.threaddeckDesktop
  const changes = /^threads\/(\d{17,20})\/changes\?cursor=(.*)$/.exec(url)
  if (!changes || !desktop?.conversationChanges || !desktop.cancelConversationChanges || options?.method && options.method !== 'GET') {
    const response = await fetch(`/api/chat/${url}`, options)
    return { ok: response.ok, value: await response.json() as unknown }
  }
  const id = ++liveRequestId, signal = options?.signal
  signal?.throwIfAborted()
  const cancel = () => desktop.cancelConversationChanges?.(id)
  // Invoke before registering cancellation so the main process sees requests in order.
  const pending = desktop.conversationChanges(id, changes[1], decodeURIComponent(changes[2]))
  signal?.addEventListener('abort', cancel, { once: true })
  try {
    const response = await pending
    signal?.throwIfAborted()
    return { ok: response.status >= 200 && response.status < 300, value: response.body }
  } finally { signal?.removeEventListener('abort', cancel) }
}

export async function chatRequest<T>(url: string, schema: z.ZodType<T>, options?: RequestInit) {
  const { ok, value } = await request(url, options)
  if (!ok) throw new ChatRequestError(typeof value === 'object' && value && 'code' in value ? String(value.code) : 'unavailable', typeof value === 'object' && value && 'error' in value ? String(value.error) : 'Chat request failed')
  return schema.parse(value)
}
export const jsonRequest = (value: unknown): RequestInit => ({ method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(value) })
