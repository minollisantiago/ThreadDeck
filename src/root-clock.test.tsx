// @vitest-environment jsdom
import { act, cleanup, render } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import App from './App'

const workspace = vi.hoisted(() => vi.fn())
vi.mock('./chat/workspace', () => ({ ChatWorkspace: () => { workspace(); return null } }))
vi.mock('./hooks/use-snapshot', () => ({ useSnapshot: () => ({ snapshot: null, transportError: false }) }))
vi.mock('./components/profile-provider', () => ({ ProfileProvider: ({ children }: { children: React.ReactNode }) => children }))
afterEach(() => { cleanup(); vi.useRealTimers(); workspace.mockClear() })

it('does not invalidate the workspace from a root-owned one-second clock', () => {
  vi.useFakeTimers()
  render(<App />)
  workspace.mockClear()
  act(() => vi.advanceTimersByTime(1000))
  expect(workspace).not.toHaveBeenCalled()
})
