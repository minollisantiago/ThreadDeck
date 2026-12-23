import { useEffect, useRef } from 'react'

// W2 from the voice-motion gallery, fitted to the existing 24px meter slot.
// Only the recorder owns the microphone; this visual consumes its real telemetry.
export function AuroraRibbon({ peaks, paused }: { peaks: number[]; paused: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null), signal = useRef(peaks), phase = useRef(0)
  signal.current = peaks
  useEffect(() => {
    const node = canvas.current, context = node?.getContext('2d')
    if (!node || !context) return
    const motion = matchMedia('(prefers-reduced-motion: reduce)')
    let frame = 0, previous = 0
    function draw(now: number) {
      if (!node || !context) return
      if (previous && !paused && !motion.matches) phase.current += Math.min(100, now - previous) / 1000 * Math.PI / 2
      previous = now
      const width = node.clientWidth, ratio = Math.min(devicePixelRatio || 1, 2)
      const pixels = Math.max(1, Math.round(width * ratio))
      if (node.width !== pixels || node.height !== Math.round(24 * ratio)) { node.width = pixels; node.height = Math.round(24 * ratio) }
      context.setTransform(ratio, 0, 0, ratio, 0, 12 * ratio)
      context.clearRect(0, -12, width, 24)
      const gradient = context.createLinearGradient(0, 0, width, 0)
      ;['#777bff', '#f48fea', '#88f1fa'].forEach((color, i) => gradient.addColorStop(i / 2, color))
      context.strokeStyle = gradient
      const recent = signal.current.slice(-8)
      const energy = recent.length ? recent.reduce((sum, value) => sum + value, 0) / recent.length : 0
      const amplitude = Math.min(1, Math.max(0, energy))
      for (let j = 0; j < 16; j++) {
        const s = j / 15
        context.beginPath()
        for (let i = 0; i <= width; i += 2) {
          const x = i / Math.max(1, width), a = x * Math.PI * 2
          const y = Math.sqrt(Math.max(0, Math.sin(x * Math.PI))) * amplitude * (7 * Math.sin(a * 2 - phase.current * 2 + s * 2.3) + 3.5 * Math.cos(a * 4 + phase.current + s * 3.3))
          if (!i) context.moveTo(i, y); else context.lineTo(i, y)
        }
        context.globalAlpha = j === 0 || j === 15 ? .96 : .22
        context.lineWidth = .8; context.stroke()
      }
    }
    function tick(now: number) { draw(now); frame = requestAnimationFrame(tick) }
    function restart() {
      cancelAnimationFrame(frame); previous = 0; draw(performance.now())
      if (!paused && !motion.matches && !document.hidden) frame = requestAnimationFrame(tick)
    }
    const resize = new ResizeObserver(restart)
    resize.observe(node); motion.addEventListener('change', restart); document.addEventListener('visibilitychange', restart)
    restart()
    return () => { cancelAnimationFrame(frame); resize.disconnect(); motion.removeEventListener('change', restart); document.removeEventListener('visibilitychange', restart) }
  }, [paused])
  return <canvas ref={canvas} className="chat-aurora-ribbon" aria-hidden="true" />
}
