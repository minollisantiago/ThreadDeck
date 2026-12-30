import { useEffect, useRef } from 'react'
import type { MediaUpdate } from '../../shared/voice/media.js'

// Both clients use the same two turn clocks. Mirror the output wave so the
// response starts on the right, even when the microphone is muted.
export function Relay({ view }: { view: MediaUpdate }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const sample = useRef(view)
  const refresh = useRef<() => void>(() => {})
  useEffect(() => { sample.current = view; refresh.current() }, [view])
  useEffect(() => {
    const node = canvas.current!, ctx = node.getContext('2d')!
    const motion = matchMedia('(prefers-reduced-motion: reduce)')
    let width = 0, frame = 0, at = 0
    function draw(now: number) {
      const ratio = Math.min(2, devicePixelRatio || 1)
      const pixels = Math.max(1, Math.round(width * ratio))
      if (node.width !== pixels || node.height !== Math.round(64 * ratio)) {
        node.width = pixels; node.height = Math.round(64 * ratio)
      }
      ctx.setTransform(ratio, 0, 0, ratio, 0, 32 * ratio)
      ctx.clearRect(0, -32, width, 64)
      if (!width) return
      const dt = Math.min(.04, (now - at) / 1000)
      function strand(level = 0, time = 0, agent = false) {
        const t = motion.matches || !level ? 0 : time + dt
        const p = Math.min(1, t / 2.8), center = .15 + .7 * p * p * (3 - 2 * p)
        const phase = t * 5.9
        ctx.save()
        if (agent) { ctx.translate(width, 0); ctx.scale(-1, 1) }
        const gradient = ctx.createLinearGradient(0, 0, width, 0)
        const colors = agent ? ['#e04d9d','#ff805e','#ffd787','#ff73b6','#c669ff'] : ['#7971ff','#9283ff','#bff7ff','#43dcff','#668cff']
        colors.forEach((color, i) => gradient.addColorStop(i / (colors.length - 1), color))
        ctx.strokeStyle = gradient; ctx.shadowColor = colors[1]
        for (let j = 0; j < 15; j++) {
          const s = j / 14, edge = j === 0 || j === 14
          ctx.globalAlpha = (.12 + .88 * Math.min(1, level * 3)) * (edge ? .95 : .2)
          ctx.lineWidth = edge ? 1.25 : .83; ctx.shadowBlur = edge ? 4 * ratio : 0
          ctx.beginPath()
          for (let i = 0; i <= width; i += 1.5) {
            const x = i / width, d = (x - center) / .24
            const gain = (.22 + .78 * Math.exp(-d * d)) * (.15 + .85 * Math.sqrt(Math.sin(Math.PI * x)))
            const curve = .72 * Math.sin(4 * Math.PI * x - phase + 2.3 * s) + .32 * Math.cos(8 * Math.PI * x + phase * .45 + 3.3 * s)
            ctx.lineTo(i, (1 + 29 * level) * gain * curve)
          }
          ctx.stroke()
        }
        ctx.restore()
      }
      const { level, micTime, output, agentTime } = sample.current
      strand(level, micTime); strand(output, agentTime, true)
      if (!motion.matches && (level || output) && dt < .04) frame = requestAnimationFrame(draw)
    }
    const update = () => { cancelAnimationFrame(frame); at = performance.now(); draw(at) }
    refresh.current = update
    const resize = new ResizeObserver(entries => { width = entries[0].contentRect.width; update() })
    resize.observe(node); motion.addEventListener('change', update)
    return () => { cancelAnimationFrame(frame); resize.disconnect(); motion.removeEventListener('change', update) }
  }, [])
  return <canvas ref={canvas} aria-hidden="true" />
}
