// @vitest-environment jsdom
import { afterEach, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { UploadStorage, useUploadStorage } from './upload-storage'

function Settings({ open = true }: { open?: boolean }) {
  const storage = useUploadStorage(open)
  return open ? <UploadStorage {...storage} /> : null
}

afterEach(() => { cleanup(); vi.unstubAllGlobals() })
const status = { used: 1024 ** 2, reclaimable: 0, protected: 1024 ** 2, count: 128, budget: 2 * 1024 ** 3 }
it('loads storage on demand and invokes only the safe cleanup endpoint', async () => {
  const fetch = vi.fn(async () => new Response(JSON.stringify(status)))
  vi.stubGlobal('fetch', fetch)
  const { rerender } = render(<Settings open={false} />)
  expect(fetch).not.toHaveBeenCalled()
  rerender(<Settings />)
  expect(await screen.findByText('of 2 GiB used · 128 files')).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: 'Clean unused files' }))
  fireEvent.click(screen.getByRole('button', { name: 'Cancel cleanup' }))
  expect(fetch).toHaveBeenCalledTimes(1)
  fireEvent.click(screen.getByRole('button', { name: 'Clean unused files' }))
  fireEvent.click(screen.getByRole('button', { name: 'Confirm cleanup' }))
  await waitFor(() => expect(fetch).toHaveBeenCalledWith('/api/chat/storage/clean', expect.objectContaining({ method: 'POST' })))
})
it('shows storage errors in settings', async () => {
  vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({ error: 'Storage unavailable' }), { status: 503 })))
  render(<Settings />)
  expect((await screen.findByRole('alert')).textContent).toBe('Storage unavailable')
})
