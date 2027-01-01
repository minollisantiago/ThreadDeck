// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { ProjectBrowser } from './project-browser'
import { TooltipProvider } from '../components/ui/tooltip'

afterEach(() => { cleanup(); vi.unstubAllGlobals() })
const project = { id: 'channel', name: 'repo', directory: '/home/me/projects/repo', sessions: [] }
const listing = { directory: '/home/me/projects', parent: '/home/me', registered: null, locations: ['/home/me/projects'], guilds: [], entries: [{ ...project, repository: true, registered: null }] }
function setup(...responses: Response[]) {
  const fetcher = vi.fn(), create = vi.fn()
  for (const response of responses) fetcher.mockResolvedValueOnce(response)
  vi.stubGlobal('fetch', fetcher)
  render(<TooltipProvider><ProjectBrowser toggle={vi.fn()} sidebarOpen close={vi.fn()} create={create} /></TooltipProvider>)
  return { fetcher, create }
}
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }))
it('rejects duplicate or unsafe names, then registers only the new child', async () => {
  const { create, fetcher } = setup(Response.json(listing), Response.json(project))
  await screen.findByText(listing.directory)
  for (const value of ['repo', '../out', '  ']) {
    fireEvent.change(screen.getByLabelText('Project name'), { target: { value } })
    expect(screen.getByRole('button', { name: 'Create project' })).toHaveProperty('disabled', true)
  }
  fireEvent.change(screen.getByLabelText('Project name'), { target: { value: ' Storyboard ' } })
  click('Create project')
  await waitFor(() => expect(create).toHaveBeenCalledExactlyOnceWith(project))
  expect(JSON.parse(fetcher.mock.calls[1][1].body)).toEqual({ directory: listing.directory, newFolder: 'Storyboard' })
})
it('opens an already connected child without registering again', async () => {
  const { fetcher, create } = setup(Response.json({ ...listing, entries: [{ ...listing.entries[0], registered: project }] }))
  click('Existing folder'); fireEvent.click(await screen.findByRole('button', { name: 'Open repo' }))
  expect(create).toHaveBeenCalledWith(project); expect(fetcher).toHaveBeenCalledOnce()
})
it('requires a server for new projects when multiple guilds exist', async () => {
  setup(Response.json({ ...listing, guilds: ['12345678901234567', '23456789012345678'] }))
  await screen.findByRole('button', { name: 'Discord server' })
  fireEvent.change(screen.getByLabelText('Project name'), { target: { value: 'Storyboard' } })
  expect(screen.getByRole('button', { name: 'Create project' })).toHaveProperty('disabled', true)
})
it('refreshes after a registration failure without automatically repeating a mutation', async () => {
  const { fetcher, create } = setup(Response.json(listing), Response.json({ error: 'Kimaki unavailable' }, { status: 503 }), Response.json({ ...listing, registered: project }))
  click('Existing folder'); fireEvent.click(await screen.findByRole('button', { name: 'Connect repo' }))
  expect(await screen.findByRole('alert')).toHaveProperty('textContent', expect.stringContaining('Kimaki unavailable'))
  expect(JSON.parse(fetcher.mock.calls[1][1].body)).toEqual({ directory: project.directory })
  expect(create).not.toHaveBeenCalled(); expect(fetcher).toHaveBeenCalledTimes(2)
  click('Refresh folders'); await screen.findByRole('button', { name: 'Open this project' })
  expect(fetcher).toHaveBeenCalledTimes(3)
})
