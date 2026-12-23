import { useEffect, useRef } from 'react'

// W2 from the voice-motion gallery, with a soft gain curve for quiet speech.
// Only the recorder owns the microphone; this visual consumes its real telemetry.
export function AuroraRibbon({ peaks, paused }: { peaks: number[]; paused: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null), phase = useRef(0), level = useRef(0)
  const signal = useRef(0), refreshStatic = useRef<(() => void) | null>(null)
  useEffect(() => {
    const recent = peaks.slice(-3)
    signal.current = Math.sqrt(Math.min(1, 3 * recent.reduce((sum, v) => sum + v, 0) / Math.max(1, recent.length)))
    refreshStatic.current?.()
  }, [peaks])
  useEffect(() => {
    const node = canvas.current, context = node?.getContext('2d')
    if (!node || !context) return
    const motion = matchMedia('(prefers-reduced-motion: reduce)')
    let frame = 0, previous = 0, width = node.clientWidth
    function draw(now: number) {
      if (!node || !context) return
      const dt = Math.min(100, now - previous)
      if (previous && !paused && !motion.matches) phase.current += dt / 1000 * Math.PI / 2
      if (motion.matches || !previous) level.current = signal.current
      else level.current += (signal.current - level.current) * (1 - Math.exp(-dt / 55))
      previous = now
      const ratio = Math.min(devicePixelRatio || 1, 2)
      const pixels = Math.max(1, Math.round(width * ratio))
      if (node.width !== pixels || node.height !== Math.round(44 * ratio)) { node.width = pixels; node.height = Math.round(44 * ratio) }
      context.setTransform(ratio, 0, 0, ratio, 0, 22 * ratio)
      context.clearRect(0, -22, width, 44)
      const gradient = context.createLinearGradient(0, 0, width, 0)
      ;['#777bff', '#f48fea', '#88f1fa'].forEach((color, i) => gradient.addColorStop(i / 2, color))
      context.strokeStyle = gradient
      const amplitude = level.current
      for (let j = 0; j < 16; j++) {
        const s = j / 15
        context.beginPath()
        for (let i = 0; i <= width; i += 2) {
          const x = i / Math.max(1, width), a = x * Math.PI * 2
          const y = Math.sqrt(Math.max(0, Math.sin(x * Math.PI))) * amplitude * (14 * Math.sin(a * 2 - phase.current * 2 + s * 2.3) + 7 * Math.cos(a * 4 + phase.current + s * 3.3))
          if (!i) context.moveTo(i, y); else context.lineTo(i, y)
        }
        context.globalAlpha = j === 0 || j === 15 ? .96 : .22
        context.shadowColor = '#aa76ff'; context.shadowBlur = j === 0 || j === 15 ? 5 * ratio : 0
        context.lineWidth = 1.16; context.stroke()
      }
    }
    function tick(now: number) { draw(now); frame = requestAnimationFrame(tick) }
    function restart() {
      cancelAnimationFrame(frame); previous = 0; draw(performance.now())
      if (!paused && !motion.matches && !document.hidden) frame = requestAnimationFrame(tick)
    }
    refreshStatic.current = () => { if (motion.matches && !paused && !document.hidden) draw(performance.now()) }
    const resize = new ResizeObserver(entries => { width = entries[0].contentRect.width; restart() })
    resize.observe(node); motion.addEventListener('change', restart); document.addEventListener('visibilitychange', restart)
    restart()
    return () => { refreshStatic.current = null; cancelAnimationFrame(frame); resize.disconnect(); motion.removeEventListener('change', restart); document.removeEventListener('visibilitychange', restart) }
  }, [paused])
  return <canvas ref={canvas} className="chat-aurora-ribbon" aria-hidden="true" />
}
