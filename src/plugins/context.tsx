import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import { pluginsResponseSchema, type PluginId, type PluginState } from '../../shared/plugins'

async function request(input?: { id: PluginId; enabled: boolean }) {
  const response = await fetch('/api/plugins', {
    signal: AbortSignal.timeout(12_000),
    headers: { 'X-ThreadDeck-Plugins': '2', ...(input && { 'Content-Type': 'application/json' }) },
    ...(input && { method: 'POST', body: JSON.stringify(input) }),
  })
  const value = await response.json()
  if (!response.ok) throw new Error(value.error || 'Plugins unavailable')
  return pluginsResponseSchema.parse(value).plugins
}
function usePluginHost() {
  const [plugins, setPlugins] = useState<PluginState[]>([]), [error, setError] = useState(''), [busy, setBusy] = useState(false)
  const generation = useRef(0), lock = useRef(false), mounted = useRef(true)
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; generation.current++ } }, [])
  const refresh = useCallback(async () => {
    if (lock.current) return
    const version = ++generation.current
    try { const value = await request(); if (mounted.current && version === generation.current) { setPlugins(value); setError('') } }
    catch { if (mounted.current && version === generation.current) { setError('Plugin settings unavailable. Check the backend connection and retry.'); setPlugins([]) } }
  }, [])
  useEffect(() => {
    void refresh()
    const focus = () => { void refresh() }
    window.addEventListener('focus', focus)
    return () => window.removeEventListener('focus', focus)
  }, [refresh])
  const enable = async (id: PluginId, enabled: boolean) => {
    if (lock.current) return
    lock.current = true; generation.current++
    setBusy(true); setError('')
    try { const value = await request({ id, enabled }); if (mounted.current) setPlugins(value) }
    catch (error) { if (mounted.current) setError(error instanceof Error ? error.message : 'Could not change plugin settings') }
    finally { lock.current = false; if (mounted.current) setBusy(false) }
  }
  return { plugins, error, busy, refresh, enable }
}
const PluginContext = createContext<ReturnType<typeof usePluginHost> | null>(null)
export function PluginsProvider({ children }: { children: ReactNode }) {
  const host = usePluginHost()
  return <PluginContext.Provider value={host}>{children}</PluginContext.Provider>
}
export const usePlugins = () => useContext(PluginContext)
