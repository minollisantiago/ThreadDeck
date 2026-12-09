// Decorative renderer only. Collection, status and navigation never depend on WebGL.
// All mounted surfaces share one context and a single bounded animation loop.
type Mode = 'webgl' | 'fallback'
type Surface = {
  canvas: HTMLCanvasElement; context: CanvasRenderingContext2D; mode: (value: Mode) => void
  width: number; height: number; visible: boolean; paused: boolean; time: number; rendered: boolean
}
type Palette = { ground: number[]; accent: number[]; mint: number[]; light: boolean }
const vertex = 'attribute vec2 position;void main(){gl_Position=vec4(position,0.,1.);}'
const fragment = `precision highp float;
uniform vec2 resolution;
uniform vec3 ground,accent,mint;
uniform float time,light;
void main(){
  vec2 uv=gl_FragCoord.xy/resolution;
  float aspect=resolution.x/resolution.y;
  vec2 p=vec2((uv.x-.69)*aspect,uv.y-.5);
  float gate=smoothstep(.36,.58,uv.x)*(1.-smoothstep(.90,.99,uv.x));
  float warp=.045*sin(p.y*8.+time*.55)+.021*sin(p.y*18.-time*.3);
  float threads=pow(1.-abs(sin((p.x+warp)*150.)),8.);
  float across=pow(1.-abs(sin((p.y+.02*sin(p.x*9.+time*.4))*116.)),9.);
  float glint=pow(.5+.5*sin(p.y*12.-p.x*7.+time*1.1),4.);
  float envelope=exp(-pow(p.y*2.9,4.))*gate;
  float selected=exp(-abs(p.x+warp-sin(time*.65)*.17)/.0025);
  float strength=(threads*(.06+glint*.47)+selected*.5)*envelope;
  vec3 glow=vec3(1.)-exp(-(accent*strength+mint*across*.085*envelope)*1.6);
  vec3 dark=min(vec3(1.),ground+glow);
  vec3 pale=mix(ground,accent,clamp(strength*1.5+across*.08*envelope,0.,.78));
  gl_FragColor=vec4(mix(dark,pale,light),1.);
}`

function rgb(value: string, fallback: string): number[] {
  let hex = /^#([\da-f]{3}|[\da-f]{6})$/i.exec(value.trim())?.[1] || fallback
  if (hex.length === 3) hex = [...hex].map(char => char + char).join('')
  return [0, 2, 4].map(offset => parseInt(hex.slice(offset, offset + 2), 16) / 255)
}
function palette(): Palette {
  const style = getComputedStyle(document.documentElement)
  return { ground: rgb(style.getPropertyValue('--surface'), '17171e'), accent: rgb(style.getPropertyValue('--accent'), 'f77c9d'), mint: rgb(style.getPropertyValue('--working'), '8fd9af'), light: document.documentElement.dataset.appearance === 'light' }
}

class Loom {
  readonly surfaces = new Set<Surface>()
  private canvas = document.createElement('canvas')
  private gl: WebGLRenderingContext
  private program: WebGLProgram | null = null
  private buffer: WebGLBuffer | null = null
  private shaders: WebGLShader[] = []
  private uniforms: Record<string, WebGLUniformLocation | null> = {}
  private frame: number | null = null
  private elapsed = 3.4
  private last = 0
  private painted = 0
  private lost = false
  private colors = palette()
  private reduced = matchMedia('(prefers-reduced-motion: reduce)')
  private events = new AbortController()
  private resize: ResizeObserver
  private intersection: IntersectionObserver
  private appearance: MutationObserver

