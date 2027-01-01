// @vitest-environment jsdom
import { afterEach, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { Dashboard } from './App'
import { defaultPolicy } from '../shared/retention'
import { RetentionPanel } from './components/retention-panel'
import type { Session } from '../shared/model'

afterEach(() => { cleanup(); localStorage.clear(); vi.unstubAllGlobals() })
it('previews the right-clicked thread without hiding it and returns focus on cancel', async () => {
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute('open', '') }
  HTMLDialogElement.prototype.close = function () { this.removeAttribute('open') }
  const requests: Record<string,unknown>[] = []
  vi.stubGlobal('fetch', vi.fn(async (_url, options) => {
    const command = JSON.parse(options.body); requests.push(command)
    return Response.json(command.action === 'sync' ? { policy:defaultPolicy, revision:0, notice:'', hidden:[], kept:[], protected:[], due:[] }
      : { title:'New thread', count:2, token:'one-time' })
  }))
  const now = Date.now()
  const { container } = render(<Dashboard now={now} snapshot={{ health:'connected', lastSuccessAt:now, checkedAt:now, attentionAvailable:true, inventoryLimited:false, retentionAvailable:true, cleanupAvailable:true, message:null,
    projects:[{ id:'p', name:'Project', directory:'/p', sessions:[{id:'new', threadId:'thread', title:'New thread', projectId:'p', status:'idle', guildId:null, agentCount:0, updatedAt:now}] }] }}/>)
  fireEvent.click(screen.getByText('Show all sessions'))
  fireEvent.click(screen.getByRole('button', {name:/Project 1 session/}))
  const row = container.querySelector('[data-session-id="new"]')!
  fireEvent.contextMenu(row)
  fireEvent.click(screen.getByRole('menuitem', {name:/Delete thread/}))
  const dialog = within(screen.getByRole('dialog', {name:'Delete thread?'}))
  expect(await dialog.findByText(/1 child session/)).toBeTruthy()
  expect(requests.at(-1)).toEqual({action:'previewThread', id:'new', projectId:'p', threadId:'thread', window:requests[0].window})
  expect(document.activeElement).toBe(dialog.getByText('Cancel'))
  fireEvent.click(dialog.getByText('Cancel'))
  expect(document.activeElement).toBe(row)
  expect(requests.some(c => c.action === 'delete' || c.action === 'hide')).toBe(false)
})
it('pages a large selection without revisiting offscreen titles or losing protected exclusions', () => {
  let reads = 0
  const sessions = Array.from({length: 5000}, (_, i): Session => ({
    id: `s${i}`, projectId: 'p', threadId: `t${i}`, guildId: null, agentCount: 0, status: 'idle',
    updatedAt: i, activityAt: i,
    get title() { if (i > 100) reads++; return `Conversation ${i}` },
  }))
  const { container } = render(<RetentionPanel projects={[{id:'p',name:'Project',directory:'/p',sessions}]}
    view={{policy:defaultPolicy, revision:0, notice:'', hidden:[], kept:[], protected:['s51'], due:[]}}
    update={vi.fn()} close={vi.fn()} search={{current:null}} error="" />)
  fireEvent.change(screen.getByLabelText('Project'), {target:{value:'p'}})
  fireEvent.click(screen.getByText('Select all eligible matches'))
  expect(screen.getByText('4999 selected')).toBeTruthy()
  reads = 0
  fireEvent.click(screen.getByText('Next'))
  expect(container.querySelectorAll('li')).toHaveLength(50)
  expect(screen.getByLabelText('Select Conversation 50')).toHaveProperty('checked', true)
  expect(screen.getByLabelText('Select Conversation 51')).toHaveProperty('checked', false)
  expect(reads).toBe(0)
})
it('submits only the reviewed token after explicit confirmation, never a service-wide delete', async () => {
  HTMLDialogElement.prototype.showModal = function () { this.setAttribute('open', '') }
  HTMLDialogElement.prototype.close = function () { this.removeAttribute('open') }
  const requests: Record<string,unknown>[] = []
  vi.stubGlobal('fetch', vi.fn(async (_url, options) => {
    const command = JSON.parse(options.body); requests.push(command)
    return Response.json(command.action === 'preview' ? { title:'Old', count:2, token:'one-time' } : {
      policy:defaultPolicy, revision:0, notice:'', hidden:['old'], kept:[], protected:['read-later'], due:[],
    })
  }))
  const now = Date.now()
  render(<Dashboard now={now} snapshot={{ health:'connected', lastSuccessAt:now, checkedAt:now, attentionAvailable:true, inventoryLimited:false, retentionAvailable:true, cleanupAvailable:true, message:null,
    projects:[{ id:'p', name:'Project', directory:'/p', sessions:[{id:'old', threadId:'thread', title:'Old', projectId:'p', status:'idle', guildId:null, agentCount:0, updatedAt:1}] }] }}/>)
  fireEvent.keyDown(screen.getByRole('button', { name: 'Thread options' }), { key: 'Enter' }); fireEvent.click(screen.getByRole('menuitem', { name: 'Manage threads' }))
  fireEvent.click(await screen.findByLabelText('Select Old'))
  fireEvent.click(screen.getByText('Review deletion…'))
  const confirm = await screen.findByText('Delete permanently') as HTMLButtonElement
  expect(confirm.disabled).toBe(true)
  expect(requests.at(-1)).toEqual({action:'preview',id:'old',projectId:'p'})
  fireEvent.change(screen.getByLabelText('Type DELETE to confirm'),{target:{value:'DELETE'}})
  fireEvent.click(confirm)
  await screen.findByText('Deleted 1 conversations.')
  expect(requests.filter(c=>c.action==='delete')).toEqual([{action:'delete',token:'one-time',confirmation:'DELETE'}])
})
