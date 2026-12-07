const { test } = require('node:test')
const assert = require('node:assert/strict')
const { mkdtempSync, readFileSync, writeFileSync, rmSync } = require('node:fs')
const { tmpdir } = require('node:os')
const path = require('node:path')
const { previewHistory } = require('../electron/preview-history.cjs')
const { previewURL } = require('../electron/app-preview.cjs')
const validateURL = value => previewURL(value, 43127)

test('recent apps persist names and canonical safe addresses, deduplicate, and clear', () => {
  const directory = mkdtempSync(path.join(tmpdir(), 'threaddeck-history-'))
  try {
    const file = path.join(directory, 'history.json')
    const history = previewHistory({ file, validateURL })
    history.remember('http://localhost:5173/docs?token=private#secret', '  My\nApp  ')
    history.remember('3000', '')
    history.remember('http://localhost:5173/docs?other=secret', 'My App v2')
    assert.equal(history.list().length, 2)
    assert.equal(history.list()[0].name, 'My App v2')
    assert.equal(history.list()[0].url, 'http://localhost:5173/docs')
    assert.equal(history.list()[1].name, '127.0.0.1:3000')
    assert.ok(!readFileSync(file, 'utf8').includes('private'))
    assert.ok(!readFileSync(file, 'utf8').includes('secret'))
    const restored = previewHistory({ file, validateURL })
    assert.deepEqual(restored.list(), history.list())
    const timestamp = restored.list()[0].lastConnectedAt
    restored.updateTitle('http://localhost:5173/docs', '<img src=x onerror=alert(1)>')
    assert.equal(restored.list()[0].name, '<img src=x onerror=alert(1)>')
    assert.equal(restored.list()[0].lastConnectedAt, timestamp)
    restored.clear()
    assert.deepEqual(previewHistory({ file, validateURL }).list(), [])
  } finally { rmSync(directory, { recursive: true, force: true }) }
})

test('history is bounded and rejects remote, credentialed, dashboard and damaged saved data', () => {
  const directory = mkdtempSync(path.join(tmpdir(), 'threaddeck-history-'))
  try {
    const file = path.join(directory, 'history.json')
    const history = previewHistory({ file, validateURL })
    for (let port = 5000; port < 5025; port++) history.remember(String(port), 'App')
    assert.equal(history.list().length, 20)
    assert.equal(history.list()[0].url, 'http://127.0.0.1:5024/')
    for (const url of ['http://example.com', 'http://u:p@localhost:5173', '43127']) assert.throws(() => history.remember(url, 'No'))
    writeFileSync(file, JSON.stringify({ version: 1, entries: [
      { url: 'http://evil.example', name: 'Remote', lastConnectedAt: 2 },
      { url: 'http://localhost:43127', name: 'Dashboard', lastConnectedAt: 2 },
      { url: 'http://localhost:5173', name: 'Kept', lastConnectedAt: 1 },
      { url: 'http://localhost:5173', name: 'Duplicate', lastConnectedAt: 1 },
      { url: 'http://localhost:3000', name: 'Bad timestamp', lastConnectedAt: 'yesterday' },
      null,
    ] }))
    assert.equal(previewHistory({ file, validateURL }).list().length, 1)
    writeFileSync(file, 'damaged JSON')
    assert.deepEqual(previewHistory({ file, validateURL }).list(), [])
  } finally { rmSync(directory, { recursive: true, force: true }) }
})

test('a persistence failure retains usable memory and reports that changes were not saved', () => {
  const directory = mkdtempSync(path.join(tmpdir(), 'threaddeck-history-'))
  try {
    const parent = path.join(directory, 'not-a-directory')
    writeFileSync(parent, 'existing file')
    const history = previewHistory({ file: path.join(parent, 'history.json'), validateURL })
    history.remember('5173', 'Still usable')
    assert.equal(history.list()[0].name, 'Still usable')
    assert.match(history.warning, /Could not save/)
    assert.equal(readFileSync(parent, 'utf8'), 'existing file')
  } finally { rmSync(directory, { recursive: true, force: true }) }
})
