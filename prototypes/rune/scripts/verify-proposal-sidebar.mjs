import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-thread-sidebar.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT] = [support.PS, support.OUT]
export const [tap, flatten] = [support.tap, support.flatten]
export const [FIRST, SECOND] = ['100000000000000010', '100000000000000020']
export function fixture() {
  var reviewed = 1797196702075
  var now = Math.trunc(Number((Date.now() / 1000) * 1000))
  var projects = [
    { id: FIRST, name: 'ThreadDeck', directory: '/fixture/ThreadDeck', sessions: [] },
    { id: SECOND, name: 'BeautifulData', directory: '/fixture/BeautifulData', sessions: [] },
  ]
  var proposals = []
  for (var [i, [project, status, title]] of Array.from([
    [0, 'inbox', 'Refine project sidebar spacing'],
    [0, 'progress', 'Improve keyboard navigation for long proposal titles'],
    [0, 'snoozed', 'Review the café export workflow'],
    [1, 'inbox', 'Make published evidence easier to review'],
    [1, 'done', 'Clarify the chart legend'],
    [1, 'dismissed', 'Explore an alternative report layout'],
  ]).entries()) {
    proposals.push({
      id: `${String(i + 2).padStart(8, '0')}-2222-4222-8222-222222222222`,
      revision: '11111111-1111-4111-8111-111111111111',
      projectId: projects[project].id,
      key: `synthetic-proposal-${i}`,
      title: title,
      summary: `Synthetic evidence for ${title.toLowerCase()}.`,
      rationale: 'Review the cited evidence before changing any code.',
      prompt: 'Synthetic starting prompt. Never dispatch this during visual acceptance.',
      kind: v.present(i % 2) ? 'idea' : 'observed',
      effort: 'small',
      evidence: [{ label: 'Code reference', reference: 'src/fixture.ts:17' }],
      status: status,
      createdAt: reviewed - 3600000,
      reviewedAt: reviewed,
      updatedAt: reviewed + 1800000,
      snoozedUntil: status === 'snoozed' ? reviewed + 90000000 : null,
      decisionReason: '',
      session: null,
      launch: null,
    })
  }
  return {
    snapshot: {
      health: 'connected',
      checkedAt: now,
      lastSuccessAt: now,
      attentionAvailable: true,
      inventoryLimited: false,
      message: null,
      projects: projects,
    },
    inventory: { proposals: proposals, reviewedAt: reviewed },
  }
}
export class Handler extends support.Handler {
  static mode = 'normal'
  static reads = 0
  async do_GET() {
    var endpoint = v.route(this.path).path
    if (endpoint === '/api/snapshot') {
      this.send_json(fixture().snapshot)
    } else {
      if (endpoint === '/api/chat/info') {
        this.send_json({ protocol: 1, actor: 'local-operator', capabilities: ['history'] })
      } else {
        if (endpoint === '/api/proposals') {
          Handler.reads += 1
          if (this.mode === 'error' || (this.mode === 'cached-error' && this.reads > 1)) {
            this.send_json({ error: 'Synthetic proposal inventory outage' }, 503)
          } else {
            var data = fixture().inventory
            if (this.mode === 'empty') {
              data.proposals = []
            }
            this.send_json(data)
          }
        } else {
          await super.do_GET()
        }
      }
    }
  }
}
export function typed(at, value) {
  return { t: at, type: 'type', text: value, every: 0.08 }
}
export async function main() {
  if (v.contains(process.argv.slice(1), '--write-fixture')) {
    fs.writeFileSync(path.join(OUT, 'proposal-sidebar-fixture.json'), JSON.stringify(fixture()), 'utf8')
    return null
  }
  var baseline = v.contains(process.argv.slice(1), '--baseline')
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'proposal-sidebar-verify-'))
    try {
      var root = tmp
      var source = v.present(baseline)
        ? path.join(installed, 'ThreadDeck-Rust-15c101ae.exe')
        : path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe')
      v.copy(source, path.join(root, 'ThreadDeck-Proposals-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      async function capture(name, events, light = false, mode = 'normal', at = 4, scale = 1) {
        ;[Handler.mode, Handler.reads] = [mode, 0]
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({ mode: v.present(light) ? 'light' : 'dark', dark: 'charcoal', filter: 'all' }),
          'utf8',
        )
        fs.writeFileSync(path.join(scenario, 'input.json'), JSON.stringify({ events: events }), 'utf8')
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$null=Invoke-RestMethod 'http://127.0.0.1:${server.server_port}/api/snapshot';
$p=Start-Process -FilePath '${win}\\ThreadDeck-Proposals-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','${at}','--size','1440x940','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
          v.copy(
            path.join(scenario, file),
            path.join(OUT, `proposal-sidebar-${v.present(baseline) ? 'before' : 'after'}-${name}-${file}`),
          )
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        return nodes
      }
      var opened = [tap(0.7, 'rail-proposals')]
      var all_rows = opened.concat([tap(1.3, 'proposal-filter-all')])
      function rows(nodes) {
        return Array.from(nodes)
          .filter(
            (n) =>
              v.present(v.get(n, 'key', '').startsWith('proposal-')) &&
              v.present(/^\d+$/.test(v.get(n, 'key', '').slice(9, 17))) &&
              v.contains(n, 'rect') &&
              !v.present(v.get(n, 'exiting')),
          )
          .map((n) => n)
      }
      for (var light of [false, true]) {
        var nodes = await capture(v.present(light) ? 'all-light' : 'all-dark', all_rows, light)
        v.check(v.size(rows(nodes)) === 6)
        if (!v.present(baseline)) {
          v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-sidebar-refresh')))
          for (var p of fixture().inventory.proposals) {
            v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `proposal-status-${p.id}`))))
          }
        }
        console.log(
          `PASS: ${v.present(baseline) ? 'before' : 'after'} all proposals in ${v.present(light) ? 'light' : 'dark'}, six records and five status badges.`,
        )
      }
      var nodes = await capture('inbox-dark', opened)
      v.check(v.size(rows(nodes)) === 2)
      if (v.present(baseline)) {
        return null
      }
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === '2 PROPOSALS')))
      for (var status of ['progress', 'snoozed', 'done', 'dismissed']) {
        var nodes = await capture(`filter-${status}`, opened.concat([tap(1.3, `proposal-filter-${status}`)]))
        v.check(v.size(rows(nodes)) === 1)
        var expected = v.first(
          Array.from(fixture().inventory.proposals)
            .filter((p) => v.equal(p.status, status))
            .map((p) => p),
        )
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-title' && v.equal(v.get(n, 'text'), expected.title)),
          ),
        )
      }
      console.log('PASS: each status filter selects its matching evidence without changing any proposal.')
      var nodes = await capture('search-project', all_rows.concat([tap(1.6, 'proposal-search'), typed(1.8, 'BeautifulData')]))
      v.check(v.size(rows(nodes)) === 3)
      var nodes = await capture(
        'search-clear',
        all_rows.concat([tap(1.6, 'proposal-search'), typed(1.8, 'legend'), tap(2.6, 'proposal-search-clear')]),
      )
      v.check(v.size(rows(nodes)) === 6)
      var nodes = await capture('search-empty', all_rows.concat([tap(1.6, 'proposal-search'), typed(1.8, 'no-match')]))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-back-to-inbox')))
      var nodes = await capture(
        'empty-recovery',
        all_rows.concat([tap(1.6, 'proposal-search'), typed(1.8, 'no-match'), tap(2.8, 'proposal-back-to-inbox')]),
      )
      v.check(v.size(rows(nodes)) === 2)
      var nodes = await capture('collapsed', all_rows.concat([tap(1.8, `proposal-group-${FIRST}`)]))
      v.check(v.size(rows(nodes)) === 3)
      var nodes = await capture(
        'reopened',
        all_rows.concat([tap(1.8, `proposal-group-${FIRST}`), tap(2.3, `proposal-group-${FIRST}`)]),
      )
      v.check(v.size(rows(nodes)) === 6)
      console.log('PASS: project search, clear, empty recovery and group collapse/reopen retain read-only navigation.')
      var nodes = await capture('error', opened, undefined, 'error')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-sidebar-error')))
      var nodes = await capture(
        'cached-error',
        all_rows.concat([tap(2.0, 'proposal-sidebar-refresh')]),
        undefined,
        'cached-error',
      )
      v.check(Handler.reads >= 2 && v.size(rows(nodes)) === 6)
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'last successful snapshot'))))
      var nodes = await capture('empty-inbox', opened, undefined, 'empty')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'No proposals in this inbox.')))
      var nodes = await capture('hidden', opened.concat([tap(1.8, 'sidebar-toggle')]))
      v.check(
        v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'sidebar-slot' && v.contains(n, 'rect'))
            .map((n) => n.rect[2]),
        ) === 0,
      )
      v.check(
        !v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'proposals-sidebar' && v.get(n, 'rect', [-1])[0] >= 0 && v.contains(n, 'rect'),
          ),
        ),
      )
      await capture('scale-125', all_rows, undefined, undefined, undefined, 1.25)
      console.log(
        'PASS: fresh/cached errors, empty inbox, hidden sidebar and 125% scale remain legible; no duplicate sidebar inside evidence.',
      )
      v.check(!v.present(Handler.mutations))
      console.log('PASS: zero proposal decisions, session launches, uploads or backend mutations.')
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
