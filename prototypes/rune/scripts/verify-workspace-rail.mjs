import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-thread-sidebar.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, tap, flatten] = Array.from(['PS', 'OUT', 'tap', 'flatten']).map((k) => support[k])
export class Handler extends support.SidebarHandler {
  static calendar = true
  async do_GET() {
    if (this.path === '/api/plugins') {
      this.send_json({ plugins: [{ id: 'calendar', enabled: this.calendar, available: true, reason: null, timezone: 'UTC' }] })
    } else {
      if (this.path === '/api/proposals') {
        this.send_json({ proposals: [], reviewedAt: null })
      } else {
        if (this.path === '/api/schedules') {
          this.send_json({ schedules: [], checkedAt: 1, namesSupported: true })
        } else {
          await super.do_GET()
        }
      }
    }
  }
}
export function move(at, target) {
  return { t: at, type: 'move', key: target }
}
export async function main() {
  fs.writeFileSync(path.join(OUT, 'rail-reference-fixture.json'), JSON.stringify(support.snapshot()), 'utf8')
  if (v.contains(process.argv.slice(1), '--write-fixture')) {
    return null
  }
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'rail-verify-'))
    try {
      var root = tmp
      var source = v.get(
        process.env,
        'THREADDECK_RAIL_VERIFY_EXE',
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
      )
      v.copy(source, path.join(root, 'Rail-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      var cases = 0
      async function capture(
        name,
        events = [],
        light = false,
        calendar = true,
        unread = false,
        size = '1440x940',
        at = 4,
        scale = 1,
      ) {
        ;[Handler.calendar, Handler.unread] = [calendar, unread]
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
$p=Start-Process -FilePath '${win}\\Rail-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','${at}','--size','${size}','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
        var tree = JSON.parse(fs.readFileSync(path.join(scenario, 'tree.json'), 'utf8'))
        for (var file of ['tree.json', 'screen.png']) {
          v.copy(path.join(scenario, file), path.join(OUT, `rail-${name}-${file}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        cases += 1
        return [tree, flatten(tree)]
      }
      if (v.contains(process.argv.slice(1), '--workspace-help')) {
        for (var mode of ['dark', 'light']) {
          var [tree, nodes] = await capture(
            'handoff-' + mode,
            [move(2, 'rail-schedules'), move(3.85, 'thread-options')],
            mode === 'light',
          )
          var tip = v.get(tree, 'tooltip', {})
          v.check(tree.pointer.cursor === 'pointer', () => tree.pointer)
          v.check(v.get(tip, 'text') === 'Group threads by project', () => tip)
          var anchor = v.first(
            Array.from(nodes)
              .filter((n) => v.get(n, 'key') === 'thread-options' && v.contains(n, 'rect'))
              .map((n) => n.rect),
          )
          var [x, y, w, h] = tip.rect
          v.check(
            v.concat(y, h) < anchor[1] && 35 <= h && h <= 39 && Math.abs(v.concat(x, w / 2) - anchor[0] - anchor[2] / 2) < 1,
            () => tip,
          )
        }
        var [tree, _] = await capture('cold-sidebar', [move(3.8, 'thread-options')])
        v.check(tree.pointer.cursor === 'pointer', () => tree.pointer)
        v.check(!v.present(v.get(tree, 'tooltip')), () => v.get(tree, 'tooltip'))
        var [tree, _] = await capture('compact-menu', [move(2, 'workspace-menu')], undefined, undefined, undefined, '430x900')
        v.check(tree.pointer.cursor === 'pointer', () => tree.pointer)
        v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Open workspace navigation', () => v.get(tree, 'tooltip'))
        var [tree, _] = await capture('unread-help', [move(2, 'mark-all-read-toolbar')], undefined, undefined, true)
        v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Mark 1 unread response as read', () => v.get(tree, 'tooltip'))
        console.log('PASS: pointer, dark/light tooltip handoff, cold delay, compact menu, and unread action scope.')
        return null
      }
      for (var light of [false, true]) {
        var [tree, nodes] = await capture(v.present(light) ? 'light' : 'dark', undefined, light)
        for (var [key, y] of [
          ['sidebar-toggle', 125],
          ['catch-up-trigger', 181],
          ['rail-threads', 252],
          ['rail-schedules', 302],
          ['rail-proposals', 352],
          ['rail-calendar', 402],
          ['rail-plugins', 673],
          ['theme-toggle', 723],
          ['settings-trigger', 773],
          ['rail-preview', 823],
          ['profile-trigger', 873],
        ]) {
          var rect = v.first(
            Array.from(nodes)
              .filter((n) => v.equal(v.get(n, 'key'), key) && v.contains(n, 'rect'))
              .map((n) => n.rect),
          )
          v.check(v.equal(rect, [26, y, 36, 36]), () => [key, rect])
        }
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rail-search')))
      }
      var targets = [
        ['rail-brand', 'ThreadDeck'],
        ['sidebar-toggle', 'Collapse sidebar'],
        ['catch-up-trigger', 'Review summary'],
        ['rail-threads', 'Threads'],
        ['rail-schedules', 'Schedules'],
        ['rail-proposals', 'Proposals'],
        ['rail-calendar', 'Calendar'],
        ['rail-plugins', 'Plugins'],
        ['theme-toggle', 'Switch to light mode'],
        ['settings-trigger', 'Customize interface'],
        ['rail-preview', 'Local app preview (experimental)'],
        ['profile-trigger', 'Profile and preferences'],
      ]
      for (var [key, text] of targets) {
        var [tree, nodes] = await capture('hover-' + key, [move(2.0, key)])
        v.check(v.equal(v.get(v.get(tree, 'tooltip', {}), 'text'), text), () => [key, v.get(tree, 'tooltip')])
        var rect = tree.tooltip.rect
        v.check(rect[0] >= (key === 'rail-brand' ? 67 : 72) && rect[2] > 20 && 35 <= rect[3] && rect[3] <= 39, () => rect)
      }
      var [tree, _] = await capture('tooltip-light', [move(2.0, 'rail-schedules')], true)
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Schedules')
      v.check(Math.abs(tree.tooltip.rect[2] - 89) <= 1, () => tree.tooltip)
      var [tree, _] = await capture('before-delay', [move(3.8, 'rail-schedules')])
      v.check(!v.present(v.get(tree, 'tooltip')))
      var [tree, _] = await capture('after-delay', [move(3.5, 'rail-schedules')])
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Schedules')
      var [tree, _] = await capture('skip-delay', [move(2.0, 'rail-schedules'), move(3.8, 'rail-proposals')])
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Proposals')
      var [tree, _] = await capture('skip-outside', [
        move(2.0, 'rail-schedules'),
        { t: 3.7, type: 'move', x: 200, y: 700 },
        move(3.8, 'rail-proposals'),
      ])
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Proposals')
      var [tree, _] = await capture('warm-expired', [
        move(2.0, 'rail-schedules'),
        { t: 3.0, type: 'move', x: 200, y: 700 },
        move(3.8, 'rail-proposals'),
      ])
      v.check(!v.present(v.get(tree, 'tooltip')))
      var [tree, _] = await capture('leave', [move(2.0, 'rail-schedules'), { t: 3.0, type: 'move', x: 1000, y: 700 }])
      v.check(!v.present(v.get(tree, 'tooltip')))
      var [tree, _] = await capture('escape', [move(2.0, 'rail-schedules'), { t: 3.0, type: 'key', name: 'Escape' }])
      v.check(!v.present(v.get(tree, 'tooltip')))
      var [tree, nodes] = await capture('click-dismiss', [move(2.0, 'sidebar-toggle'), tap(3.0, 'sidebar-toggle')])
      v.check(!v.present(v.get(tree, 'tooltip')))
      var [tree, _] = await capture('collapsed-hover', [
        tap(1.5, 'sidebar-toggle'),
        { t: 2.0, type: 'move', x: 200, y: 700 },
        move(2.8, 'sidebar-toggle'),
      ])
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Open sidebar')
      var [tree, nodes] = await capture('popup-dismiss', [move(2.0, 'settings-trigger'), tap(3.0, 'settings-trigger')])
      v.check(!v.present(v.get(tree, 'tooltip')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'dock-popup')))
      var [tree, nodes] = await capture('preview-notice', [tap(2.0, 'rail-preview')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rail-preview-notice')))
      v.check(!v.present(v.get(tree, 'tooltip')))
      var [tree, nodes] = await capture('preview-close', [tap(2.0, 'rail-preview'), tap(3.0, 'rail-preview-close')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rail-preview-notice')))
      var [tree, nodes] = await capture('preview-keyboard-guard', [
        tap(2.0, 'rail-preview'),
        { t: 2.5, type: 'key', name: 'k', cmd: true, ctrl: true },
        { t: 3.0, type: 'key', name: 'Enter', cmd: true, ctrl: true },
      ])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rail-preview-notice')))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-workspace')))
      var [tree, _] = await capture('keyboard-help', [{ t: 3.8, focus_key: 'rail-schedules' }])
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Schedules')
      var [tree, _] = await capture('unseen-review', [move(2.0, 'catch-up-trigger')], undefined, undefined, true)
      v.check(v.contains(v.get(v.get(tree, 'tooltip', {}), 'text', ''), 'unseen'))
      var [tree, nodes] = await capture('without-calendar', undefined, undefined, false)
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rail-calendar')))
      var [tree, nodes] = await capture(
        'short-scroll',
        [{ t: 2.0, type: 'wheel', key: 'workspace-rail', dy: -800 }],
        undefined,
        undefined,
        undefined,
        '1120x680',
      )
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'profile-trigger' && v.get(n, 'rect', [0, 999])[1] < 640)),
      )
      await capture('scale-125', [move(2.0, 'rail-schedules')], undefined, undefined, undefined, undefined, undefined, 1.25)
      console.log(`PASS: ${cases} Windows hardware scenarios; zero backend mutations, prompts or uploads.`)
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
