// @vitest-environment jsdom
import { afterEach, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react'
import { CalendarLoading } from './loading'

const renderer = vi.hoisted(() => ({ pause: vi.fn(), dispose: vi.fn(), mount: vi.fn() }))
vi.mock('./loom', () => ({ mountCalendarLoom: renderer.mount }))
afterEach(() => { cleanup(); vi.useRealTimers(); vi.clearAllMocks() })
const range = { from: '2026-12-06', to: '2026-12-12' }
it('states actual work, labels only the selected days and pauses decoration without changing collection', async () => {
  vi.useFakeTimers()
  renderer.mount.mockImplementation(() => renderer)
  const view = render(<CalendarLoading {...range} collecting />)
  expect(screen.getByRole('heading').textContent).toBe('Building calendar')
  expect(screen.getByRole('status').textContent).toContain('Reading session history and Git commits for the selected dates.')
  expect(renderer.mount).not.toHaveBeenCalled()
  await act(async () => { await vi.advanceTimersByTimeAsync(200) })
  await vi.waitFor(() => expect(renderer.mount).toHaveBeenCalledOnce())
  fireEvent.click(screen.getByRole('button', { name: 'Pause loading animation' }))
  expect(renderer.pause).toHaveBeenLastCalledWith(true)
  expect(screen.getByRole('button', { name: 'Resume loading animation' }).getAttribute('aria-pressed')).toBe('true')
  expect(screen.getByRole('heading').textContent).toBe('Building calendar')
  view.rerender(<CalendarLoading from="2026-12-11" to="2026-12-12" collecting />)
  expect(document.querySelectorAll('.calendar-loading-days span').length).toBe(2)
  view.unmount(); expect(renderer.dispose).toHaveBeenCalledOnce()
})
it('does not initialize graphics for fast cached reads or a forced fallback', async () => {
  vi.useFakeTimers()
  const fast = render(<CalendarLoading {...range} collecting={false} saved />)
  expect(screen.getByRole('status').textContent).toContain('Opening the saved report.')
  fast.unmount()
  await act(async () => { await vi.advanceTimersByTimeAsync(250) })
  expect(renderer.mount).not.toHaveBeenCalled()
  render(<CalendarLoading {...range} collecting forceFallback />)
  await act(async () => { await vi.advanceTimersByTimeAsync(250) })
  expect(renderer.mount).not.toHaveBeenCalled()
  expect(document.querySelector('.calendar-loading')?.getAttribute('data-engine')).toBe('fallback')
})
