import { test } from 'node:test'
import assert from 'node:assert/strict'
import { select, associate, payload } from './recorder/timeline.js'
import { phrases } from './recorder/speech.cjs'

test('speech gaps and pauses preserve the original clock and group words into editable phrases', () => {
  const words = phrases(
    [
      '[00:00:02.460 --> 00:00:02.590]   Okay,',
      '[00:00:02.590 --> 00:00:03.120]   hover',
      '[00:00:03.120 --> 00:00:03.610]   here.',
      '[00:00:10.010 --> 00:00:11.200]   Notice',
      '[00:00:11.200 --> 00:00:13.480]   this.',
    ].join('\r\n'),
  )
  assert.deepEqual(associate(words, [0, 12720]), [
    { ms: 2460, end: 3610, frame: 0, text: 'Okay, hover here.' },
    { ms: 10010, end: 13480, frame: 12720, text: 'Notice this.' },
  ])
})

test('a moving tooltip does not consume all eight slots and static narration does not duplicate frames', () => {
  const pixels = new Uint8ClampedArray(192 * 108 * 4)
  const samples = Array.from({ length: 164 }, (_, i) => ({ ms: i * 120, pixels }))
  const narration = [
    { ms: 10000, end: 13400 },
    { ms: 13500, end: 16600 },
  ]
  assert.deepEqual(select(samples, 8, narration), [0])
  for (let i = 85; i < 146; i++) {
    const start = i * 100
    samples[i].pixels = pixels.slice().fill(255, start, start + 600)
  }
  const times = select(samples, 8, narration)
  assert.ok(times.length >= 3 && times.length <= 4)
  assert.ok(times.some((ms) => ms >= 10000 && ms < 13400))
  assert.ok(times.some((ms) => ms >= 13500 && ms < 16600))
})

test('a transient UI change and return survive deduplication within the remaining budget', () => {
  const pixels = new Uint8ClampedArray(192 * 108 * 4)
  const hover = pixels.slice()
  hover.fill(255, 0, 700)
  const samples = [0, 400, 800, 1200, 1600].map((ms) => ({ ms, pixels: ms === 800 ? hover : pixels }))
  assert.deepEqual(select(samples, 8), [0, 800, 1200])
  assert.deepEqual(select(samples, 1), [0])
  assert.deepEqual(select(samples, 0), [])
})
test('timed speech, edited text and only included images cross the draft boundary', () => {
  const words = phrases(
    '[00:00:02.100 --> 00:00:03.100]   recording\r\n[00:01:02.000 --> 00:01:03.500]   later\r\n',
  )
  const rows = associate(words, [2000, 62000])
  rows[0].text = 'Edited'
  Object.assign(rows[0], { image: 'data:image/jpeg;base64,/9j/', include: true })
  Object.assign(rows[1], { image: 'secret', include: false })
  const result = payload(rows, 1)
  assert.deepEqual(result.files, [{ name: 'screen-01-002000ms.jpg', data: '/9j/' }])
  assert.equal(result.text, [
    'Screen recording', '', '| Timestamp | Transcript |', '| --- | --- |',
    '| 00:02.000 | Screenshot: screen-01-002000ms.jpg |',
    '| 00:02.100 | Edited |',
    '| 01:02.000 | later |',
  ].join('\n'))
  assert.throws(() => payload(rows, 0))
  assert.throws(() => payload([], 8))
})

test('table cells keep pasted lines, paths and pipes together and count formatting toward the limit', () => {
  const result = payload([{ ms: 610, text: '  Compare A | B\r\n  in C:\\work  ' }], 0)
  assert.equal(result.text.split('\n').at(-1), '| 00:00.610 | Compare A \\| B in C:\\\\work |')
  assert.throws(() => payload([{ ms: 0, text: 'a'.repeat(49960) }], 0), /Shorten/)
})
