const { test } = require('node:test')
const assert = require('node:assert/strict')
const { previewURL, hushRotation } = require('../electron/app-preview.cjs')
require('./preview-history.test.cjs')

test('Hush shows all four scenes per round without repeating across rounds', () => {
  const next = hushRotation()
  let previous
  for (let round = 0; round < 20; round++) {
    const scenes = Array.from({ length: 4 }, next)
    assert.notEqual(scenes[0], previous)
    previous = scenes.at(-1)
    assert.deepEqual(scenes.sort(), ['fishing', 'lofi', 'sleep', 'watch'])
  }
})

test('preview accepts ports, loopback URLs, routes and IPv6', () => {
  for (const [input, expected] of [
    ['5173', 'http://127.0.0.1:5173/'],
    [' localhost:3000/path?q=1#test ', 'http://localhost:3000/path?q=1#test'],
    ['http://[::1]:8080/', 'http://[::1]:8080/'],
    ['https://localhost:8443', 'https://localhost:8443/'],
  ]) assert.equal(previewURL(input, 43127), expected)
})

test('preview rejects dashboard, remote hosts, credentials, schemes and invalid ports', () => {
  for (const value of [null, {}, '', '0', '65536', 'https://example.com', 'http://localhost.evil:3000',
    'http://user:pass@localhost:3000', 'file:///tmp/index.html', 'javascript:alert(1)',
    'http://192.168.1.2:3000', '43127', 'http://[::1]:43127', 'x'.repeat(4097)]) {
    assert.throws(() => previewURL(value, 43127), undefined, String(value))
  }
})
