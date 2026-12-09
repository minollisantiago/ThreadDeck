// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { mountCalendarLoom } from './loom'

const bindings: ReturnType<typeof mountCalendarLoom>[] = []
let frames: Map<number, FrameRequestCallback>, nextFrame: number
let intersect: IntersectionObserverCallback, media: EventTarget & { matches: boolean }
let gpuCanvas: HTMLCanvasElement | undefined
const gl = {
  VERTEX_SHADER: 1, FRAGMENT_SHADER: 2, COMPILE_STATUS: 3, LINK_STATUS: 4, ARRAY_BUFFER: 5, STATIC_DRAW: 6, FLOAT: 7, TRIANGLES: 8,
  createProgram: vi.fn(() => ({})), createShader: vi.fn(() => ({})), createBuffer: vi.fn(() => ({})),
  shaderSource: vi.fn(), compileShader: vi.fn(), getShaderParameter: vi.fn(() => true), attachShader: vi.fn(), linkProgram: vi.fn(), getProgramParameter: vi.fn(() => true),
  useProgram: vi.fn(), bindBuffer: vi.fn(), bufferData: vi.fn(), getAttribLocation: vi.fn(() => 0), enableVertexAttribArray: vi.fn(), vertexAttribPointer: vi.fn(), getUniformLocation: vi.fn((_, name) => name),
  uniform3fv: vi.fn(), uniform1f: vi.fn(), uniform2f: vi.fn(), viewport: vi.fn(), drawArrays: vi.fn(),
  deleteBuffer: vi.fn(), deleteProgram: vi.fn(), deleteShader: vi.fn(), getExtension: vi.fn(),
}
const lose = vi.fn(), blit = vi.fn(), contexts = vi.fn()
function step(now: number) { const callbacks = [...frames.values()]; frames.clear(); callbacks.forEach(callback => callback(now)) }
function entry(canvas: HTMLCanvasElement, visible: boolean): IntersectionObserverEntry {
  return { target: canvas, isIntersecting: visible, boundingClientRect: canvas.getBoundingClientRect(), intersectionRect: canvas.getBoundingClientRect(), rootBounds: null, time: 0, intersectionRatio: visible ? 1 : 0 }
}
function attach() {
  const canvas = document.createElement('canvas'), mode = vi.fn()
  vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue({ width: 1000, height: 600 } as DOMRect)
  const binding = mountCalendarLoom(canvas, mode); bindings.push(binding)
  return { binding, canvas, mode }
}
beforeEach(() => {
  vi.clearAllMocks(); frames = new Map(); nextFrame = 0; gpuCanvas = undefined
  Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
  media = Object.assign(new EventTarget(), { matches: false })
  vi.stubGlobal('matchMedia', () => media)
  vi.stubGlobal('devicePixelRatio', 2)
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => { frames.set(++nextFrame, callback); return nextFrame })
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id))
  vi.stubGlobal('ResizeObserver', class { observe() {} unobserve() {} disconnect() {} })
  vi.stubGlobal('IntersectionObserver', class { constructor(callback: IntersectionObserverCallback) { intersect = callback } observe() {} unobserve() {} disconnect() {} })
  gl.getShaderParameter.mockReturnValue(true); gl.getExtension.mockReturnValue({ loseContext: lose })
  contexts.mockImplementation(function (this: HTMLCanvasElement, name: string) { if (name === '2d') return { drawImage: blit }; gpuCanvas = this; return gl })
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(contexts)
})
afterEach(() => { bindings.splice(0).forEach(binding => binding.dispose()); vi.unstubAllGlobals(); vi.restoreAllMocks() })
it('shares one GPU context, caps pixel fill and paint frequency, and releases it after the last surface', () => {
  const first = attach(), second = attach()
  expect(contexts.mock.calls.filter(([name]) => name === 'webgl')).toHaveLength(1)
  expect(contexts.mock.calls.find(([name]) => name === 'webgl')?.[1]).toMatchObject({ failIfMajorPerformanceCaveat: true })
  expect(gpuCanvas?.width).toBe(1100); expect(gpuCanvas?.height).toBe(660)
  expect(first.mode).toHaveBeenCalledExactlyOnceWith('webgl')
  expect(blit).toHaveBeenCalled()
  const before = gl.drawArrays.mock.calls.length
  step(100); const painted = gl.drawArrays.mock.calls.length
  expect(painted).toBe(before + 2)
  step(110); expect(gl.drawArrays).toHaveBeenCalledTimes(painted)
  first.binding.dispose(); expect(lose).not.toHaveBeenCalled()
  second.binding.dispose(); expect(lose).toHaveBeenCalledOnce(); expect(frames.size).toBe(0)
})
it('stops the loop for pause, reduced motion, offscreen and hidden documents', () => {
  const { binding, canvas } = attach()
  binding.pause(true); expect(frames.size).toBe(0)
  binding.pause(false); expect(frames.size).toBe(1)
  media.matches = true; media.dispatchEvent(new Event('change')); expect(frames.size).toBe(0)
  media.matches = false; media.dispatchEvent(new Event('change')); expect(frames.size).toBe(1)
  intersect([entry(canvas, false)], {} as IntersectionObserver)
  expect(frames.size).toBe(0)
  intersect([entry(canvas, true)], {} as IntersectionObserver)
  expect(frames.size).toBe(1)
  Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true })
  const before = gl.drawArrays.mock.calls.length
  document.dispatchEvent(new Event('visibilitychange')); expect(frames.size).toBe(0)
  expect(gl.drawArrays).toHaveBeenCalledTimes(before)
})
it('degrades to the DOM fallback on context loss and compilation failure', () => {
  const { mode, binding } = attach()
  gpuCanvas!.dispatchEvent(new Event('webglcontextlost', { cancelable: true }))
  expect(mode).toHaveBeenLastCalledWith('fallback'); expect(frames.size).toBe(0)
  binding.dispose()
  gl.getShaderParameter.mockReturnValue(false)
  expect(attach().mode).toHaveBeenCalledExactlyOnceWith('fallback')
  expect(gl.deleteShader).toHaveBeenCalled()
  expect(frames.size).toBe(0)
})
