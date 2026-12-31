import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-thread-sidebar.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, tap, flatten] = Array.from(['PS', 'OUT', 'tap', 'flatten']).map((k) => support[k])
export const REPORT = '11111111-1111-4111-8111-111111111111'
export const ZONE = 'America/Bogota'
export function request() {
  var today = v.today(ZONE)
  var start = today - (((((new Date(today).getUTCDay() + 6) % 7) + 1) % 7) * 86400000 + 0 * 60000)
  return { from: v.isoDate(start), to: v.isoDate(start + (6 * 86400000 + 0 * 60000)), timezone: ZONE, projects: [] }
}
export function fixture(req = null) {
  var req = req || request()
  var start = v.midnight(req.from, req.timezone)
  var count = (Date.parse(req.to) - Date.parse(req.from)) / 86400000 + 1
  var stamp = (day, minute) => Math.trunc(Number(((start + (day * 86400000 + minute * 60000)) / 1000) * 1000))
  var usage = {
    total: 184200,
    recorded: 12,
    missing: 2,
    input: 9000,
    output: 4200,
    reasoning: 1600,
    cache: { read: 170000, write: 1000 },
    delegated: 3,
  }
  var projects = Array.from([
    ['ThreadDeck', '#f5a0ba', 4.5],
    ['BeautifulData', '#9ccfbd', 2.75],
  ]).map(([name, color, hours]) => ({
    name: name,
    directory: '/fixture/' + name,
    color: color,
    hours: hours,
    sessions: 3,
    usage: usage,
  }))
  var [sessions, blocks] = [[], []]
  for (var [i, [day, minute, duration, project, title, linked, lane, lanes]] of Array.from([
    [0, 480, 120, 0, 'Review the native Calendar layout', true, 0, 2],
    [0, 540, 60, 1, 'Investigate reporting coverage', false, 1, 2],
    [1, 660, 135, 0, 'Plan the café export workflow', false, 0, 1],
    [2, 540, 45, 1, 'Verify retained activity evidence', true, 0, 1],
    [3, 900, 0, 0, 'Isolated event · duration unknown', false, 0, 1],
    [6, 1410, 30, 1, 'Review the midnight boundary', true, 0, 1],
  ]).entries()) {
    if (day >= count) {
      continue
    }
    var p = projects[project]
    var commits = v.present(linked)
      ? [
          {
            hash: 'a'.repeat(40),
            subject: 'Keep report evidence explicit',
            files: ['src/fixture.ts', 'docs/fixture.md'],
            stats: { added: 24, deleted: 7, binary: 0 },
          },
        ]
      : []
    var session = {
      id: `ses_calendar_${i}`,
      title: title,
      directory: p.directory,
      projectDirectory: p.directory,
      project: p.name,
      guild: '1526236793048141935',
      thread: '100000000000000001',
      models: ['openai/gpt-6.1-sol'],
      prompt: 'Inspect the retained evidence before making a change.\nPreserve café and Unicode text.',
      outcome: 'Recorded final response with a scoped recommendation. This is not a current completion audit.',
      status: i === 4 ? 'No final response recorded' : 'Final response',
      color: p.color,
      estimatedHours: duration / 60,
      commits: commits,
      possible: v.present(linked) ? [] : [{ hash: 'b'.repeat(40), subject: 'Possible time-only match', files: ['src/other.ts'] }],
      usage: usage,
    }
    sessions.push(session)
    blocks.push({
      session: session.id,
      day: day,
      start: stamp(day, minute),
      end: stamp(day, v.concat(minute, duration)),
      minute: minute,
      duration: duration,
      lane: lane,
      lanes: lanes,
      usage: usage,
    })
  }
  var daily = [2, 2.25, 0.75, 0, 0, 0, 0.5].slice(0, count)
  var data = {
    week: req.from,
    timezone: req.timezone,
    hours: 5.5,
    daily: daily,
    dates: Array.from(v.range(count)).map((day) => stamp(day, 0)),
    projects: projects,
    sessions: sessions,
    blocks: blocks,
    usage: usage,
    dailyUsage: Array.from({ length: count }, () => [usage]).flat(),
    notes: ['Synthetic coverage only. Unavailable Git evidence is not zero.'],
    method: 'Activity intervals retained from agent events; parallel intervals counted once.',
    repositoryActivity: Array.from(Array.from(projects).entries()).map(([i, p]) => ({
      directory: p.directory,
      days: Array.from(v.range(count)).map((day) => ({
        available: day !== 3,
        commits: v.concat(day, i) % 4,
        files: 2,
        added: 24,
        deleted: 7,
        binary: 0,
        missingStats: 0,
      })),
    })),
    branches: [{ project: 'ThreadDeck', name: 'prototype/rune-client', commits: 3 }],
    unattributedBranchCommits: 1,
    possibleCommits: 2,
    inventory: Array.from(projects).map((p) => ({ project: p.name, sessions: 3, excludedSubagents: 1 })),
    summary: {
      lines: [
        'Reviewed interface evidence and planned focused improvements.',
        'Research and planning can succeed without commits.',
      ],
      followups: v.present(sessions)
        ? [{ id: sessions[0].id, text: 'Verify the Calendar presentation against retained evidence.' }]
        : [],
    },
  }
  return {
    report: { id: REPORT, generatedAt: Math.trunc(Number((Date.now() / 1000) * 1000)), request: req, data: data },
    refreshing: false,
    error: null,
  }
}
export class Handler extends support.SidebarHandler {
  static mode = 'normal'
  static reads = 0
  static refreshes = 0
  async do_GET() {
    if (this.path === '/api/plugins') {
      this.send_json({ plugins: [{ id: 'calendar', enabled: true, available: true, reason: null, timezone: ZONE }] })
    } else {
      await super.do_GET()
    }
  }
  async do_POST() {
    if (
      this.path === '/api/plugins/calendar/refresh' &&
      v.contains(['first-open', 'lost-ack', 'stale', 'manual', 'pending', 'reopen'], this.mode)
    ) {
      var value = JSON.parse(this.body)
      v.check(v.equal(value, request()))
      Handler.refreshes += 1
      if (this.mode === 'lost-ack') {
        return this.send_json({ error: 'Synthetic lost acknowledgement' }, 503)
      }
      if (v.contains(['stale', 'manual', 'pending', 'reopen'], this.mode)) {
        return this.send_json({ ...fixture(value), refreshing: true })
      }
      return this.send_json({ report: null, refreshing: true, error: null })
    }
    if (v.contains(['/api/plugins/calendar/read', '/api/plugins/calendar/saved'], this.path)) {
      var value = JSON.parse(this.body)
      Handler.reads += 1
      if (this.mode === 'error' || (this.mode === 'cached-error' && Handler.reads > 1)) {
        this.send_json({ error: 'Synthetic Calendar report unavailable' }, 503)
        return null
      }
      var report = fixture(v.present(this.path.endsWith('/read')) ? value : request())
      var stale = this.mode === 'stale' || (this.mode === 'reopen' && Handler.reads > 1)
      if (this.mode === 'pending' || (v.present(stale) && !v.present(Handler.refreshes))) {
        report.report.generatedAt -= 300000
        report.refreshing = v.present(Handler.refreshes)
      } else {
        if (v.contains(['stale', 'manual', 'reopen'], this.mode) && v.present(Handler.refreshes)) {
          report.report.id = '22222222-2222-4222-8222-222222222222'
          report.report.data.sessions[0].title = 'Newly collected activity'
        }
      }
      if (v.contains(['first-open', 'lost-ack'], this.mode) && !v.present(Handler.refreshes)) {
        report.report = null
      }
      if (this.mode === 'collecting') {
        report.refreshing = true
      }
      this.send_json(report)
    } else {
      await super.do_POST()
    }
  }
}
export async function main() {
  fs.writeFileSync(path.join(OUT, 'calendar-ui-fixture.json'), JSON.stringify(fixture()), 'utf8')
  if (v.contains(process.argv.slice(1), '--write-fixture')) {
    return null
  }
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'calendar-ui-verify-'))
    try {
      var root = tmp
      var source = v.get(
        process.env,
        'THREADDECK_CALENDAR_VERIFY_EXE',
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
      )
      v.copy(source, path.join(root, 'Calendar-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      async function capture(name, events = [], light = false, mode = 'normal', scale = 1) {
        ;[Handler.mode, Handler.reads, Handler.refreshes] = [mode, 0, 0]
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({ mode: v.present(light) ? 'light' : 'dark', dark: 'charcoal', filter: 'all' }),
          'utf8',
        )
        fs.writeFileSync(
          path.join(scenario, 'input.json'),
          JSON.stringify({ events: [tap(0.8, 'rail-plugins'), tap(1.4, 'plugin-calendar-open'), ...events] }),
          'utf8',
        )
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$p=Start-Process -FilePath '${win}\\Calendar-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','5','--size','1440x940','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode`
        var result = await v.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], {
          capture_output: true,
          text: true,
          timeout: 60,
        })
        v.check(result.returncode === 0, () => [
          result.stdout,
          result.stderr,
          fs.readFileSync(path.join(scenario, 'stderr.log'), 'utf8'),
        ])
        var gpu = JSON.parse(fs.readFileSync(path.join(scenario, 'gpu.json'), 'utf8'))
        v.check(v.present(gpu.hardware) && gpu.backend === 'Dx12', () => gpu)
        var nodes = flatten(JSON.parse(fs.readFileSync(path.join(scenario, 'tree.json'), 'utf8')))
        for (var file of ['tree.json', 'screen.png']) {
          v.copy(path.join(scenario, file), path.join(OUT, `calendar-ui-${name}-${file}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        return nodes
      }
      function has(nodes, key) {
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => key)
      }
      for (var [mode, events] of [
        ['manual', [tap(2.3, 'calendar-collect')]],
        ['stale', []],
        ['reopen', [tap(2, 'rail-threads'), tap(2.6, 'rail-calendar')]],
      ]) {
        var nodes = await capture(mode, events, undefined, mode)
        has(nodes, 'calendar-block-0')
        v.check(Handler.refreshes === 1 && v.equal(Handler.reads, mode === 'stale' ? 2 : 3), () => [
          mode,
          Handler.refreshes,
          Handler.reads,
        ])
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-status' && v.contains(n.label, 'Calendar updated')),
          ),
        )
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-collect' && v.get(n, 'focusable') === true)),
        )
        v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'label', ''), 'Newly collected activity'))))
      }
      var nodes = await capture('pending', undefined, undefined, 'pending')
      v.check(Handler.refreshes === 1 && Handler.reads >= 2)
      has(nodes, 'calendar-block-0')
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) =>
              v.get(n, 'key') === 'calendar-status' &&
              v.contains(n.label, 'Updating calendar') &&
              v.contains(n.label, 'Collecting'),
          ),
        ),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-collect' && v.get(n, 'focusable') === false)))
      if (v.contains(process.argv.slice(1), '--refresh-only')) {
        console.log('PASS: stale and manual refresh, cached grid, busy and ready indicators, updated events')
        return null
      }
      var open_dates = [tap(2.0, 'calendar-settings'), tap(2.4, 'calendar-pick-from')]
      var nodes = await capture('month', open_dates)
      has(nodes, 'calendar-month')
      var start = Date.parse(request().from)
      var tomorrow = String(v.isoDate(start + (1 * 86400000 + 0 * 60000)))
      var nodes = await capture(
        'date-keyboard',
        open_dates.concat([
          { t: 2.8, type: 'key', name: 'Right' },
          { t: 3.1, type: 'key', name: 'Enter' },
        ]),
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-from' && v.equal(v.get(n, 'text'), tomorrow))),
      )
      var nodes = await capture(
        'date-pointer',
        open_dates.concat([
          tap(2.9, 'calendar-date-' + tomorrow),
          tap(3.4, 'calendar-pick-to'),
          tap(3.8, 'calendar-month-next'),
          { t: 4.2, type: 'key', name: 'Escape' },
        ]),
      )
      for (var [key, value] of [
        ['calendar-from', tomorrow],
        ['calendar-to', request().to],
      ]) {
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key) && v.equal(v.get(n, 'text'), value))))
      }
      v.check(Handler.reads === 1)
      if (v.contains(process.argv.slice(1), '--dates-only')) {
        return null
      }
      var hover = [{ t: 2.3, type: 'move', key: 'calendar-block-0' }]
      var nodes = await capture('hover', hover)
      has(nodes, 'calendar-event-preview')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Confirmed commits')))
      var nodes = await capture('hover-dismiss', hover.concat([{ t: 3.3, type: 'key', name: 'Escape' }]))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-event-preview')))
      if (v.contains(process.argv.slice(1), '--hover-only')) {
        return null
      }
      var nodes = await capture('first-open', undefined, undefined, 'first-open')
      v.check(Handler.refreshes === 1 && Handler.reads >= 2, () => [Handler.refreshes, Handler.reads])
      has(nodes, 'calendar-block-0')
      var nodes = await capture('lost-ack', undefined, undefined, 'lost-ack')
      has(nodes, 'calendar-collection-status')
      v.check(Handler.refreshes === 1)
      if (v.contains(process.argv.slice(1), '--first-open')) {
        return null
      }
      for (var light of [false, true]) {
        var nodes = await capture(v.present(light) ? 'light' : 'dark', undefined, light)
        for (var key of [
          'calendar-workspace',
          'calendar-timeline',
          'calendar-day-0',
          'calendar-block-0',
          'calendar-summary',
          'calendar-repository-table',
        ]) {
          has(nodes, key)
        }
      }
      var nodes = await capture('project-filter', [tap(2.2, 'calendar-summary-project-0')])
      v.check(
        !v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-block-1' && !v.present(v.get(n, 'exiting')))),
      )
      var nodes = await capture('project-clear', [tap(2.2, 'calendar-summary-project-0'), tap(2.9, 'calendar-summary-project-0')])
      has(nodes, 'calendar-block-1')
      var nodes = await capture('detail', [tap(2.3, 'calendar-block-0')])
      has(nodes, 'calendar-detail')
      var nodes = await capture('unlinked-detail', [tap(2.3, 'calendar-block-1')])
      has(nodes, 'calendar-detail-evidence')
      var nodes = await capture('settings', [tap(2.3, 'calendar-settings')])
      has(nodes, 'calendar-from')
      for (var day of [0, 3]) {
        var nodes = await capture('repository-' + String(day), [tap(2.3, `calendar-repository-0-${day}`)])
        has(nodes, 'calendar-repository-dialog')
      }
      var nodes = await capture('tokens', [tap(2.3, 'calendar-token-toggle')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Reasoning¹')))
      var nodes = await capture('coverage', [
        { t: 2.0, type: 'wheel', key: 'calendar-sidebar', dy: -4000 },
        tap(2.8, 'calendar-coverage-toggle'),
      ])
      has(nodes, 'calendar-coverage')
      var nodes = await capture('detail-source', [tap(2.3, 'calendar-block-0'), tap(3.0, 'calendar-detail-source-toggle')])
      has(nodes, 'calendar-detail-source')
      var nodes = await capture('detail-close', [tap(2.3, 'calendar-block-0'), tap(3.0, 'calendar-detail-close')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-detail')))
      var nodes = await capture('linked-session-check', [tap(2.3, 'calendar-block-0'), tap(3.0, 'calendar-open-session')])
      has(nodes, 'calendar-detail-error')
      var nodes = await capture('scroll-read', [
        { t: 2.0, type: 'wheel', key: 'calendar-timeline', dy: -200 },
        tap(2.8, 'calendar-read'),
      ])
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-block-0' && v.get(n, 'rect', [0, 999])[1] < 100)),
      )
      var nodes = await capture('saved', [
        tap(2.0, 'calendar-settings'),
        tap(2.3, 'calendar-settings-advanced'),
        tap(2.8, 'calendar-saved-id'),
        { t: 3.0, paste: REPORT },
        tap(3.5, 'calendar-saved-open'),
      ])
      has(nodes, 'calendar-block-0')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'calendar-collect' && v.get(n, 'focusable') === false)))
      var nodes = await capture('invalid-range', [
        tap(2.1, 'calendar-settings'),
        tap(2.5, 'calendar-from'),
        { t: 2.7, type: 'key', name: 'a', cmd: true, ctrl: true },
        { t: 2.8, paste: '2026-02-30' },
        tap(3.3, 'calendar-apply'),
      ])
      has(nodes, 'calendar-settings-error')
      var nodes = await capture('previous', [tap(2.3, 'calendar-previous')])
      has(nodes, 'calendar-block-0')
      var nodes = await capture('next', [tap(2.3, 'calendar-next')])
      has(nodes, 'calendar-block-0')
      var nodes = await capture('this-week', [tap(2.3, 'calendar-this-week')])
      has(nodes, 'calendar-block-0')
      var nodes = await capture('read', [tap(2.3, 'calendar-read')])
      v.check(Handler.reads >= 2)
      var nodes = await capture('error', undefined, undefined, 'error')
      has(nodes, 'calendar-error')
      var nodes = await capture('cached-error', [tap(2.3, 'calendar-read')], undefined, 'cached-error')
      has(nodes, 'calendar-error')
      has(nodes, 'calendar-block-0')
      var nodes = await capture('collecting', undefined, undefined, 'collecting')
      has(nodes, 'calendar-status')
      var nodes = await capture('hidden', [tap(2.3, 'sidebar-toggle')])
      v.check(
        v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'sidebar-slot' && v.contains(n, 'rect'))
            .map((n) => n.rect[2]),
        ) === 0,
      )
      await capture('scale-125', undefined, undefined, undefined, 1.25)
      console.log('PASS: Windows Calendar scenarios with isolated synthetic collections.')
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
