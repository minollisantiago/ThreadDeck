import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-thread-sidebar.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, tap, flatten] = Array.from(['PS', 'OUT', 'tap', 'flatten']).map((k) => support[k])
export const [FIRST, SECOND] = ['100000000000000010', '100000000000000020']
export function fixture() {
  var projects = Array.from([
    [FIRST, 'ThreadDeck'],
    [SECOND, 'BeautifulData'],
  ]).map(([id, name]) => ({ id: id, name: name, directory: '/fixture/' + name, sessions: [] }))
  var rows = []
  for (var [i, [project, name, status, kind, zone, when]] of Array.from([
    [0, 'Weekly project review', 'planned', 'cron', 'America/Bogota', '2027-01-04T17:00:00Z'],
    [0, 'Release reminder', 'planned', 'at', 'UTC', '2027-01-06T15:00:00Z'],
    [1, 'Nightly test sweep', 'running', 'cron', 'America/New_York', '2027-01-05T02:00:00Z'],
    [1, 'Report notification', 'failed', 'at', 'UTC', '2026-12-12T15:00:00Z'],
    [1, 'Monthly evidence summary', 'planned', 'cron', 'Europe/Berlin', '2027-02-01T08:00:00Z'],
  ]).entries()) {
    rows.push({
      id: i + 1,
      projectId: projects[project].id,
      name: name,
      status: status,
      kind: kind,
      expression: kind === 'at' ? when : i === 0 ? '0 12 * * 1' : '0 21 * * *',
      timezone: zone,
      nextRunAt: when,
      prompt:
        i === 3
          ? null
          : 'Review the project’s recent changes and outstanding decisions.\n\nSummarize the evidence, note any risks, and recommend the next small step. Preserve café and Unicode text.',
      preview: 'Saved payload preview only',
      threadId: i === 2 ? '100000000000000003' : null,
      notifyOnly: v.contains([1, 3], i),
      agent: i === 0 ? 'build' : null,
      model: i === 0 ? 'openai/gpt-6.1-sol' : null,
      preRun: i === 0 ? 'git status --short' : null,
      allowConcurrency: i === 2,
      lastError: i === 3 ? 'Synthetic dispatch error: destination unavailable.' : null,
      revision: String.fromCodePoint(v.concat('a'.codePointAt(0), i)) * 64,
      editable: status === 'planned',
    })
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
    inventory: { schedules: rows, checkedAt: 1797196702075, namesSupported: true },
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
        this.send_json({ protocol: 1, actor: 'local-operator', capabilities: ['schedules-v1', 'schedule-names-v1'] })
      } else {
        if (endpoint === '/api/schedules') {
          Handler.reads += 1
          if (this.mode === 'error' || (this.mode === 'cached-error' && this.reads > 1)) {
            this.send_json({ error: 'Synthetic schedule inventory outage' }, 503)
          } else {
            var data = fixture().inventory
            if (this.mode === 'empty') {
              data.schedules = []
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
export async function main() {
  fs.writeFileSync(path.join(OUT, 'schedules-ui-fixture.json'), JSON.stringify(fixture()), 'utf8')
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'schedule-ui-verify-'))
    try {
      var root = tmp
      var source = v.get(
        process.env,
        'THREADDECK_SCHEDULE_VERIFY_EXE',
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
      )
      v.copy(source, path.join(root, 'Schedule-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      async function capture(name, events = [], light = false, mode = 'normal', scale = 1) {
        ;[Handler.mode, Handler.reads] = [mode, 0]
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
          JSON.stringify({ events: [tap(0.7, 'rail-schedules'), ...events] }),
          'utf8',
        )
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$p=Start-Process -FilePath '${win}\\Schedule-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','4','--size','1440x940','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
          v.copy(path.join(scenario, file), path.join(OUT, `schedule-ui-${name}-${file}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        console.log('PASS: ' + name)
        return nodes
      }
      function rows(nodes) {
        return Array.from(nodes)
          .filter(
            (n) =>
              v.present(
                /^\d+$/.test(
                  v.get(n, 'key', '').startsWith('schedule-')
                    ? v.get(n, 'key', '').slice('schedule-'.length)
                    : v.get(n, 'key', ''),
                ),
              ) &&
              v.contains(n, 'rect') &&
              !v.present(v.get(n, 'exiting')),
          )
          .map((n) => n)
      }
      if (v.contains(process.argv.slice(1), '--locale')) {
        var stamp = fixture().inventory.checkedAt
        var expected = v
          .output([
            PS,
            '-NoProfile',
            '-NonInteractive',
            '-Command',
            `[DateTimeOffset]::FromUnixTimeMilliseconds(${stamp}).LocalDateTime.ToString("T")`,
          ])
          .trim()
        var nodes = await capture('error', undefined, undefined, 'error')
        v.check(!v.present(Array.from(nodes).some((n) => v.contains(String(v.get(n, 'text')), 'Last successful refresh:'))))
        var nodes = await capture('cached-error', [tap(1.8, 'schedules-sidebar-refresh')], undefined, 'cached-error')
        v.check(v.size(rows(nodes)) === 5)
        v.check(
          v.present(
            Array.from(nodes).some((n) =>
              v.contains(
                String(v.get(n, 'text')),
                `Last successful refresh: ${expected}. Displayed data may be stale; changes are disabled.`,
              ),
            ),
          ),
          () => expected,
        )
        console.log('PASS: Windows local time on cached failure only; no mutations.')
        return null
      }
      for (var light of [false, true]) {
        var nodes = await capture(v.present(light) ? 'light' : 'dark', undefined, light)
        v.check(v.size(rows(nodes)) === 5)
        for (var key of [
          'schedule-title',
          'schedule-instruction',
          'schedule-configuration',
          'schedule-prerun-command',
          'schedule-next-run',
        ]) {
          v.check(v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), key))), () => key)
        }
      }
      for (var [kind, count] of [
        ['cron', 3],
        ['at', 2],
      ]) {
        v.check(v.equal(v.size(rows(await capture('filter-' + kind, [tap(1.4, 'schedule-filter-' + kind)]))), count))
      }
      var typed = { t: 1.6, type: 'type', text: 'BeautifulData', every: 0.05 }
      v.check(v.size(rows(await capture('search', [tap(1.3, 'schedule-search'), typed]))) === 3)
      v.check(v.size(rows(await capture('clear', [tap(1.3, 'schedule-search'), typed, tap(2.6, 'schedule-search-clear')]))) === 5)
      v.check(v.size(rows(await capture('collapse', [tap(1.5, 'schedule-group-' + FIRST)]))) === 3)
      for (var id of [2, 3, 4]) {
        var nodes = await capture('selected-' + String(id), [tap(1.5, `schedule-${id}`)])
        v.check(
          v.present(
            Array.from(nodes).some(
              (n) =>
                v.get(n, 'key') === 'schedule-title' && v.equal(v.get(n, 'text'), fixture().inventory.schedules[id - 1].name),
            ),
          ),
        )
      }
      var nodes = await capture('review-run', [tap(1.5, 'schedule-row-run-1')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-run-shell-warning')))
      var nodes = await capture('create-project', [tap(1.5, 'schedule-project-add-' + SECOND)])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-edit-prompt')))
      var scrolled = [{ t: 1.5, type: 'wheel', key: 'schedules-document', dy: -1600 }]
      var nodes = await capture('actions', scrolled)
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) =>
              v.get(n, 'key') === 'schedule-run' && 141 <= v.get(n, 'rect', [0, -1])[1] && v.get(n, 'rect', [0, -1])[1] < 900,
          ),
        ),
      )
      var nodes = await capture('review-delete', scrolled.concat([tap(2.4, 'schedule-delete')]))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-confirm-submit')))
      var nodes = await capture('edit', scrolled.concat([tap(2.4, 'schedule-edit')]))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-edit-prompt')))
      var nodes = await capture('technical-details', scrolled.concat([tap(2.4, 'schedule-details-toggle')]))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-details-body')))
      var nodes = await capture('error', undefined, undefined, 'error')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedule-sidebar-error')))
      var nodes = await capture('cached-error', [tap(1.8, 'schedules-sidebar-refresh')], undefined, 'cached-error')
      v.check(v.size(rows(nodes)) === 5 && v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedules-error')))
      var nodes = await capture('empty', undefined, undefined, 'empty')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'schedules-empty')))
      var nodes = await capture('hidden', [tap(1.8, 'sidebar-toggle')])
      v.check(
        v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'sidebar-slot' && v.contains(n, 'rect'))
            .map((n) => n.rect[2]),
        ) === 0,
      )
      await capture('scale-125', undefined, undefined, undefined, 1.25)
      console.log('PASS: 21 hardware scenarios; zero backend mutations.')
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
