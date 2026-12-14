// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { ModelPicker } from './model-picker'
import { chatRequest } from './api'

vi.mock('./api', () => ({ chatRequest: vi.fn() }))
beforeEach(() => {
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute('open', '') }
  HTMLDialogElement.prototype.close = function () { this.removeAttribute('open') }
  vi.mocked(chatRequest).mockResolvedValue({ current: { providerID: 'test', id: 'one', variant: 'medium' }, models: [{ providerID: 'test', id: 'one', name: 'First model', variants: ['medium', 'high'] }, { providerID: 'other', id: 'two', name: 'Second model', variants: [] }] })
})
afterEach(() => { cleanup(); vi.clearAllMocks() })
it('filters model options and selects locally without sending until Apply', async () => {
  const apply = vi.fn(), close = vi.fn()
  render(<ModelPicker threadId="100000000000000001" command="models" arguments="" close={close} apply={apply} />)
  await screen.findByRole('option', { name: /First model/ })
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'other' } })
  expect(screen.queryByRole('option', { name: /First model/ })).toBeNull()
  fireEvent.click(screen.getByRole('option', { name: /Second model/ }))
  expect(apply).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Apply to session' }))
  expect(apply).toHaveBeenCalledWith('other/two')
})
it.each(['thinking', 'variants', 'effort', 'model-variant'])('uses the current model for /%s', async command => {
  render(<ModelPicker threadId="100000000000000001" command={command} arguments="high" close={() => {}} apply={() => {}} />)
  expect((await screen.findByRole('option', { name: 'high' })).getAttribute('aria-selected')).toBe('true')
  expect(screen.getByRole('searchbox', { name: 'Find a variant or thinking effort' })).toBe(document.activeElement)
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'med' } })
  expect(screen.queryByRole('option', { name: 'high' })).toBeNull()
  expect(screen.getByRole('option', { name: 'medium' })).toBeTruthy()
})
it('preserves the current variant when reselecting the same model', async () => {
  const apply = vi.fn()
  render(<ModelPicker threadId="100000000000000001" command="models" arguments="" close={() => {}} apply={apply} />)
  fireEvent.click(await screen.findByRole('option', { name: /First model/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Apply to session' }))
  expect(apply).toHaveBeenCalledWith('test/one medium')
})
it('preserves cancellation and supports retry after discovery fails', async () => {
  const close = vi.fn(), apply = vi.fn()
  vi.mocked(chatRequest).mockRejectedValueOnce(new Error('Models unavailable'))
  render(<ModelPicker threadId="100000000000000001" command="models" arguments="" close={close} apply={apply} />)
  await screen.findByRole('alert')
  expect((screen.getByRole('button', { name: 'Apply to session' }) as HTMLButtonElement).disabled).toBe(true)
  fireEvent.click(screen.getByRole('button', { name: 'Retry' }))
  await waitFor(() => expect(screen.queryByRole('alert')).toBeNull())
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
  expect(close).toHaveBeenCalledOnce(); expect(apply).not.toHaveBeenCalled()
})
it('keeps keyboard selection local and cancels with Escape', async () => {
  const apply = vi.fn(), close = vi.fn()
  render(<ModelPicker threadId="100000000000000001" command="models" arguments="" close={close} apply={apply} />)
  await screen.findByRole('option', { name: /First model/ })
  const input = screen.getByRole('searchbox')
  fireEvent.keyDown(input, { key: 'ArrowDown' }); fireEvent.keyDown(input, { key: 'Enter' })
  expect(screen.getByRole('option', { name: /Second model/ }).getAttribute('aria-selected')).toBe('true')
  expect(apply).not.toHaveBeenCalled()
  fireEvent.keyDown(input, { key: 'Enter', ctrlKey: true }); expect(apply).not.toHaveBeenCalled()
  fireEvent.keyDown(input, { key: 'Escape' }); expect(close).toHaveBeenCalledOnce()
})
it('applies a searched variant only after the explicit action', async () => {
  const apply = vi.fn()
  render(<ModelPicker threadId="100000000000000001" command="effort" arguments="" close={() => {}} apply={apply} />)
  await screen.findByRole('option', { name: 'medium' })
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'high' } })
  fireEvent.keyDown(screen.getByRole('searchbox'), { key: 'Enter' }); expect(apply).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Apply to session' })); expect(apply).toHaveBeenCalledWith('test/one high')
})
it('consumes an outside click without activating underlying actions', async () => {
  const close = vi.fn(), action = vi.fn()
  render(<><button onClick={action}>Underlying send</button><ModelPicker threadId="100000000000000001" command="models" arguments="" close={close} apply={() => {}} /></>)
  await screen.findByRole('option', { name: /First model/ })
  const outside = screen.getByRole('button', { name: 'Underlying send' })
  fireEvent.pointerDown(outside); fireEvent.click(outside)
  expect(close).toHaveBeenCalledOnce(); expect(action).not.toHaveBeenCalled()
})