  constructor() {
    const gl = this.canvas.getContext('webgl', { alpha: false, antialias: false, powerPreference: 'low-power', failIfMajorPerformanceCaveat: true })
    if (!gl) throw new Error('WebGL unavailable')
    this.gl = gl
    try {
      this.program = gl.createProgram()
      if (!this.program) throw new Error('Shader program unavailable')
      for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
        const shader = gl.createShader(type)
        if (!shader) throw new Error('Shader unavailable')
        this.shaders.push(shader); gl.shaderSource(shader, source); gl.compileShader(shader)
        if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error('Shader compilation failed')
        gl.attachShader(this.program, shader)
      }
      gl.linkProgram(this.program)
      if (!gl.getProgramParameter(this.program, gl.LINK_STATUS)) throw new Error('Shader linking failed')
      gl.useProgram(this.program)
      this.buffer = gl.createBuffer()
      if (!this.buffer) throw new Error('Shader buffer unavailable')
      gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer)
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
      const position = gl.getAttribLocation(this.program, 'position')
      gl.enableVertexAttribArray(position); gl.vertexAttribPointer(position, 2, gl.FLOAT, false, 0, 0)
      this.uniforms = Object.fromEntries(['resolution', 'ground', 'accent', 'mint', 'time', 'light'].map(name => [name, gl.getUniformLocation(this.program!, name)]))
    } catch (error) { this.releaseGpu(); throw error }
    this.resize = new ResizeObserver(entries => {
      for (const entry of entries) {
        const surface = [...this.surfaces].find(surface => surface.canvas === entry.target)
        if (surface) this.measure(surface)
      }
      this.wake()
    })
    this.intersection = new IntersectionObserver(entries => {
      for (const entry of entries) {
        const surface = [...this.surfaces].find(surface => surface.canvas === entry.target)
        if (surface) surface.visible = entry.isIntersecting
      }
      this.wake()
    })
    this.appearance = new MutationObserver(() => { this.colors = palette(); this.wake() })
    this.appearance.observe(document.documentElement, { attributes: true, attributeFilter: ['data-appearance', 'data-palette', 'data-light-theme', 'data-dark-theme', 'style', 'class'] })
    const options = { signal: this.events.signal }
    document.addEventListener('visibilitychange', this.wake, options)
    this.reduced.addEventListener('change', this.wake, options)
    window.addEventListener('resize', this.resized, options)
    this.canvas.addEventListener('webglcontextlost', event => {
      event.preventDefault(); this.lost = true; this.stop()
      for (const surface of this.surfaces) { surface.rendered = false; surface.mode('fallback') }
    }, options)
  }
  private measure(surface: Surface) {
    const bounds = surface.canvas.getBoundingClientRect()
    // Bound fill cost for this full-pane, multi-sine shader, including high-DPI displays.
    const ratio = Math.min(devicePixelRatio || 1, 1.5, 1100 / Math.max(1, bounds.width), 800 / Math.max(1, bounds.height))
    surface.width = Math.max(1, Math.round(bounds.width * ratio)); surface.height = Math.max(1, Math.round(bounds.height * ratio))
    if (surface.canvas.width !== surface.width) surface.canvas.width = surface.width
    if (surface.canvas.height !== surface.height) surface.canvas.height = surface.height
    // A shared drawing buffer only grows while mounted surfaces use it.
    if (this.canvas.width < surface.width) this.canvas.width = surface.width
    if (this.canvas.height < surface.height) this.canvas.height = surface.height
  }
  private resized = () => { for (const surface of this.surfaces) this.measure(surface); this.wake() }
  add(surface: Surface) {
    this.surfaces.add(surface); this.measure(surface)
    this.resize.observe(surface.canvas); this.intersection.observe(surface.canvas); this.wake()
  }
  remove(surface: Surface) {
    this.surfaces.delete(surface); this.resize.unobserve(surface.canvas); this.intersection.unobserve(surface.canvas)
    this.wake()
  }
  private stop() { if (this.frame !== null) cancelAnimationFrame(this.frame); this.frame = null; this.last = 0 }
  private active() { return !this.lost && document.visibilityState === 'visible' && [...this.surfaces].some(surface => surface.visible && !surface.paused) }
  private draw() {
    if (this.lost || document.visibilityState !== 'visible') return
    const gl = this.gl
    gl.useProgram(this.program)
    gl.uniform3fv(this.uniforms.ground, this.colors.ground); gl.uniform3fv(this.uniforms.accent, this.colors.accent); gl.uniform3fv(this.uniforms.mint, this.colors.mint)
    gl.uniform1f(this.uniforms.light, this.colors.light ? 1 : 0)
    for (const surface of this.surfaces) {
      if (!surface.visible) continue
      if (!surface.paused) surface.time = this.elapsed
      gl.uniform1f(this.uniforms.time, this.reduced.matches ? 3.4 : surface.time)
      gl.viewport(0, 0, surface.width, surface.height); gl.uniform2f(this.uniforms.resolution, surface.width, surface.height)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
      // Draw and blit synchronously; WebGL's buffer may be discarded after this task.
      surface.context.drawImage(this.canvas, 0, this.canvas.height - surface.height, surface.width, surface.height, 0, 0, surface.width, surface.height)
      if (!surface.rendered) { surface.rendered = true; surface.mode('webgl') }
    }
  }
  private tick = (now: number) => {
    this.frame = null
    if (!this.active() || this.reduced.matches) return
    if (this.last) this.elapsed += Math.min((now - this.last) / 1000, .1)
    this.last = now
    if (now - this.painted >= 1000 / 30) { this.painted = now; this.draw() }
    this.frame = requestAnimationFrame(this.tick)
  }
  wake = () => {
    this.stop(); this.draw(); this.painted = 0
    if (this.active() && !this.reduced.matches) this.frame = requestAnimationFrame(this.tick)
  }
  private releaseGpu() {
    if (this.buffer) this.gl.deleteBuffer(this.buffer)
    if (this.program) this.gl.deleteProgram(this.program)
    for (const shader of this.shaders) this.gl.deleteShader(shader)
    this.gl.getExtension('WEBGL_lose_context')?.loseContext()
  }
  dispose() {
    this.stop(); this.events.abort(); this.resize.disconnect(); this.intersection.disconnect(); this.appearance.disconnect(); this.releaseGpu()
  }
}

let shared: Loom | null = null
export function mountCalendarLoom(canvas: HTMLCanvasElement, mode: (value: Mode) => void) {
  try {
    const context = canvas.getContext('2d')
    if (!context) throw new Error('Canvas unavailable')
    shared ||= new Loom()
    const renderer = shared
    const surface: Surface = { canvas, context, mode, width: 1, height: 1, visible: true, paused: false, time: 3.4, rendered: false }
    renderer.add(surface)
    let disposed = false
    return {
      pause(value: boolean) { if (!disposed) { surface.paused = value; renderer.wake() } },
      dispose() {
        if (disposed) return
        disposed = true; renderer.remove(surface)
        if (!renderer.surfaces.size) { renderer.dispose(); if (shared === renderer) shared = null }
      },
    }
  } catch {
    mode('fallback')
    return { pause() {}, dispose() {} }
  }
}
