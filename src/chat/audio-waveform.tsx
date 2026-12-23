import { useEffect, useId, useRef, useState, type RefObject } from 'react'

// Display only. An empty array means unavailable; measured silence stays flat.
const skeleton = [2, 4, 7, 5, 3, 6, 9, 5, 7, 3, 2, 4, 3, 5, 8, 6, 4, 7, 5, 2, 3, 2, 5, 7, 4, 6, 8, 5, 3, 4, 2, 3, 6, 5, 8, 6, 4, 5, 3, 2, 4, 6, 4, 2]

// P2: keep the waveform fixed for seeking. Sample the media clock only for
// the visible, playing card; React and the transcript stay off the frame loop.
export function AudioWaveform({ peaks, audio, total, elapsed, playing }: {
  peaks: number[]; audio: RefObject<HTMLAudioElement | null>; total: number; elapsed: number; playing: boolean
}) {
  const id = useId(), svg = useRef<SVGSVGElement>(null)
  const [width, setWidth] = useState(224)
  const span = Math.max(1, width - 6), count = Math.max(6, Math.min(56, Math.floor(span / 4.8)))
  const bars = Array.from({ length: count }, (_, i) => {
    if (!peaks.length) return skeleton[i % skeleton.length] / 10
    const start = Math.floor(i * peaks.length / count), end = Math.floor((i + 1) * peaks.length / count)
    return Math.max(0, ...peaks.slice(start, Math.max(start + 1, end)))
  })
  useEffect(() => {
    if (typeof ResizeObserver === 'undefined') return
    const resize = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width))
    resize.observe(svg.current!)
    return () => resize.disconnect()
  }, [])
  useEffect(() => {
    const node = svg.current!, media = audio.current
    if (!media || typeof matchMedia === 'undefined') return
    const motion = matchMedia('(prefers-reduced-motion: reduce)')
    const gradient = node.querySelector('linearGradient')!, cursor = node.querySelector('g')!
    const columns = node.querySelectorAll('rect')
    let frame = 0
    function draw() {
      const time = media?.currentTime ?? elapsed
      const p = total > 0 ? Math.min(1, time / total) : 0, x = 3 + span * p
      const animate = playing && !motion.matches && !document.hidden && total > 0
      gradient.setAttribute('x2', String(Math.max(4, x)))
      cursor.setAttribute('transform', `translate(${x} 0)`)
      cursor.style.display = p > 0 || (playing && total > 0) ? '' : 'none'
      columns.forEach((column, i) => {
        const u = (i + .5) / count, near = Math.exp(-(((u - p) * span) ** 2) / 125)
        const lift = animate && peaks.length ? near * (2 + 3 * Math.sin(time * 8 + i) ** 2) : 0
        const radius = Math.min(15, 1.4 + bars[i] * (9 + lift))
        column.setAttribute('y', String(16 - radius)); column.setAttribute('height', String(2 * radius))
        column.style.fill = u <= p ? `url(#${id})` : ''
      })
      if (animate) frame = requestAnimationFrame(draw)
    }
    const restart = () => { cancelAnimationFrame(frame); draw() }
    draw(); motion.addEventListener('change', restart); document.addEventListener('visibilitychange', restart)
    return () => { cancelAnimationFrame(frame); motion.removeEventListener('change', restart); document.removeEventListener('visibilitychange', restart) }
  }, [id, audio, elapsed, total, playing, span, count, peaks])
  return <svg ref={svg} className="chat-audio-waveform" aria-hidden="true">
    <defs><linearGradient id={id} gradientUnits="userSpaceOnUse" x1="3" x2={width - 3}>
      <stop stopColor="#8deaff" /><stop offset="42%" stopColor="#b38bff" /><stop offset="82%" stopColor="#ff81b5" /><stop offset="100%" stopColor="#ffd2dc" />
    </linearGradient></defs>
    {bars.map((peak, i) => <rect key={i} x={3 + span * (i + .5) / count - 1.45} y={14.6 - 9 * peak} width="2.9" height={2.8 + 18 * peak} rx="1.45" />)}
    <g style={{ display: 'none' }}><path d="M0 4V29" stroke="#ffafc6" strokeWidth="2" strokeLinecap="round" /><circle cy="4" r="2.4" fill="#fff0f2" /></g>
  </svg>
}

export function sampleAudioPeaks(samples: Float32Array, bars = 64) {
  const peaks = Array.from({ length: bars }, (_, index) => {
    const start = Math.floor(index * samples.length / bars), end = Math.floor((index + 1) * samples.length / bars)
    let sum = 0
    for (let offset = start; offset < end; offset++) sum += samples[offset] ** 2
    return end > start ? Math.sqrt(sum / (end - start)) : 0
  })
  const maximum = Math.max(...peaks)
  // Do not amplify residual Opus noise in silent clips.
  return peaks.map(peak => maximum > .0001 ? peak / maximum : 0)
}
export function discordAudioPeaks(value?: string | null) {
  if (!value || value.length > 344) return []
  try { return [...atob(value)].slice(0, 256).map(byte => byte.charCodeAt(0) / 255) } catch { return [] }
}
// Local preview or bytes already requested by an explicit Play action.
export function useRecordingWaveform(blob?: Blob) {
  const [result, setResult] = useState<{ peaks: number[]; duration: number } | null>(null)
  useEffect(() => {
    setResult(null)
    if (!blob || typeof AudioContext === 'undefined') return
    let cancelled = false, context: AudioContext | undefined
    void (async () => {
      try {
        const bytes = await blob.arrayBuffer()
        if (cancelled) return
        context = new AudioContext({ sampleRate: 12000 })
        const audio = await context.decodeAudioData(bytes)
        if (!cancelled) setResult({ peaks: sampleAudioPeaks(audio.getChannelData(0)), duration: audio.duration })
      } catch { /* Playback stays usable if this browser cannot decode a preview waveform. */ }
      finally { if (context && context.state !== 'closed') await context.close().catch(() => {}) }
    })()
    return () => { cancelled = true; if (context && context.state !== 'closed') void context.close().catch(() => {}) }
  }, [blob])
  return result
}
