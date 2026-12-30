import { parse, type DefaultTreeAdapterMap } from 'parse5'

// Render a miniature from inert text only. Never start a browser, execute the
// document or load its subresources while scrolling through a conversation.
export function htmlThumbnail(bytes: Buffer) {
  const source = bytes.subarray(0, 96 * 1024).toString('utf8')
  const skip = new Set(['script', 'style', 'noscript', 'iframe', 'svg', 'template', 'object', 'form'])
  const lines: string[] = []
  let title = '', heading = '', length = 0
  function visit(node: DefaultTreeAdapterMap['node'], depth: number, section: string) {
    if (depth > 48 || length >= 640) return
    if ('tagName' in node) {
      if (skip.has(node.tagName) || node.attrs.some(a => a.name === 'hidden' || (a.name === 'aria-hidden' && a.value === 'true'))) return
      if (node.tagName === 'title' || (node.tagName === 'h1' && !heading)) section = node.tagName
    }
    if ('value' in node) {
      const text = node.value.trim().replace(/\s+/g, ' ').slice(0, 640)
      if (!text) return
      if (section === 'title') title = text
      else if (section === 'h1') heading += ` ${text}`
      else { lines.push(text); length += text.length }
    }
    if ('childNodes' in node) for (const child of node.childNodes) visit(child, depth + 1, section)
  }
  visit(parse(source), 0, '')
  return { title: (heading.trim() || title || lines.shift() || '').slice(0, 100), excerpt: lines.join(' ').slice(0, 600) }
}
