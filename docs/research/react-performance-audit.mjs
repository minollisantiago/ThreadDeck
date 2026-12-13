// Read-only performance probe: instrument frozen temporary bundles, not app source.
// Run: node docs/research/react-performance-audit.mjs
import { build } from 'esbuild'
import { chromium, expect } from '@playwright/test'
import { createServer } from 'node:http'
import { readFile, writeFile, mkdtemp, readdir, mkdir, cp } from 'node:fs/promises'
import { execFileSync } from 'node:child_process'
import path from 'node:path'
import os from 'node:os'
import assert from 'node:assert/strict'

const root = process.cwd()
const temporary = await mkdtemp('/tmp/opencode/threaddeck-react-audit-')
const commit = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim()
// Freeze source so edits during a run cannot affect individual samples.
const source = path.join(temporary, 'source')
await mkdir(source)
const working = process.env.AUDIT_SOURCE !== 'committed'
const sourceRoot = !process.env.AUDIT_SOURCE || ['working', 'committed'].includes(process.env.AUDIT_SOURCE) ? root : process.env.AUDIT_SOURCE
if (working) {
  for (const directory of ['src', 'shared']) await cp(path.join(sourceRoot, directory), path.join(source, directory), { recursive: true })
} else execFileSync('tar', ['-x', '-C', source], { input: execFileSync('git', ['archive', commit, 'src', 'shared'], { maxBuffer: 64 * 1024 * 1024 }) })
const variants = [process.env.AUDIT_LABEL || 'current']
const streaming = process.env.AUDIT_LABEL?.startsWith('stream-')
const thread = '100000000000000001'
const createdAt = new Date().toISOString()
const sessions = Array.from({ length: 24 }, (_, i) => ({ id: `ses_audit_${i}`, threadId: String(BigInt(thread) + BigInt(i)), projectId: 'audit', guildId: null, title: `Audit session ${i}`, status: 'input', agentCount: 0, updatedAt: process.env.AUDIT_LABEL?.startsWith('wave2-') ? Date.parse('2026-12-01T13:00:00Z') : Date.now() }))
const snapshot = () => ({ health: 'connected', checkedAt: Date.now(), lastSuccessAt: Date.now(), attentionAvailable: true, inventoryLimited: false, message: null, projects: [{ id: 'audit', name: 'Audit fixture', directory: '/fixture', sessions }] })
const message = i => ({ id: String(BigInt(thread) + 100n + BigInt(i)), channel_id: thread, timestamp: '2026-12-01T13:00:00Z', author: { id: i % 3 === 0 ? 'human' : 'bot', username: i % 3 === 0 ? 'Operator' : 'Kimaki', bot: i % 3 !== 0 }, content: `## Message ${i}\n\nA representative **Markdown** response with [documentation](https://react.dev).\n\n- First observation\n- Second observation\n\n\`\`\`ts\nconst value = ${i}\nconsole.log(value)\n\`\`\`\n\n| Item | Status |\n| --- | --- |\n| Rendering | Pending |`, attachments: [], components: [], embeds: [] })
let history = [], cursor = 0
const polls = new Set(), streams = new Set()
const bundleBytes = {}
for (const variant of variants) {
  const counters = { 'src/App.tsx': ['Dashboard', 'App'], 'src/chat/pane.tsx': ['ConversationPane'], 'src/chat/messages.tsx': ['PublishedMessages', 'PublishedGroupView', 'PublishedMessageBody'], 'src/chat/markdown.tsx': ['ChatMarkdown'], 'src/components/session-row.tsx': ['SessionRow'], 'src/chat/message-groups.ts': ['groupPublishedMessages', 'displayPublishedMessage'], 'src/chat/published-markdown.ts': ['publishedMarkdown'] }
  await build({
    stdin: { contents: `import React, { Profiler } from 'react'; import { createRoot } from 'react-dom/client'; import App from './src/App'; import { TooltipProvider } from './src/components/ui/tooltip';
      window.__audit = { counts: {}, commits: [], writes: 0, storageMs: 0, longTasks: [], frames: [] };
      // Drive the root clock manually so it cannot contaminate typing samples.
      const interval = window.setInterval.bind(window); window.setInterval = (callback, ms, ...args) => { if (ms === 1000) { window.__auditTick = () => callback(...args); return 2147483647 } return interval(callback, ms, ...args) };
      const set = Storage.prototype.setItem; Storage.prototype.setItem = function(...args) { const start = performance.now(); const out = set.apply(this, args); window.__audit.writes++; window.__audit.storageMs += performance.now() - start; return out };
      new PerformanceObserver(list => window.__audit.longTasks.push(...list.getEntries().map(e => e.duration))).observe({ type: 'longtask', buffered: false });
      let last = performance.now(); function frame(now) { window.__audit.frames.push(now - last); last = now; requestAnimationFrame(frame) }; requestAnimationFrame(frame);
      localStorage.setItem('threaddeck:chat-last-session', 'ses_audit_0');
      localStorage.setItem('threaddeck:profile', JSON.stringify({selection:'local',profile:null}));
      createRoot(document.getElementById('root')).render(<Profiler id="app" onRender={(id, phase, actualDuration) => window.__audit.commits.push({phase,ms:actualDuration})}><TooltipProvider><App /></TooltipProvider></Profiler>);`, resolveDir: source, loader: 'tsx' },
    outfile: path.join(temporary, `${variant}.js`), nodePaths: [path.join(root, 'node_modules')], bundle: true, minify: true, splitting: false, format: 'esm', jsx: 'automatic', define: { 'process.env.NODE_ENV': '"production"' }, alias: { 'react-dom/client': 'react-dom/profiling' }, loader: { '.css': 'empty' },
    plugins: [{ name: 'audit-only-instrumentation', setup(builder) {
      builder.onResolve({ filter: /\.css\?raw$/ }, args => ({ path: path.resolve(args.resolveDir, args.path.slice(0, -4)), namespace: 'raw-css' }))
      builder.onLoad({ filter: /.*/, namespace: 'raw-css' }, async args => ({ contents: await readFile(args.path, 'utf8'), loader: 'text' }))
      builder.onLoad({ filter: /\.(tsx?)$/ }, async args => {
        const relative = path.relative(source, args.path)
        if (!counters[relative]) return
        let contents = await readFile(args.path, 'utf8')
        for (const name of counters[relative]) {
          // Locate the body after the typed parameter list, not a props type's brace.
          const start = contents.indexOf(`function ${name}(`)
          if (start < 0) { if (['PublishedGroupView', 'PublishedMessageBody'].includes(name)) continue; throw new Error(`Missing ${name}`) }
          let depth = 1, at = contents.indexOf('(', start) + 1
          for (; depth; at++) { if (contents[at] === '(') depth++; if (contents[at] === ')') depth-- }
          const body = contents.indexOf('{', at)
          contents = contents.slice(0, body + 1) + ` window.__audit.counts.${name} = (window.__audit.counts.${name} || 0) + 1; ` + contents.slice(body + 1)
        }
        return { contents, loader: 'tsx' }
      })
    } }],
  })
  bundleBytes[variant] = (await readFile(path.join(temporary, `${variant}.js`))).length
}
const cssFiles = (await readdir('dist/assets')).filter(name => name.endsWith('.css'))
const server = createServer(async (request, response) => {
  const url = new URL(request.url, 'http://localhost'), pathname = url.pathname
  const json = value => { response.setHeader('Content-Type', 'application/json'); response.end(JSON.stringify(value)) }
  if (pathname === '/api/events') { streams.add(response); response.writeHead(200, { 'Content-Type': 'text/event-stream' }); response.write(`event: snapshot\ndata: ${JSON.stringify(snapshot())}\n\n`); response.on('close', () => streams.delete(response)); return }
  if (pathname === '/api/snapshot') return json(snapshot())
  if (pathname === '/api/chat/info') return json({ protocol: 1, kimakiVersion: '1.4.0', actor: 'local-operator', capabilities: ['history', 'changes', 'prompt', 'catalog'] })
  if (pathname.endsWith('/catalog')) return json({ entries: [] })
  if (pathname.endsWith('/messages')) return json({ messages: history, cursor: `audit:${cursor}`, before: null, stale: false })
  if (pathname.endsWith('/changes')) { polls.add(response); response.on('close', () => polls.delete(response)); return }
  if (pathname.startsWith('/api/')) { response.statusCode = 404; return json({ error: 'Unavailable fixture endpoint' }) }
  try {
    if (pathname.endsWith('.js')) { response.setHeader('Content-Type', 'text/javascript'); return response.end(await readFile(path.join(temporary, path.basename(pathname)))) }
    if (pathname.startsWith('/assets/')) { response.setHeader('Content-Type', 'text/css'); return response.end(await readFile(path.join(root, 'dist', pathname))) }
    if (pathname.startsWith('/fonts/')) { response.setHeader('Content-Type', 'font/woff2'); return response.end(await readFile(path.join(root, 'public', pathname))) }
    response.setHeader('Content-Type', 'text/html'); response.end(`<!doctype html><html><head>${cssFiles.map(file => `<link rel="stylesheet" href="/assets/${file}">`).join('')}</head><body><div id="root"></div><script type="module" src="/${url.searchParams.get('variant') || 'baseline'}.js"></script></body></html>`)
  } catch { response.writeHead(404).end() }
})
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
const browser = await chromium.launch({ headless: true })
const results = []
function percentile(values, p) { const sorted = [...values].sort((a, b) => a - b); return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * p))] || 0 }
try {
  for (const size of (process.env.AUDIT_SIZES || '10,50,150').split(',').map(Number)) for (const variant of variants) for (let repeat = 0; repeat < Number(process.env.AUDIT_REPEATS || 3); repeat++) {
    history = Array.from({ length: size }, (_, i) => message(i)); cursor = 0
    if (streaming) { sessions[0] = { ...sessions[0], status: 'working', agentCount: 1 }; assert.equal(history.at(-1).author.bot, true, 'Streaming fixtures must end with a bot response') }
    const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } })
    const errors = []; page.on('pageerror', error => errors.push(error.message))
    const cdp = await page.context().newCDPSession(page)
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 })
    await page.goto(`http://127.0.0.1:${server.address().port}/?variant=${variant}`)
    await page.getByRole('textbox', { name: 'Write a prompt' }).waitFor().catch(async error => { console.error({ errors, body: await page.locator('body').innerText() }); throw error })
    await page.waitForFunction(size => document.querySelectorAll('[data-message-id]').length === size, size)
    await page.waitForTimeout(250)
    const reset = () => page.evaluate(() => { window.__audit.counts = {}; window.__audit.commits = []; window.__audit.writes = 0; window.__audit.storageMs = 0; window.__audit.longTasks = []; window.__audit.frames = [] })
    const capture = async scenario => {
      const metrics = await page.evaluate(() => ({ ...window.__audit, nodes: document.querySelectorAll('*').length }))
      results.push({ size, variant, repeat, scenario, counts: metrics.counts, commits: metrics.commits.length, renderTotalMs: metrics.commits.reduce((sum, c) => sum + c.ms, 0), renderP95Ms: percentile(metrics.commits.map(c => c.ms), .95), renderMaxMs: Math.max(0, ...metrics.commits.map(c => c.ms)), writes: metrics.writes, storageMs: metrics.storageMs, longTasks: metrics.longTasks.length, longestTaskMs: Math.max(0, ...metrics.longTasks), frameP95Ms: percentile(metrics.frames, .95), nodes: metrics.nodes, errors })
    }
    if (streaming) {
      const publish = async changes => {
        await expect.poll(() => polls.size).toBeGreaterThan(0)
        cursor++
        for (const poll of [...polls]) { poll.setHeader('Content-Type', 'application/json'); poll.end(JSON.stringify({ cursor: `audit:${cursor}`, stale: false, resync: false, changes })) }
      }
      await reset()
      for (let edit = 1; edit <= 5; edit++) {
        history = history.map((item, index) => index === history.length - 1 ? { ...item, content: item.content + `\n\nStream edit ${edit}`, edited_timestamp: createdAt } : item)
        await publish([{ type: 'upsert', message: history.at(-1) }])
        await page.getByText(`Stream edit ${edit}`, { exact: true }).waitFor()
      }
      await page.waitForTimeout(100); await capture('five-stream-edits')
      await reset()
      history = history.map((item, index) => index === 1 ? { ...item, content: item.content + '\n\nEarlier edit', edited_timestamp: createdAt } : item)
      await publish([{ type: 'upsert', message: history[1] }])
      await page.getByText('Earlier edit', { exact: true }).waitFor()
      await page.waitForTimeout(100); await capture('edit-completed-group')
      await reset()
      const continuation = { ...message(size + 1), id: String(BigInt(history.at(-1).id) + 1n), author: history.at(-1).author, content: 'Live continuation' }
      history = [...history, continuation]
      await publish([{ type: 'upsert', message: continuation }])
      await page.getByText('Live continuation', { exact: true }).waitFor()
      await page.waitForTimeout(100); await capture('append-continuation')
      const copies = await page.getByRole('button', { name: 'Copy Markdown', exact: true }).count()
      await reset()
      sessions[0] = { ...sessions[0], status: 'input', agentCount: 0 }
      for (const stream of streams) stream.write(`event: snapshot\ndata: ${JSON.stringify(snapshot())}\n\n`)
      await expect(page.getByRole('button', { name: 'Copy Markdown', exact: true })).toHaveCount(copies + 1)
      await page.waitForTimeout(100); await capture('finish-response')
      await page.evaluate(() => Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async text => { window.__copied = text } } }))
      await page.locator('.chat-message-group.assistant').last().getByRole('button', { name: 'Copy Markdown', exact: true }).click()
      await page.waitForFunction(() => window.__copied?.includes('Live continuation') && window.__copied.includes('Stream edit 5'))
      console.log(`${variant} ${size} messages repeat ${repeat + 1}: streaming and copy passed`)
      await page.close()
      continue
    }
    await reset(); await page.evaluate(() => window.__auditTick()); await page.waitForTimeout(100); await capture('one-idle-clock-tick')
    await reset(); await page.getByRole('textbox', { name: 'Write a prompt' }).pressSequentially('performance', { delay: 35 }); await page.waitForTimeout(100); await capture('type-11-characters')
    await reset(); await page.getByRole('textbox', { name: 'Write a prompt' }).press('Home'); await page.getByRole('textbox', { name: 'Write a prompt' }).press('ArrowRight'); await page.waitForTimeout(100); await capture('move-caret-twice')
    await reset(); history = history.map((m, i) => i === size - 1 ? { ...m, content: m.content + '\n\nLive edit', edited_timestamp: createdAt } : m); cursor++
    for (const poll of [...polls]) { poll.setHeader('Content-Type', 'application/json'); poll.end(JSON.stringify({ cursor: `audit:${cursor}`, stale: false, resync: false, changes: [{ type: 'upsert', message: history.at(-1) }] })) }
    await page.getByText('Live edit', { exact: true }).waitFor(); await page.waitForTimeout(100); await capture('edit-one-message')
    await reset(); for (const stream of streams) stream.write(`event: snapshot\ndata: ${JSON.stringify(snapshot())}\n\n`)
    await page.waitForTimeout(200); await capture('equivalent-snapshot')
    if (process.env.AUDIT_LABEL?.startsWith('wave2-')) {
      await reset()
      sessions[1] = { ...sessions[1], title: `Background update ${size}/${variant}/${repeat}`, status: 'permission' }
      for (const stream of streams) stream.write(`event: snapshot\ndata: ${JSON.stringify(snapshot())}\n\n`)
      await page.getByRole('button', { name: sessions[1].title, exact: true }).waitFor()
      await page.waitForTimeout(100); await capture('background-session-update')
    }
    console.log(`${variant} ${size} messages repeat ${repeat + 1}: complete`)
    await page.close()
  }
} finally { await browser.close(); server.closeAllConnections(); await new Promise(resolve => server.close(resolve)) }
for (const row of results) {
  assert.deepEqual(row.errors, [], 'Browser must not throw')
  if (row.scenario !== 'move-caret-twice') assert.ok(row.commits > 0 && row.renderTotalMs > 0, 'Profiler must capture actual commits')
  if (row.scenario === 'type-11-characters') {
    assert.equal(row.writes, 11, 'Drive every real draft edit')
    assert.equal(row.counts.ChatMarkdown || 0, ['baseline', 'before'].includes(row.variant) ? row.size * 11 : 0, 'Detect full-history typing rerenders and prove the bailout')
  }
  if ((row.variant.endsWith('after') || row.variant === 'current') && ['one-idle-clock-tick', 'type-11-characters', 'move-caret-twice'].includes(row.scenario)) assert.equal(row.counts.PublishedMessages || 0, 0, 'Clock and draft changes must not render history')
  if ((row.variant.endsWith('after') || row.variant === 'current') && row.scenario === 'move-caret-twice') assert.equal(row.writes, 0, 'Caret movement must not persist every selection event')
  if (row.variant === 'wave2-after') {
    if (['one-idle-clock-tick', 'equivalent-snapshot'].includes(row.scenario)) assert.equal(row.counts.SessionRow || 0, 0, `Unchanged sidebar rows must skip ${row.scenario}: ${JSON.stringify(row.counts)}`)
    if (['equivalent-snapshot', 'background-session-update'].includes(row.scenario)) assert.equal(row.counts.PublishedMessages || 0, 0, 'Inventory updates must not render the selected transcript')
    if (row.scenario === 'background-session-update') assert.equal(row.counts.SessionRow || 0, 1, 'Only the changed background row should render')
  }
  if (row.variant === 'stream-after') {
    const budgets = { 'five-stream-edits': [5, 0, 5], 'edit-completed-group': [1, 1, 1], 'append-continuation': [1, 0, 1], 'finish-response': [0, 1, 1] }
    const [bodies, copies, groups] = budgets[row.scenario]
    assert.equal(row.counts.displayPublishedMessage || 0, bodies, `Only changed messages normalize: ${row.scenario}`)
    assert.equal(row.counts.publishedMarkdown || 0, copies, `Only changed completed groups rebuild copy text: ${row.scenario}`)
    assert.equal(row.counts.PublishedGroupView || 0, groups, `Only affected groups render: ${row.scenario}`)
  }
}
const output = { createdAt, commit, sourceScope: 'Pinned committed HEAD src/shared; pre-existing uncommitted product edits excluded because other sessions are actively editing. No product source changes by audit.', environment: { node: process.version, platform: process.platform, cpu: os.cpus()[0]?.model, chromium: 'Playwright Chromium, headless, 1600x1000, 4x CPU slowdown', react: JSON.parse(await readFile('node_modules/react/package.json', 'utf8')).version }, methodology: 'Actual App/ConversationPane/Markdown with real root TooltipProvider in temporary esbuild production-profiling bundles; existing dist CSS; deterministic synthetic APIs; 24 sidebar sessions; 3 repeats. Root 1000ms interval manually driven once for clock probe and held for other probes. Timings include profiling/counter overhead, not production field INP or FPS. Baseline vs temporary memo(ChatMarkdown) only. All history is initially loaded to isolate scaling (150 messages is an accumulated-history stress case).', checks: 'Browser errors, real profiler commits, exact 11 draft writes, baseline N*11 Markdown renders and memo variant 0: all asserted.', bundleBytes, results }
if (working) {
  output.sourceScope = 'Frozen src/shared working-tree copy: ' + source
  output.methodology = 'Actual working-tree App/ConversationPane/Markdown with root TooltipProvider in temporary production-profiling bundles; existing dist CSS; deterministic APIs; 24 sidebar sessions; 3 repeats; 4x CPU slowdown. The one-second clock is manually driven once and held during other probes. No experimental memo wrapper for before/after labels. History is preloaded (150 messages models accumulated history). Timing includes profiler/counter overhead; not production INP or FPS.'
  output.checks = process.env.AUDIT_LABEL?.startsWith('wave2-')
    ? 'No browser errors; real non-caret commits; 11 durable content edits and zero Markdown calls during typing. wave2-after additionally asserts zero row renders for metadata/unchanged-time clock probes, one row for a background change, and zero transcript renders for both inventory probes. Row timestamps are fixed to an old day to avoid legitimate displayed-time boundary changes.'
    : process.env.AUDIT_LABEL !== 'before' ? 'No browser errors; real commits except caret-only probe; 11 durable content edits; zero Markdown/transcript renders on typing, clock and caret; zero caret storage writes.' : 'No browser errors; real commits; exact 11 draft writes and N*11 Markdown renders on typing.'
}
const outputPath = process.env.AUDIT_OUTPUT || `docs/research/react-performance-${process.env.AUDIT_LABEL || 'current'}.json`
if (streaming) {
  output.methodology = 'Actual frozen app; production-profiling bundle, existing CSS, 4x CPU slowdown, 24 sidebar sessions. Five live edits, one historical group edit, one continuation and response completion. Root clock held throughout. Initial history preloaded. Clipboard assertion verifies the final published Markdown. Timing includes instrumentation overhead, not production INP/FPS.'
  output.checks = 'No browser errors; real React commits; visible live/historical edits and continuation; completion exposes copy; copied text includes final edits. stream-after additionally asserts exact changed-message, group and copy-generation budgets.'
}
await writeFile(outputPath, JSON.stringify(output, null, 2) + '\n')
console.log(`Wrote ${outputPath}`)
