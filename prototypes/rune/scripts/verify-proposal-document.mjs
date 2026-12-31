import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import { fixture as scheduleFixture } from './verify-schedule-ui.mjs'
import * as support from './verify-thread-sidebar.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, tap, flatten] = Array.from(['PS', 'OUT', 'tap', 'flatten']).map((k) => support[k])
export const [FIRST, SECOND] = ['100000000000000010', '100000000000000020']
export function fixture() {
  var reviewed = 1797196702075
  var projects = Array.from([
    [FIRST, 'ThreadDeck'],
    [SECOND, 'BeautifulData'],
  ]).map(([id, name]) => ({ id: id, name: name, directory: '/fixture/' + name, sessions: [] }))
  var proposals = []
  for (var [i, [status, title]] of Array.from([
    ['inbox', 'Make published evidence easier to review'],
    ['progress', 'Improve keyboard navigation for long proposal titles'],
    ['snoozed', 'Review the café export workflow'],
    ['inbox', 'Keep uncertain session delivery guarded'],
    ['done', 'Clarify the chart legend'],
    ['dismissed', 'Explore an alternative report layout'],
  ]).entries()) {
    var p = {
      id: `${String(i + 2).padStart(8, '0')}-2222-4222-8222-222222222222`,
      revision: '11111111-1111-4111-8111-111111111111',
      projectId: projects[Math.floor(i / 3)].id,
      key: `synthetic-document-${i}`,
      title: title,
      summary: 'Present the supporting evidence clearly so an operator can review the context before starting work.',
      rationale:
        'Evidence should be easy to scan without hiding the original references.\n\nKeep the proposed scope small, verify the cited source, and preserve café and Unicode text.',
      prompt:
        'Inspect the cited evidence before changing any code.\n\nPropose one focused improvement and explain the tradeoffs. Ask before expanding the scope.',
      kind: i === 5 ? 'idea' : 'observed',
      effort: i === 5 ? 'explore' : 'small',
      evidence: [
        { label: 'Code reference', reference: 'src/proposals/pane.tsx:61' },
        { label: 'Published design evidence', reference: 'https://example.com/evidence?q=caf%C3%A9#review' },
      ],
      status: status,
      createdAt: reviewed - 3600000,
      reviewedAt: reviewed,
      updatedAt: reviewed + 1800000,
      snoozedUntil: status === 'snoozed' ? reviewed + 90000000 : null,
      decisionReason: v.contains(['snoozed', 'done', 'dismissed'], status)
        ? 'Reviewed by the operator; retain this decision.'
        : '',
      session: null,
      launch: null,
    }
    if (v.contains([1, 3, 4], i)) {
      var operation = `${String(i + 10).padStart(8, '0')}-3333-4333-8333-333333333333`
      var session = { id: `ses_fixture_${i}`, threadId: `10000000000000000${i}` }
      if (i !== 3) {
        p.session = session
      }
      p.launch = {
        id: operation,
        proposalId: p.id,
        prompt: 'Reviewed submitted prompt. Preserve this exact evidence.',
        approach: 'investigate',
        createdAt: reviewed,
        resolvedAt: null,
        receipt: {
          id: operation,
          state: i === 3 ? 'unknown' : 'submitted',
          threadId: i === 3 ? null : session.threadId,
          sessionId: i === 3 ? null : session.id,
          messageIds: [],
          updatedAt: reviewed + 1000,
          error: i === 3 ? 'Synthetic uncertain delivery; inspect Discord.' : null,
        },
      }
      p.launch.receipt = Object.fromEntries(
        Array.from(Object.entries(p.launch.receipt))
          .filter(([key, value]) => value !== null)
          .map(([key, value]) => [key, value]),
      )
    }
    proposals.push(p)
  }
  var now = Math.trunc(Number((Date.now() / 1000) * 1000))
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
export class Handler extends support.SidebarHandler {
  static mode = 'normal'
  static reads = 0
  async do_GET() {
    var endpoint = v.route(this.path).path
    if (endpoint === '/api/snapshot') {
      this.send_json(fixture().snapshot)
    } else {
      if (endpoint === '/api/chat/info') {
        this.send_json({ protocol: 1, actor: 'local-operator', capabilities: ['history', 'schedules-v1'] })
      } else {
        if (endpoint === '/api/schedules') {
          var data = scheduleFixture().inventory
          if (this.mode === 'discovery') {
            Object.assign(data.schedules[4], { name: 'Proposal discovery', prompt: 'Read routines/daily-proposal-discovery.md' })
          }
          this.send_json(data)
        } else {
          if (endpoint === '/api/proposals') {
            Handler.reads += 1
            if (this.mode === 'error' || (this.mode === 'cached-error' && this.reads > 1)) {
              this.send_json({ error: 'Synthetic proposal inventory outage' }, 503)
            } else {
              var data = fixture().inventory
              if (v.contains(['empty', 'first', 'discovery'], this.mode)) {
                data.proposals = []
              }
              if (this.mode === 'first') {
                data.reviewedAt = null
              }
              if (this.mode === 'unregistered') {
                data.proposals[0].projectId = '100000000000000099'
              }
              if (this.mode === 'long') {
                data.proposals[0].title =
                  'Review the full supporting evidence for the café workflow before planning one focused improvement and preserving the existing operator safety boundaries'
                data.proposals[0].evidence[0].reference = 'src/' + 'very-long-reference-'.repeat(50) + 'fixture.ts:123'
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
}
export async function main() {
  fs.writeFileSync(path.join(OUT, 'proposal-document-fixture.json'), JSON.stringify(fixture()), 'utf8')
  if (v.contains(process.argv.slice(1), '--write-fixture')) {
    return null
  }
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'proposal-document-verify-'))
    try {
      var root = tmp
      var source = v.get(
        process.env,
        'THREADDECK_PROPOSAL_VERIFY_EXE',
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
      )
      v.copy(source, path.join(root, 'Proposal-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      async function capture(name, events = [], light = false, mode = 'normal', scale = 1, size = '1440x940') {
        ;[Handler.mode, Handler.reads] = [mode, 0]
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({ mode: v.present(light) ? 'light' : 'dark', dark: 'charcoal', filter: 'all' }),
          'utf8',
        )
        var opening =
          size === '1440x940'
            ? [tap(0.7, 'rail-proposals')]
            : [tap(0.6, 'workspace-menu'), tap(1.1, 'rail-proposals'), tap(1.7, 'browser-close')]
        fs.writeFileSync(path.join(scenario, 'input.json'), JSON.stringify({ events: [...opening, ...events] }), 'utf8')
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$p=Start-Process -FilePath '${win}\\Proposal-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','4','--size','${size}','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
          v.copy(path.join(scenario, file), path.join(OUT, `proposal-document-${name}-${file}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        return nodes
      }
      function has(nodes, key) {
        v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => key)
      }
      if (v.contains(process.argv.slice(1), '--empty')) {
        for (var [i, scene] of Array.from(['lost-thread', 'fishing', 'sleep', 'watch']).entries()) {
          var events = Array.from(
            Array.from(Array.from({ length: i }, () => ['rail-threads', 'rail-proposals']).flat()).entries(),
          ).map(([j, key]) => tap(v.concat(1.3, j * 0.35), key))
          var nodes = await capture(scene, events, i % 2 === 1, !v.present(i) ? 'first' : 'empty')
          var art = v.first(
            Array.from(nodes)
              .filter((n) => v.equal(v.get(n, 'key'), 'proposal-scene-' + scene) && v.contains(n, 'rect'))
              .map((n) => n),
          )
          v.check(v.equal(art.rect.slice(2), [320, 192]), () => art.rect)
          has(nodes, 'proposal-scan')
          var title = v.present(i) ? 'No new proposals' : 'No proposals yet'
          v.check(
            v.present(
              Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-empty-heading' && v.equal(v.get(n, 'text'), title)),
            ),
          )
        }
        var nodes = await capture('compact', undefined, undefined, 'first', undefined, '430x900')
        has(nodes, 'proposal-browse')
        has(nodes, 'proposal-scan')
        var nodes = await capture('details', [tap(1.7, 'proposal-scan-details')], undefined, 'first')
        has(nodes, 'proposal-scan-dialog')
        has(nodes, 'proposal-scan-close')
        var nodes = await capture('filtered', [tap(1.7, 'proposal-filter-progress')], undefined, 'empty')
        has(nodes, 'proposal-clear-filters')
        has(nodes, 'proposal-scene-lost-thread')
        var nodes = await capture('missing-scan', [tap(1.7, 'proposal-scan')], undefined, 'first')
        has(nodes, 'proposal-scan-error')
        has(nodes, 'proposal-open-schedules')
        var nodes = await capture('handoff', [tap(1.7, 'proposal-scan')], undefined, 'discovery')
        v.check(
          v.present(
            Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-title' && v.get(n, 'text') === 'Proposal discovery'),
          ),
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-confirm-cancel')))
        var nodes = await capture('unavailable', undefined, undefined, 'error')
        has(nodes, 'proposal-empty-refresh')
        has(nodes, 'proposal-scene-lost-signal')
        console.log('PASS: 10 Windows DX12 empty proposal scenarios; no mutations.')
        return null
      }
      var scroll = [{ t: 1.5, type: 'wheel', key: 'proposals-document', dy: -2500 }]
      for (var light of [false, true]) {
        var nodes = await capture(v.present(light) ? 'light' : 'dark', undefined, light)
        for (var key of [
          'proposal-title',
          'proposal-summary',
          'proposal-facts',
          'proposal-rationale',
          'proposal-evidence-0',
          'proposal-evidence-link-1',
          'proposal-instruction',
        ]) {
          has(nodes, key)
        }
      }
      var nodes = await capture('actions', scroll)
      has(nodes, 'proposal-decision-note')
      var nodes = await capture('launch-review', scroll.concat([tap(2.3, 'proposal-start-session')]))
      has(nodes, 'proposal-launch-prompt')
      var note = { t: 1.9, type: 'type', text: 'café', every: 0.12 }
      var nodes = await capture(
        'snooze-review',
        scroll.concat([tap(1.8, 'proposal-decision-note'), note, tap(3.2, 'proposal-decide-snoozed')]),
      )
      has(nodes, 'proposal-edit-reason')
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-edit-reason' && v.contains(String(n), 'café'))),
      )
      var nodes = await capture('dismiss-review', scroll.concat([tap(2.3, 'proposal-decide-dismissed')]))
      has(nodes, 'proposal-decision-dialog')
      var nodes = await capture('technical-details', scroll.concat([tap(2.3, 'proposal-details-toggle')]))
      has(nodes, 'proposal-details-body')
      for (var [status, decision] of [
        ['progress', 'done'],
        ['snoozed', 'inbox'],
      ]) {
        var nodes = await capture(v.concat('review-', decision), [
          tap(1.2, 'proposal-filter-' + status),
          { t: 1.6, type: 'wheel', key: 'proposals-document', dy: -2500 },
          tap(2.3, v.concat('proposal-decide-', decision)),
        ])
        has(nodes, 'proposal-decision-dialog')
      }
      var nodes = await capture('selection-reset', scroll.concat([tap(2.3, 'proposal-filter-progress')]))
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) =>
              v.get(n, 'key') === 'proposal-kicker' && 140 <= v.get(n, 'rect', [0, -1])[1] && v.get(n, 'rect', [0, -1])[1] < 200,
          ),
        ),
      )
      var nodes = await capture('linked-session-check', [
        tap(1.2, 'proposal-filter-progress'),
        { t: 1.6, type: 'wheel', key: 'proposals-document', dy: -2500 },
        tap(2.3, 'proposal-open-session'),
      ])
      has(nodes, 'proposal-link-error')
      for (var i of [1, 2, 4, 5]) {
        var status = fixture().inventory.proposals[i].status
        var nodes = await capture(status, [tap(1.3, 'proposal-filter-' + status)])
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) => v.get(n, 'key') === 'proposal-title' && v.equal(v.get(n, 'text'), fixture().inventory.proposals[i].title),
            ),
          ),
        )
        if (v.contains([1, 4], i)) {
          has(nodes, 'proposal-session')
        }
      }
      var all_rows = [tap(1.2, 'proposal-filter-all')]
      var nodes = await capture(
        'pending',
        all_rows.concat([
          tap(1.5, 'proposal-' + fixture().inventory.proposals[3].id),
          { t: 2.0, type: 'wheel', key: 'proposals-document', dy: -2500 },
        ]),
      )
      has(nodes, 'proposal-check-delivery')
      var nodes = await capture(
        'pending-blocked',
        all_rows.concat([
          tap(1.5, 'proposal-' + fixture().inventory.proposals[3].id),
          { t: 2.0, type: 'wheel', key: 'proposals-document', dy: -2500 },
          tap(2.8, 'proposal-start-session'),
        ]),
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-launch-prompt')))
      var nodes = await capture('long-evidence', undefined, undefined, 'long')
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'proposal-title' && v.get(n, 'rect', [0, 0, 0, 0])[3] > 40.5),
        ),
      )
      var nodes = await capture('unregistered', undefined, undefined, 'unregistered')
      has(nodes, 'proposal-unregistered')
      var nodes = await capture('error', undefined, undefined, 'error')
      has(nodes, 'proposals-error')
      var nodes = await capture('cached-error', [tap(1.7, 'proposal-sidebar-refresh')], undefined, 'cached-error')
      has(nodes, 'proposals-error')
      has(nodes, 'proposal-title')
      var nodes = await capture('empty', undefined, undefined, 'empty')
      has(nodes, 'proposal-document-empty')
      var nodes = await capture('hidden', [tap(1.8, 'sidebar-toggle')])
      v.check(
        v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'sidebar-slot' && v.contains(n, 'rect'))
            .map((n) => n.rect[2]),
        ) === 0,
      )
      await capture('scale-125', undefined, undefined, undefined, 1.25)
      console.log('PASS: 24 Windows hardware scenarios; zero proposal decisions, launches or other mutations.')
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
