import { useEffect, useState } from 'react'
import { palettes, type Palette } from '../components/header-controls'
import { isDarkTheme, isLightTheme, type DarkTheme, type LightTheme } from '../lib/theme'

function saved<T>(key: string, fallback: T, validate: (value: unknown) => value is T): T {
  try { const value: unknown = JSON.parse(localStorage.getItem(key) ?? 'null'); return validate(value) ? value : fallback } catch { return fallback }
}
function usePreference<T>(name: string, fallback: T, validate: (value: unknown) => value is T, attribute: string) {
  const key = `threaddeck:${name}`
  const [value, setValue] = useState(() => saved(key, fallback, validate))
  useEffect(() => {
    document.documentElement.setAttribute(attribute, String(value))
    try { if (localStorage.getItem(key) !== JSON.stringify(value)) localStorage.setItem(key, JSON.stringify(value)) } catch { /* optional preference */ }
  }, [key, value, attribute])
  useEffect(() => {
    const changed = (event: StorageEvent) => { if (event.key === key || event.key === null) setValue(saved(key, fallback, validate)) }
    window.addEventListener('storage', changed)
    return () => window.removeEventListener('storage', changed)
  }, [key, fallback, validate])
  return [value, setValue] as const
}
const isAppearance = (v: unknown): v is 'dark' | 'light' => v === 'dark' || v === 'light'
const isPalette = (v: unknown): v is Palette => palettes.some(p => p === v)

// Theme each renderer's document, and share changes through same-origin storage.
export function useAppearance() {
  const [appearance, setAppearance] = usePreference<'dark' | 'light'>('appearance', window.matchMedia?.('(prefers-color-scheme: light)').matches ? 'light' : 'dark', isAppearance, 'data-appearance')
  const [palette, setPalette] = usePreference<Palette>('palette', 'pink', isPalette, 'data-palette')
  const [lightTheme, setLightTheme] = usePreference<LightTheme>('light-theme', 'original', isLightTheme, 'data-light-theme')
  const [darkTheme, setDarkTheme] = usePreference<DarkTheme>('dark-theme', 'original', isDarkTheme, 'data-dark-theme')
  return { appearance, setAppearance, palette, setPalette, lightTheme, setLightTheme, darkTheme, setDarkTheme }
}
