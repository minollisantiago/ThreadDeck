// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { AuroraRibbon } from './aurora-ribbon'
import { PromptComposer } from './composer'

afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals() })

it('summarizes recorder launch failures and allows immediate retry with the draft intact', async () => {
  const record = vi.fn().mockRejectedValueOnce(new Error('Error invoking remote method: installation path')).mockResolvedValueOnce(null)
  vi.stubGlobal('threaddeckDesktop', { screenPromptAvailable: async () => true, screenPrompt: record })
  const props = { draftOwner: 'test:screen', draft: { text: 'Keep me', files: [], anchor: 0, head: 0, revision: 'fixture' }, change: vi.fn(), expanded: false, toggle: vi.fn(), enabled: true, busy: true, pending: false, catalog: { entries: [] }, submit: vi.fn(), stop: vi.fn() }
  render(<PromptComposer {...props} />)
  const launch = await screen.findByRole('button', { name: 'Record screen' })
  fireEvent.click(launch)
  const alert = await screen.findByRole('alert')
  expect(alert.textContent).toBe('Something went wrong.')
  expect(alert.querySelector('source')?.media).toBe('(prefers-reduced-motion: reduce)')
  expect(screen.queryByRole('status', { name: 'Agent activity' })).toBeNull()
  fireEvent.click(launch)
  await waitFor(() => expect(record).toHaveBeenCalledTimes(2))
  expect(screen.queryByRole('alert')).toBeNull()
  expect(screen.getByRole('status', { name: 'Agent activity' })).toBeTruthy()
  expect((screen.getByLabelText('Write a prompt') as HTMLTextAreaElement).value).toBe('Keep me')
  expect(props.submit).not.toHaveBeenCalled()
})

it('mounts the voice-to-text status outside the clipped editor only while transcribing', () => {
  const props = { draft: { text: 'Keep this draft', files: [], anchor: 2, head: 2, revision: 'fixture' }, change: vi.fn(), expanded: false, toggle: vi.fn(), enabled: true, busy: false, pending: true, catalog: { entries: [] }, submit: vi.fn(), stop: vi.fn() }
  const { container, rerender } = render(<PromptComposer {...props} transcribing />)
  const status = screen.getByRole('status', { name: 'Kimaki is transcribing your audio' })
  expect(status.parentElement?.className).toBe('chat-composer-voice-shell')
  expect(status.closest('.chat-composer-box')).toBeNull()
  expect(status.querySelector('source')?.media).toBe('(prefers-reduced-motion: reduce)')
  expect((screen.getByLabelText('Write a prompt') as HTMLTextAreaElement).value).toBe('Keep this draft')
  expect((screen.getByRole('button', { name: 'Pending…' }) as HTMLButtonElement).disabled).toBe(true)
  rerender(<PromptComposer {...props} busy transcribing />)
  expect(screen.queryByRole('status', { name: 'Agent activity' })).toBeNull()
  expect(screen.getByRole('status', { name: 'Kimaki is transcribing your audio' })).toBe(status)
  rerender(<PromptComposer {...props} busy />)
  expect(screen.getByRole('status', { name: 'Agent activity' }).textContent).toBe('Agent is working…')
  expect((screen.getByLabelText('Write a prompt') as HTMLTextAreaElement).value).toBe('Keep this draft')
  rerender(<PromptComposer {...props} />)
  expect(container.querySelector('.chat-hush-status')).toBeNull()
  expect(props.submit).not.toHaveBeenCalled()
})

it('draws only real signal, freezes on pause/reduced motion and cleans up the loop', () => {
  const context = { setTransform: vi.fn(), clearRect: vi.fn(), createLinearGradient: () => ({ addColorStop: vi.fn() }), beginPath: vi.fn(), moveTo: vi.fn(), lineTo: vi.fn(), stroke: vi.fn() }
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(context as unknown as CanvasRenderingContext2D)
  const request = vi.fn(() => 1), cancel = vi.fn(), disconnect = vi.fn()
  let reduced = false, change = () => {}
  vi.stubGlobal('requestAnimationFrame', request); vi.stubGlobal('cancelAnimationFrame', cancel)
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect = disconnect })
  vi.stubGlobal('matchMedia', () => ({ get matches() { return reduced }, addEventListener: (_: string, listener: () => void) => { change = listener }, removeEventListener: vi.fn() }))
  vi.spyOn(HTMLCanvasElement.prototype, 'clientWidth', 'get').mockReturnValue(100)
  const { rerender, unmount } = render(<AuroraRibbon peaks={[0]} paused={false} />)
  expect(context.lineTo.mock.calls.every(call => call[1] === 0)).toBe(true)
  expect(request).toHaveBeenCalledTimes(1)
  context.lineTo.mockClear(); request.mockClear()
  rerender(<AuroraRibbon peaks={[1]} paused />)
  expect(context.lineTo.mock.calls.some(call => Math.abs(call[1]) > 1)).toBe(true)
  expect(request).not.toHaveBeenCalled()
  rerender(<AuroraRibbon peaks={[1]} paused={false} />)
  request.mockClear(); reduced = true; act(change)
  expect(request).not.toHaveBeenCalled()
  unmount(); expect(disconnect).toHaveBeenCalled(); expect(cancel).toHaveBeenCalled()
})
