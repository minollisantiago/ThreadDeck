const header = '| Timestamp | Transcript |\n| --- | --- |'
const publishedRow = /^\*\*Timestamp\*\* (\d{2}:\d{2}\.\d{3})\n\*\*Transcript\*\* (.+)$/

function record(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object'
}

// Kimaki publishes tables as Discord containers of alternating text and divider
// components. Recover each complete page without consuming buttons, files or other tables.
function transcript(component: unknown) {
  if (!record(component) || component.type !== 17 || component.accessory || !Array.isArray(component.components)) return component
  const parts = component.components
  if (parts.length % 2 !== 1) return component
  const rows = [header]
  for (const [index, part] of parts.entries()) {
    if (!record(part)) return component
    if (index % 2) {
      if (part.type !== 14) return component
      continue
    }
    if (part.type !== 10 || typeof part.content !== 'string') return component
    const match = publishedRow.exec(part.content)
    if (!match) return component
    rows.push(`| ${match[1]} | ${match[2].replaceAll('|', '\\|')} |`)
  }
  return { type: 10, content: rows.join('\n') }
}

function message(value: unknown) {
  if (!record(value) || !record(value.author) || value.author.bot !== true) return value
  const result = { ...value }
  if (Array.isArray(value.components)) result.components = value.components.map(transcript)
  // Older recordings were exported as one [mm:ss.mmm] line per event.
  if (typeof value.content === 'string' && value.content.includes('Screen recording') && /^\*\*ThreadDeck · local operator(?: · queued)?\*\*\r?\n/.test(value.content)) {
    const lines = value.content.split(/\r?\n/)
    const formatted: string[] = []
    const event = /^\[(\d{2}:\d{2}\.\d{3})\] (.+)$/
    for (let i = 0; i < lines.length; i++) {
      formatted.push(lines[i])
      if (lines[i] !== 'Screen recording' || !event.test(lines[i + 1])) continue
      formatted.push('', header)
      for (let row = event.exec(lines[i + 1]); row; row = event.exec(lines[i + 1])) {
        formatted.push(`| ${row[1]} | ${row[2].replace(/[\\|]/g, '\\$&')} |`)
        i++
      }
      if (lines[i + 1]) formatted.push('')
    }
    result.content = formatted.join('\n')
  }
  return result
}

export function screenTranscriptTables(page: unknown) {
  if (!record(page)) return page
  if (Array.isArray(page.messages)) return { ...page, messages: page.messages.map(message) }
  if (Array.isArray(page.changes)) return { ...page, changes: page.changes.map(change =>
    record(change) && change.type === 'upsert' ? { ...change, message: message(change.message) } : change,
  ) }
  return page
}
