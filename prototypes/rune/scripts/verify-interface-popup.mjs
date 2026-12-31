import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-workspace-rail.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, Handler, tap, flatten] = Array.from(['PS', 'OUT', 'Handler', 'tap', 'flatten']).map((k) => support[k])
export async function main() {
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'interface-verify-'))
    try {
      var root = tmp
      var source = v.get(
        process.env,
        'THREADDECK_INTERFACE_VERIFY_EXE',
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
      )
      v.copy(source, path.join(root, 'Interface-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      var count = 0
      async function capture(
        name,
        events = [],
        mode = 'dark',
        background = 'graphite',
        paused = false,
        error = false,
        size = '1440x940',
        scale = 1,
        state_name = null,
      ) {
        var scenario = path.join(root, name)
        fs.mkdirSync(scenario, { recursive: true })
        var state_root = v.present(state_name) ? path.join(root, state_name) : scenario
        var state = path.join(state_root, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        var preferences = {
          mode: mode,
          dark: mode === 'dark' ? background : 'graphite',
          light: mode === 'light' ? background : 'original',
          filter: 'all',
        }
        if (!v.present(fs.existsSync(path.join(state, 'preferences.json')))) {
          fs.writeFileSync(path.join(state, 'preferences.json'), JSON.stringify(preferences), 'utf8')
        }
        var desktop = { paused: paused, completionAlerts: true, attentionAlerts: true, sounds: true, closeToTray: false }
        if (!v.present(fs.existsSync(path.join(state, 'desktop.json')))) {
          fs.writeFileSync(path.join(state, 'desktop.json'), v.present(error) ? '{broken' : JSON.stringify(desktop), 'utf8')
        }
        fs.writeFileSync(
          path.join(scenario, 'input.json'),
          JSON.stringify({ events: [tap(0.7, 'settings-trigger'), ...events] }),
          'utf8',
        )
        var endpoint = v.concat(win + '\\', name)
        var state_path = v.concat(win + '\\', state_name || name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${state_path}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$p=Start-Process -FilePath '${win}\\Interface-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','4','--size','${size}','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
        var nodes = flatten(tree)
        for (var file of ['tree.json', 'screen.png']) {
          v.copy(path.join(scenario, file), path.join(OUT, `interface-${name}-${file}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        count += 1
        return [tree, nodes, state]
      }
      function rect(nodes, key) {
        return v.first(
          Array.from(nodes)
            .filter((n) => v.equal(v.get(n, 'key'), key) && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
      }
      for (var [mode, background] of [
        ['dark', 'graphite'],
        ['light', 'original'],
      ]) {
        var [_, nodes, _] = await capture(mode, undefined, mode, background)
        for (var [key, expected] of [
          ['dock-popup', [82, 215, 380, 594]],
          ['interface-heading', [83, 216, 378, 68]],
          ['interface-section', [101, 284, 342, 157]],
          ['interface-notifications', [101, 461, 342, 264]],
          ['desktop-paused-track', [411, 522, 32, 19]],
          ['interface-links', [101, 743, 342, 47]],
        ]) {
          v.check(v.equal(rect(nodes, key), expected), () => [key, rect(nodes, key)])
        }
        v.check(
          !v.present(
            Array.from(nodes).some((n) => v.contains(['mode-dark', 'diagnostics-toggle', 'desktop-quit'], v.get(n, 'key'))),
          ),
        )
      }
      for (var name of ['pink', 'lavender', 'blue', 'green', 'peach']) {
        var [_, _, state] = await capture('palette-' + name, [tap(1.5, 'palette-' + name)])
        v.check(v.equal(JSON.parse(fs.readFileSync(path.join(state, 'preferences.json'), 'utf8')).palette, name))
      }
      for (var [mode, options] of [
        ['dark', ['Original', 'Charcoal', 'Midnight', 'Graphite']],
        ['light', ['Original', 'Porcelain', 'Paper', 'Slate']],
      ]) {
        for (var name of options) {
          var [_, _, state] = await capture(v.concat(mode + '-', name), [tap(1.5, 'background-' + name)], mode, 'original')
          v.check(v.equal(JSON.parse(fs.readFileSync(path.join(state, 'preferences.json'), 'utf8'))[mode], name.toLowerCase()))
        }
      }
      var [_, nodes, state] = await capture('paused', [
        tap(1.5, 'desktop-paused'),
        tap(2.0, 'desktop-completion'),
        tap(2.3, 'desktop-attention'),
        tap(2.6, 'desktop-sounds'),
      ])
      var saved = JSON.parse(fs.readFileSync(path.join(state, 'desktop.json'), 'utf8'))
      v.check(
        v.present(saved.paused) &&
          v.present(saved.completionAlerts) &&
          v.present(saved.attentionAlerts) &&
          v.present(saved.sounds),
        () => saved,
      )
      var [_, _, state] = await capture('resume-and-change', [
        tap(1.5, 'desktop-paused'),
        tap(1.8, 'desktop-paused'),
        tap(2.1, 'desktop-completion'),
        tap(2.4, 'desktop-attention'),
        tap(2.7, 'desktop-sounds'),
      ])
      var saved = JSON.parse(fs.readFileSync(path.join(state, 'desktop.json'), 'utf8'))
      v.check(!v.present(Object.values(saved).some(v.present)), () => saved)
      var [_, _, state] = await capture('tray-unavailable', [tap(1.5, 'desktop-close-to-tray')])
      v.check(!v.present(JSON.parse(fs.readFileSync(path.join(state, 'desktop.json'), 'utf8')).closeToTray))
      var [_, nodes, _] = await capture('error', undefined, undefined, undefined, undefined, true)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'interface-notification-error')))
      for (var [name, events] of [
        ['close', [tap(1.5, 'popup-close')]],
        ['escape', [{ t: 1.5, type: 'key', name: 'Escape' }]],
        ['outside', [{ t: 1.5, type: 'tap', x: 1000, y: 700 }]],
      ]) {
        var [_, nodes, _] = await capture(name, events)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'dock-popup')))
        v.check(
          v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'settings-trigger' && v.present(v.get(n, 'focused')))),
        )
      }
      var [_, nodes, _] = await capture('shortcuts', [tap(1.5, 'shortcuts-open')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'interface-heading')))
      v.check(v.present(Array.from(nodes).some((n) => v.equal('Ctrl+K', v.get(n, 'text')))))
      var [_, nodes, _] = await capture('initial-focus')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'popup-close' && v.present(v.get(n, 'focused')))))
      await capture(
        'persist-write',
        [tap(1.5, 'palette-blue'), tap(1.8, 'background-Midnight'), tap(2.1, 'desktop-sounds')],
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        'saved-preferences',
      )
      var [_, nodes, state] = await capture(
        'persist-read',
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        'saved-preferences',
      )
      v.check(JSON.parse(fs.readFileSync(path.join(state, 'preferences.json'), 'utf8')).palette === 'blue')
      v.check(JSON.parse(fs.readFileSync(path.join(state, 'preferences.json'), 'utf8')).dark === 'midnight')
      v.check(
        v.present(
          Array.from(nodes).some((n) => v.get(n, 'key') === 'desktop-sounds' && v.contains(v.get(n, 'states', []), 'unchecked')),
        ),
      )
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'background-Midnight' && v.contains(v.get(n, 'states', []), 'checked'),
          ),
        ),
      )
      var [_, nodes, _] = await capture('keyboard-tab', [{ t: 1.5, type: 'key', name: 'Tab' }])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'palette-pink' && v.present(v.get(n, 'focused')))))
      var [_, nodes, _] = await capture('keyboard-guard', [
        { t: 1.5, type: 'key', name: 'k', cmd: true, ctrl: true },
        { t: 2.0, type: 'key', name: 'Enter', cmd: true, ctrl: true },
      ])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'interface-heading')))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-workspace')))
      var [tree, _, _] = await capture('swatch-help', [{ t: 1.5, type: 'move', key: 'palette-blue' }])
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'blue accent')
      var [_, nodes, _] = await capture('short', undefined, undefined, undefined, undefined, undefined, '1120x680')
      v.check(v.equal(rect(nodes, 'dock-popup'), [82, 12, 380, 582]), () => rect(nodes, 'dock-popup'))
      var [_, nodes, _] = await capture(
        'short-scroll',
        [{ t: 1.5, type: 'wheel', key: 'interface-body', dy: -800 }],
        undefined,
        undefined,
        undefined,
        undefined,
        '1120x680',
      )
      v.check(rect(nodes, 'shortcuts-open')[1] + 32 <= 593)
      await capture('scale-125', undefined, undefined, undefined, undefined, undefined, undefined, 1.25)
      console.log(
        `PASS: ${count} Windows hardware scenarios; native local preferences only, zero backend mutations, prompts, uploads or external app launches.`,
      )
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
