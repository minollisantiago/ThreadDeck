// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import DOMPurify from 'dompurify'
import { HtmlPreview, interactivePreview, safePreview } from './html-preview'

const html = '<h1>Attachment</h1><script>document.body.dataset.active = "yes"</script>'
beforeEach(() => {
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: function (this: HTMLDialogElement) { this.setAttribute('open', '') } })
  Object.defineProperty(HTMLDialogElement.prototype, 'close', { configurable: true, value: function (this: HTMLDialogElement) { this.removeAttribute('open') } })
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(html))))
})
afterEach(() => {
  cleanup(); vi.unstubAllGlobals()
  Reflect.deleteProperty(HTMLDialogElement.prototype, 'showModal'); Reflect.deleteProperty(HTMLDialogElement.prototype, 'close')
})
function frame() { return screen.getByTitle('study.html') }
async function loaded() { await waitFor(() => expect(frame().getAttribute('srcdoc')).toContain('Attachment')) }

it('asks before enabling scripts and defaults to safe static preview on refusal', async () => {
  render(<HtmlPreview name="study.html" url="/file" close={vi.fn()} />)
  expect(screen.getByRole('dialog').hasAttribute('open')).toBe(true)
  expect(screen.getByText('Only enable it for files you trust.').tagName).toBe('STRONG')
  expect(screen.getByRole('dialog').querySelectorAll('p')).toHaveLength(1)
  await act(async () => { await Promise.resolve() })
  expect(screen.queryByTitle('study.html')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Safe preview' }))
  await loaded()
  expect(frame().getAttribute('sandbox')).toBe('')
  expect(frame().getAttribute('srcdoc')).not.toContain('<script>')
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(frame().hasAttribute('inert')).toBe(true)
})

it('enables original HTML only after consent, keeps origin isolation, and supports revoking trust', async () => {
  render(<HtmlPreview name="study.html" url="/file" close={vi.fn()} />)
  expect(screen.queryByTitle('study.html')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Unsafe preview' }))
  await loaded()
  expect(frame().getAttribute('srcdoc')).toBe(interactivePreview(html))
  expect(frame().getAttribute('sandbox')).toBe('allow-scripts')
  expect(frame().hasAttribute('inert')).toBe(false)
  expect(frame().getAttribute('referrerpolicy')).toBe('no-referrer')
  fireEvent.click(screen.getByRole('button', { name: 'Switch to safe preview' }))
  expect(frame().getAttribute('sandbox')).toBe('')
  expect(frame().getAttribute('srcdoc')).not.toContain('<script>')
  fireEvent.click(screen.getByRole('button', { name: 'Enable interactive preview…' }))
  expect(screen.getByRole('dialog')).toBeTruthy()
  expect(screen.queryByTitle('study.html')).toBeNull()
})

it('treats Escape as declining and never carries consent or old HTML to another file', async () => {
  const close = vi.fn()
  const { rerender } = render(<HtmlPreview name="study.html" url="/first" close={close} />)
  expect(screen.queryByTitle('study.html')).toBeNull()
  fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }))
  await loaded()
  expect(screen.queryByRole('dialog')).toBeNull()
  expect(close).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Enable interactive preview…' }))
  fireEvent.click(screen.getByRole('button', { name: 'Unsafe preview' }))
  rerender(<HtmlPreview name="study.html" url="/second" close={close} />)
  expect(screen.getByRole('dialog')).toBeTruthy()
  expect(screen.queryByTitle('study.html')).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: 'Safe preview' }))
  await loaded()
  expect(frame().getAttribute('sandbox')).toBe('')
})

it('previews bundled interactive HTML larger than 2 MiB after explicit consent', async () => {
  const bundled = html + '<!--' + 'x'.repeat(3 * 1024 * 1024) + '-->'
  vi.stubGlobal('fetch', vi.fn(async () => new Response(bundled)))
  render(<HtmlPreview name="study.html" url="/large-file" close={vi.fn()} />)
  fireEvent.click(screen.getByRole('button', { name: 'Unsafe preview' }))
  await loaded()
  expect(frame().getAttribute('srcdoc')).toBe(interactivePreview(bundled))
  expect(frame().getAttribute('sandbox')).toBe('allow-scripts')
  expect(screen.queryByRole('alert')).toBeNull()
})

it('accepts HTML exactly at the 10 MiB attachment limit', async () => {
  const bundled = html.padEnd(10 * 1024 * 1024, ' ')
  vi.stubGlobal('fetch', vi.fn(async () => new Response(bundled)))
  render(<HtmlPreview name="study.html" url="/boundary" close={vi.fn()} />)
  fireEvent.click(screen.getByRole('button', { name: 'Unsafe preview' }))
  await loaded()
  expect(frame().getAttribute('srcdoc')).toBe(interactivePreview(bundled))
  expect(screen.queryByRole('alert')).toBeNull()
})

it('uses a sanitizer whose template protection survives a nested-form reparse', () => {
  // GHSA-hrxw-jjj6-2g2j: the first parse splits braces between text nodes;
  // reparsing the serialized nested form used to reassemble a live template.
  const payload = "<form><div>{</form><form>{constructor.constructor('alert(1)')()}</form>}"
  const clean = DOMPurify.sanitize(payload, { SAFE_FOR_TEMPLATES: true })
  const reparsed = new DOMParser().parseFromString(clean, 'text/html')
  expect(reparsed.body.textContent).not.toContain('{{')
  const staticPreview = new DOMParser().parseFromString(safePreview(payload), 'text/html')
  expect(staticPreview.querySelector('form')).toBeNull()
  expect(staticPreview.querySelector('meta[http-equiv="Content-Security-Policy"]')?.getAttribute('content')).toContain("default-src 'none'")
})

it('keeps interactive fragment links in the opaque preview without removing trusted scripts', () => {
  const preview = new DOMParser().parseFromString(interactivePreview(html + '<a href="#details">Details</a>'), 'text/html')
  expect(preview.querySelector('base')?.getAttribute('href')).toBe('about:srcdoc')
  expect(preview.querySelector('script')?.textContent).toBe('document.body.dataset.active = "yes"')
  expect(preview.querySelector('a')?.getAttribute('href')).toBe('#details')
})

it.each([true, false])('cancels oversized HTML downloads with content-length present: %s', async declared => {
  const cancel = vi.fn()
  const stream = new ReadableStream<Uint8Array>({ start(controller) { controller.enqueue(new Uint8Array(10 * 1024 * 1024 + 1)) }, cancel })
  vi.stubGlobal('fetch', vi.fn(async () => new Response(stream, { headers: declared ? { 'Content-Length': String(10 * 1024 * 1024 + 1) } : {} })))
  render(<HtmlPreview name="study.html" url="/oversized" close={vi.fn()} />)
  fireEvent.click(screen.getByRole('button', { name: 'Unsafe preview' }))
  expect((await screen.findByRole('alert')).textContent).toBe('HTML previews are limited to 10 MiB; download this file instead')
  expect(cancel).toHaveBeenCalledOnce()
  expect(screen.queryByTitle('study.html')).toBeNull()
  expect(screen.getByRole('link', { name: 'Download' }).getAttribute('href')).toBe('/oversized')
})
