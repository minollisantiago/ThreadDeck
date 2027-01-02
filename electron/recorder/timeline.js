// Pure functions shared with the synthetic recording tests.
function stamp(ms) {
  return new Date(ms).toISOString().slice(14, 23)
}
function difference(a, b) {
  let changed = 0,
    strong = 0
  for (let i = 0; i < a.length; i += 4) {
    const delta = Math.max(Math.abs(a[i] - b[i]), Math.abs(a[i + 1] - b[i + 1]), Math.abs(a[i + 2] - b[i + 2]))
    if (delta > 26) changed++
    if (delta > 75) strong++
  }
  return (changed * 4) / a.length + 0.006 * Math.min(1, strong / 50)
}
function select(samples, slots, phrases = []) {
  if (!samples.length || !slots) return []
  const limit = Math.min(slots, 8, 3 + Math.floor(samples.at(-1).ms / 15000))
  const motion = samples.map((s, i) => (i ? difference(samples[i - 1].pixels, s.pixels) : 0))
  const chosen = [0]
  // A narration midpoint can be much more useful than the instant a menu opens.
  // Prefer a settled view, while still admitting brief, isolated changes.
  const candidates = new Map()
  for (let i = 1; i < samples.length; i++) {
    if (motion[i] < 0.0025) continue
    const j = motion[i + 1] > 0 && motion[i + 1] < motion[i] * 0.35 ? i + 1 : i
    candidates.set(j, Math.max(candidates.get(j) || 0, Math.min(0.08, motion[i])))
  }
  for (const phrase of phrases) {
    const center = (phrase.ms + (phrase.end ?? phrase.ms)) / 2
    const i = samples.reduce(
      (best, s, j) => (Math.abs(s.ms - center) < Math.abs(samples[best].ms - center) ? j : best),
      0,
    )
    candidates.set(i, (candidates.get(i) || 0) + 0.018)
  }
  const last = samples.length - 1
  if (motion[last] || candidates.size === 0) candidates.set(last, Math.max(0.009, candidates.get(last) || 0))
  while (chosen.length < limit) {
    let best,
      high = 0
    for (const [i, weight] of candidates) {
      const before = chosen.findLast((j) => j <= i),
        after = chosen.find((j) => j > i)
      const neighbors = after === undefined ? [before] : [before, after]
      const gap = Math.min(...neighbors.map((j) => Math.abs(samples[j].ms - samples[i].ms)))
      if (!gap) continue
      const novelty = Math.min(...neighbors.map((j) => difference(samples[j].pixels, samples[i].pixels)))
      if (novelty < 0.003 || (gap < 350 && novelty < 0.012)) continue
      // A moving tooltip can generate many nearly identical transitions.
      const score = (weight + Math.min(0.04, novelty)) * Math.min(1, gap / 2600)
      if (gap < 1500 && novelty < 0.035 && samples.at(-1).ms > 3000) continue
      if (score > high) {
        best = i
        high = score
      }
    }
    if (best === undefined) break
    chosen.push(best)
    chosen.sort((a, b) => a - b)
  }
  return chosen.map((i) => samples[i].ms)
}
function associate(phrases, frames) {
  const rows = phrases.map((p) => ({ ...p }))
  for (const ms of frames) {
    const distance = (r) => Math.max(0, r.ms - ms, ms - (r.end ?? r.ms))
    const match = rows
      .filter((r) => r.frame == null && distance(r) <= 1500)
      .sort((a, b) => distance(a) - distance(b))[0]
    if (match) match.frame = ms
    else if (ms === frames[0] && rows[0] && rows[0].ms - ms <= 3000) rows[0].frame = ms
    else rows.push({ ms, frame: ms, text: '' })
  }
  if (!rows.length) rows.push({ ms: 0, text: '' })
  return rows.sort((a, b) => a.ms - b.ms)
}
// Keep each edited phrase in a single Markdown cell, including pasted multiline text.
function transcriptCell(text) {
  return text.split(/[\r\n]+/).map(line => line.trim()).filter(Boolean).join(' ').replace(/[\\|]/g, '\\$&')
}
function payload(rows, slots) {
  const events = rows.filter((r) => r.text.trim()).map((r) => ({ ms: r.ms, text: r.text.trim() }))
  const selected = rows.filter((r) => r.include).sort((a, b) => a.frame - b.frame)
  if (selected.length > Math.min(8, slots)) throw Error('Choose fewer screenshots.')
  const files = selected.map((row, i) => {
    const name = `screen-${String(i + 1).padStart(2, '0')}-${String(row.frame).padStart(6, '0')}ms.jpg`
    events.push({ ms: row.frame, text: `Screenshot: ${name}` })
    return { name, data: row.image.split(',')[1] }
  })
  if (!events.length) throw Error('Include a screenshot or some text.')
  const text =
    'Screen recording\n\n| Timestamp | Transcript |\n| --- | --- |\n' +
    events
      .sort((a, b) => a.ms - b.ms)
      .map((e) => `| ${stamp(e.ms)} | ${transcriptCell(e.text)} |`)
      .join('\n')
  if (text.length > 50000) throw Error('Shorten the transcript.')
  if (files.reduce((n, f) => n + f.data.length, 0) > 30 * 1024 * 1024) throw Error('Choose fewer screenshots.')
  return { v: 1, text, files }
}
export { select, associate, payload, stamp }
