import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-workspace-rail.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, tap, flatten] = Array.from(['PS', 'OUT', 'tap', 'flatten']).map((k) => support[k])
export class Handler extends support.Handler {
  async do_GET() {
    if (v.present(this.path.startsWith('/api/chat/profile'))) {
      this.send_json({
        profile: { id: '219193146045628418', username: 'operator', displayName: 'Local operator', avatarUrl: null },
      })
    } else {
      await super.do_GET()
    }
  }
}
export async function main() {
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'profile-verify-'))
    try {
      var root = tmp
      var source = v.get(
        process.env,
        'THREADDECK_PROFILE_VERIFY_EXE',
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
      )
      v.copy(source, path.join(root, 'Profile-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      var count = 0
      async function capture(name, events = [], mode = 'dark', profile = '', size = '1440x940', scale = 1) {
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({ mode: mode, dark: 'graphite', light: 'original', profile: profile, filter: 'all' }),
          'utf8',
        )
        var reveal =
          Math.trunc(Number(size.split('x')[1])) <= 680 ? [{ t: 0.4, type: 'wheel', key: 'workspace-rail', dy: -800 }] : []
        fs.writeFileSync(
          path.join(scenario, 'input.json'),
          JSON.stringify({ events: [...reveal, tap(0.7, 'profile-trigger'), ...events] }),
          'utf8',
        )
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$p=Start-Process -FilePath '${win}\\Profile-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','3','--size','${size}','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
          v.copy(path.join(scenario, file), path.join(OUT, `profile-${name}-${file}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        count += 1
        return nodes
      }
      function rect(nodes, key) {
        return v.first(
          Array.from(nodes)
            .filter((n) => v.equal(v.get(n, 'key'), key) && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
      }
      for (var mode of ['dark', 'light']) {
        var nodes = await capture(mode, undefined, mode)
        v.check(rect(nodes, 'dock-popup')[2] === 360)
        v.check(v.equal(rect(nodes, 'profile-avatar-large').slice(2), [46, 46]))
        v.check(rect(nodes, 'profile-id')[3] === 36)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'discord-profile')))
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'diagnostics-toggle')))
      }
      var nodes = await capture('local', undefined, undefined, 'local')
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'discord-profile')))
      var nodes = await capture('invalid', [tap(1.3, 'profile-load')], undefined, 'local')
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'identity-error')))
      var nodes = await capture('native-tools', [tap(1.3, 'profile-native-toggle')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'diagnostics-toggle')))
      for (var [name, events] of [
        ['close', [tap(1.3, 'popup-close')]],
        ['escape', [{ t: 1.3, type: 'key', name: 'Escape' }]],
      ]) {
        var nodes = await capture(name, events)
        v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'dock-popup')))
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'profile-trigger' && v.present(v.get(n, 'focused')))))
      }
      var nodes = await capture('short', undefined, undefined, undefined, '1120x680')
      var [x, y, w, h] = rect(nodes, 'dock-popup')
      v.check(y >= 12 && v.concat(y, h) <= 668)
      await capture('scale-125', undefined, undefined, undefined, undefined, 1.25)
      console.log(`PASS: ${count} Windows hardware profile scenarios; temporary state and zero backend mutations.`)
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
