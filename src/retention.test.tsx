// @vitest-environment jsdom
import { afterEach, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { Dashboard } from './App'
import { defaultPolicy } from '../shared/retention'

afterEach(() => { cleanup(); localStorage.clear(); vi.unstubAllGlobals() })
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
  fireEvent.click(screen.getByLabelText('Manage conversations and automatic cleanup'))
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
