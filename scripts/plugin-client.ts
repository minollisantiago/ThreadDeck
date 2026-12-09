export const base = `http://127.0.0.1:${process.env.PORT || 43127}`
export async function pluginRequest(route: string, input?: unknown) {
  const response = await fetch(`${base}/api/plugins${route}`, {
    signal: AbortSignal.timeout(15_000),
    ...(input !== undefined && { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(input) }),
  })
  const value = await response.json()
  if (!response.ok) throw new Error(value.error || `Plugin request failed (${response.status})`)
  return value
}
