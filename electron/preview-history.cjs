const { readFileSync, writeFileSync, renameSync, mkdirSync, statSync } = require('node:fs')
const path = require('node:path')

// Only successful local connections enter this profile-local, bounded history.
function previewHistory({ file, validateURL }) {
  let entries = [], warning = null
  function address(value) {
    const url = new URL(validateURL(value))
    url.search = ''; url.hash = ''
    return url.href
  }
  function name(value, url) {
    const title = typeof value === 'string' ? value.replace(/[\u0000-\u001f\u007f]/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 160) : ''
    return title && !/^https?:\/\//i.test(title) && title !== url ? title : new URL(url).host
  }
  if (file) {
    try {
      if (statSync(file).size <= 256 * 1024) {
        const saved = JSON.parse(readFileSync(file, 'utf8'))
        if (saved.version === 1 && Array.isArray(saved.entries)) {
          for (const item of saved.entries.slice(0, 100)) {
            try {
              const url = address(item.url)
              if (!Number.isFinite(item.lastConnectedAt) || item.lastConnectedAt < 0 || entries.some(entry => entry.url === url)) continue
              entries.push({ url, name: name(item.name, url), lastConnectedAt: item.lastConnectedAt })
            } catch { /* discard invalid or no-longer-allowed targets */ }
          }
          entries.sort((a, b) => b.lastConnectedAt - a.lastConnectedAt)
          entries = entries.slice(0, 20)
        }
      }
    } catch { /* Missing or damaged history must not prevent preview startup. */ }
  }
  function save() {
    warning = null
    if (!file) return
    try {
      mkdirSync(path.dirname(file), { recursive: true })
      writeFileSync(`${file}.tmp`, JSON.stringify({ version: 1, entries }), { mode: 0o600 })
      renameSync(`${file}.tmp`, file)
    } catch { warning = 'Could not save recent connections. Changes are available in this window only.' }
  }
  return {
    list: () => entries.map(entry => ({ ...entry })),
    get warning() { return warning },
    remember(value, title) {
      const url = address(value)
      entries = [{ url, name: name(title, url), lastConnectedAt: Date.now() }, ...entries.filter(entry => entry.url !== url)].slice(0, 20)
      save()
    },
    updateTitle(value, title) {
      const url = address(value), entry = entries.find(entry => entry.url === url)
      if (!entry) return
      const next = name(title, url)
      if (entry.name !== next) { entry.name = next; save() }
    },
    clear() { entries = []; save() },
  }
}

module.exports = { previewHistory }
