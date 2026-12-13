// @vitest-environment jsdom
import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { useSnapshotVerified } from './use-snapshot-verified'
import { snapshotStaleAfterMs } from '../../shared/update-timing'
import type { Snapshot } from '../../shared/model'

afterEach(() => { cleanup(); vi.useRealTimers() })
it('expires verification on time without relying on a workspace clock', () => {
  vi.useFakeTimers(); vi.setSystemTime(100_000)
  const snapshot: Snapshot = { health: 'connected', projects: [], checkedAt: Date.now(), lastSuccessAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null }
  const { result, rerender } = renderHook(({ snapshot, error }) => useSnapshotVerified(snapshot, error), { initialProps: { snapshot, error: false } })
  expect(result.current).toBe(true)
  act(() => vi.advanceTimersByTime(snapshotStaleAfterMs))
  expect(result.current).toBe(true)
  act(() => vi.advanceTimersByTime(1))
  expect(result.current).toBe(false)
  rerender({ snapshot: { ...snapshot, lastSuccessAt: Date.now() }, error: false })
  expect(result.current).toBe(true)
  rerender({ snapshot, error: true })
  expect(result.current).toBe(false)
})
