// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { PromptComposer } from './composer'
import { useDraft, type Draft } from './drafts'
import { prepareScreen } from './screen-prompt'
import { localMedia } from './local-media'

afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.unstubAllGlobals(); localStorage.clear() })

it('edits timestamps, removes a frame, and sends only the remaining image alongside audio', async () => {
  const text = 'Screen recording\n[00:01.200] Hover here'
  const images = ['screen-01-001200ms.jpg', 'screen-02-004000ms.jpg'].map(name => ({ name, data: '/9j/2Q==' }))
  vi.stubGlobal('threaddeckDesktop', { screenPromptAvailable: async () => true, screenPrompt: async () => ({ v: 1, text, files: images }) })
  vi.stubGlobal('MediaRecorder', class {})
  vi.stubGlobal('navigator', { ...navigator, mediaDevices: { getUserMedia: vi.fn() } })
  vi.stubGlobal('URL', class extends URL { static createObjectURL() { return 'blob:preview' } static revokeObjectURL() {} })
  const uploads: string[] = []
  vi.stubGlobal('fetch', async (url: string, init: RequestInit) => {
    if (init.body instanceof File) {
      uploads.push(init.body.name)
      return Response.json({ id: crypto.randomUUID(), name: init.body.name })
    }
    return Response.json({ ok: true })
  })
  let draft!: Draft
  const submit = vi.fn()
  function Editor() {
    const state = useDraft('screen-test')
    draft = state.draft
    return <PromptComposer draftOwner={state.owner} draft={draft} change={state.save} expanded={false} toggle={vi.fn()} enabled audioEnabled busy={false} pending={false} catalog={{ entries: [] }} submit={submit} stop={vi.fn()} />
  }
  const { container } = render(<Editor />)
  const input = screen.getByLabelText('Write a prompt') as HTMLTextAreaElement
  fireEvent.change(input, { target: { value: 'Existing instructions' } })
  fireEvent.click(await screen.findByLabelText('Record screen'))
  await waitFor(() => expect(input.value).toBe(`Existing instructions\n\n${text}`))
  expect(draft.files.map(item => localMedia(item)?.image?.name)).toEqual(images.map(image => image.name))
  expect((screen.getByLabelText('Record audio prompt') as HTMLButtonElement).disabled).toBe(false)
  expect(uploads).toEqual([])
  expect(submit).not.toHaveBeenCalled()
  fireEvent.change(input, { target: { value: input.value.replace('here', 'there') } })
  fireEvent.click(screen.getByRole('button', { name: `Remove ${images[0].name}` }))
  const owner = 'threaddeck:chat-draft:v1:screen-test'
  expect(JSON.parse(localStorage.getItem(owner)!)).toMatchObject({ text: 'Existing instructions', files: [] })
  fireEvent.change(container.querySelector('input[type=file]')!, { target: { files: [new File(['audio'], 'voice.ogg', { type: 'audio/ogg' })] } })
  await waitFor(() => expect(draft.files.at(-1)?.audioPrompt).toBe(true))
  expect(uploads).toEqual(['voice.ogg'])
  const files = await prepareScreen(owner, draft)
  expect(draft.text).toBe('Existing instructions\n\nScreen recording\n[00:01.200] Hover there')
  expect(files.map(file => file.name)).toEqual([images[1].name, 'voice.ogg'])
  expect(files[1].audioPrompt).toBe(true)
  expect(await prepareScreen(owner, draft)).toEqual(files)
  expect(uploads).toEqual(['voice.ogg', images[1].name])
})
