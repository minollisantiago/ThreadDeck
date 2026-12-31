import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-search-workspace.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, tap, flatten, key, typed] = Array.from(['PS', 'OUT', 'tap', 'flatten', 'key', 'typed']).map(
  (k) => support[k],
)
export class Handler extends support.Handler {
  async do_GET() {
    if (v.present(this.path.startsWith('/api/projects/browse'))) {
      this.send_json({
        directory: '/srv/projects',
        parent: '/srv',
        registered: null,
        locations: ['/srv/projects', '/home/operator'],
        guilds: ['100000000000000999'],
        entries: [
          { name: 'threaddeck', directory: '/srv/projects/threaddeck', repository: true, registered: null },
          { name: 'notes', directory: '/srv/projects/notes', repository: false, registered: null },
        ],
      })
    } else {
      if (this.path === '/api/chat/info') {
        this.send_json({ protocol: 1, actor: 'local-operator', capabilities: ['prompt', 'history', 'abort'] })
      } else {
        await super.do_GET()
      }
    }
  }
}
export async function main() {
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'dialogs-verify-'))
    try {
      var root = tmp
      v.copy(
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
        path.join(root, 'Dialogs-Verify.exe'),
      )
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      var count = 0
      async function capture(name, events, light = false, size = '1440x940') {
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({ mode: v.present(light) ? 'light' : 'dark', dark: 'original', filter: 'all', vim: false }),
          'utf8',
        )
        fs.writeFileSync(path.join(scenario, 'input.json'), JSON.stringify({ events: events }), 'utf8')
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$p=Start-Process -FilePath '${win}\\Dialogs-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','3.5','--size','${size}','--scale','1','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
          v.copy(path.join(scenario, file), path.join(OUT, `dialogs-${name}-${file}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        count += 1
        return nodes
      }
      function rect(nodes, name) {
        return v.first(
          Array.from(nodes)
            .filter((n) => v.equal(v.get(n, 'key'), name) && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
      }
      for (var light of [false, true]) {
        var suffix = v.present(light) ? 'light' : 'dark'
        var nodes = await capture('discovery-' + suffix, [tap(0.7, 'discover-projects')], light)
        var [x, y, w, h] = rect(nodes, 'project-browser')
        v.check(x === 370 && Math.abs(y - 75.2) < 0.1 && w === 700 && h === 660, () => [x, y, w, h])
        v.check(rect(nodes, 'project-directory')[3] === 43.25)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'project-folder-0')))
        var nodes = await capture('new-session-' + suffix, [tap(0.7, 'new-conversation')], light)
        v.check(rect(nodes, 'project-create-panel')[2] === 650)
        var nodes = await capture('rename-' + suffix, [tap(0.6, 'thread-0'), tap(1.3, 'rename-session')], light)
        v.check(rect(nodes, 'rename-panel')[2] === 440 && rect(nodes, 'rename-title')[3] === 40)
        var nodes = await capture('stop-' + suffix, [tap(0.6, 'thread-0'), tap(1.3, 'stop-turn')], light)
        v.check(rect(nodes, 'stop-panel')[2] === 440)
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'cancel-stop' && v.present(v.get(n, 'focused')))))
      }
      var nodes = await capture('registration-review', [tap(0.7, 'discover-projects'), tap(1.6, 'project-register')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'project-register-confirmation')))
      v.check(
        v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'project-register-cancel' && v.present(v.get(n, 'focused')))),
      )
      var nodes = await capture('new-session-empty', [tap(0.7, 'new-conversation'), typed(1.2, 'missing')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'project-create-empty')))
      var nodes = await capture('stop-cancel-keyboard', [tap(0.6, 'thread-0'), tap(1.3, 'stop-turn'), key(1.8, 'Enter')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'stop-confirmation')))
      var nodes = await capture('rename-escape', [tap(0.6, 'thread-0'), tap(1.3, 'rename-session'), key(1.8, 'Escape')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'rename-dialog')))
      for (var [name, opening] of [
        ['discovery', [tap(0.7, 'discover-projects')]],
        ['new-session', [tap(0.7, 'new-conversation')]],
      ]) {
        var nodes = await capture(name + '-small', opening, undefined, '900x680')
        var box = rect(nodes, name === 'discovery' ? 'project-browser' : 'project-create-panel')
        v.check(box[0] >= 12 && box[1] >= 12 && v.concat(box[0], box[2]) <= 888 && v.concat(box[1], box[3]) <= 668, () => box)
      }
      console.log(
        `PASS: ${count} Windows dialog scenarios; source dimensions, dark/light, compact layouts and safe keyboard cancellation; zero mutations.`,
      )
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
