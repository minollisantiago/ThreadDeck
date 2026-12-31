import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'

export const ROOT = path.resolve(import.meta.dirname, '..')
export const PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
export const OUT = '/tmp/opencode'
export const PROJECT = '100000000000000010'
export function snapshot() {
  var now = Math.trunc(Number((Date.now() / 1000) * 1000))
  return {
    health: 'connected',
    checkedAt: now,
    lastSuccessAt: now,
    attentionAvailable: true,
    inventoryLimited: false,
    message: null,
    projects: [
      {
        id: PROJECT,
        name: 'ThreadDeck',
        directory: '/fixture',
        sessions: Array.from(
          Array.from([
            ['Polish the native thread sidebar', 'working'],
            ['Review the generated layout', 'input'],
            ['Explore project navigation', 'idle'],
          ]).entries(),
        ).map(([i, [title, status]]) => ({
          id: `fixture-${i}`,
          threadId: `10000000000000000${i + 1}`,
          guildId: null,
          projectId: PROJECT,
          title: title,
          status: status,
          agentCount: Math.trunc(Number(status === 'working')),
          updatedAt: now - i * 1000,
          responseAt: null,
        })),
      },
    ],
  }
}
export class Handler extends v.Handler {
  static mutations = []
  static unread = false

  send_json(data, status = 200) {
    var body = Buffer.from(JSON.stringify(data))
    this.response.statusCode = status
    this.response.setHeader('Content-Type', 'application/json')
    this.response.setHeader('Content-Length', String(v.size(body)))
    this.response.flushHeaders()
    this.response.write(body)
  }
  async do_GET() {
    if (this.path === '/api/snapshot') {
      var value = snapshot()
      if (v.present(this.unread)) {
        value.projects[0].sessions[2].responseAt = 1000
      }
      this.send_json(value)
    } else {
      if (this.path === '/api/chat/info') {
        this.send_json({ capabilities: [], commands: [], models: [] })
      } else {
        if (v.present(this.path.startsWith('/api/projects/browse?'))) {
          this.send_json({
            directory: '/fixture',
            parent: null,
            entries: [],
            registered: null,
            locations: ['/fixture'],
            guilds: [],
          })
        } else {
          this.send_json({ error: 'Isolated sidebar fixture: route unavailable' }, 404)
        }
      }
    }
  }
  async do_POST() {
    this.mutations.push(this.path)
    this.send_json({ error: 'No mutations allowed in visual acceptance' }, 403)
  }
}
export class SidebarHandler extends Handler {
  async do_POST() {
    if (this.path === '/api/retention') {
      var body = JSON.parse(this.body)
      if (v.get(body, 'action') === 'sync') {
        this.send_json({})
        return null
      }
    }
    await super.do_POST()
  }
}
export function* flatten(value) {
  if (v.present(v.record(value))) {
    yield value
    for (var child of Object.values(value)) {
      yield* flatten(child)
    }
  } else {
    if (v.present(Array.isArray(value))) {
      for (var child of value) {
        yield* flatten(child)
      }
    }
  }
}
export function tap(at, key) {
  return { t: at, type: 'tap', key: key, hold: 0.03 }
}
export async function main() {
  var baseline = v.contains(process.argv.slice(1), '--baseline')
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var build = path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview')
  var server = await v.serve(SidebarHandler)

  fs.writeFileSync(path.join(OUT, 'sidebar-reference-fixture.json'), JSON.stringify(snapshot()), 'utf8')
  try {
    var temp = fs.mkdtempSync(path.join(installed, 'sidebar-verify-'))
    try {
      var root = temp
      v.copy(
        v.present(baseline)
          ? path.join(installed, 'ThreadDeck-Rust-6369edd5.exe')
          : path.join(build, 'threaddeck-rune-prototype.exe'),
        path.join(root, 'ThreadDeck-Sidebar-Verify.exe'),
      )
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      async function capture(name, events = [], mode = 'dark', dark = 'charcoal', scale = 1, size = '1440x940') {
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(path.join(state, 'preferences.json'), JSON.stringify({ mode: mode, dark: dark, filter: 'all' }), 'utf8')
        fs.writeFileSync(path.join(scenario, 'input.json'), JSON.stringify({ events: events }), 'utf8')
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$null=Invoke-RestMethod 'http://127.0.0.1:${server.server_port}/api/snapshot';
$p=Start-Process -FilePath '${win}\\ThreadDeck-Sidebar-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','3','--size','${size}','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
        for (var source of ['tree.json', 'screen.png']) {
          v.copy(path.join(scenario, source), path.join(OUT, `sidebar-${name}-${source}`))
        }
        if (v.contains(['mark-all-read', 'mark-project-read'], name)) {
          var receipts = JSON.parse(fs.readFileSync(path.join(state, 'review-seen.json'), 'utf8')).read
          v.check(receipts['100000000000000003'] === 1000)
        }
        return flatten(JSON.parse(fs.readFileSync(path.join(scenario, 'tree.json'), 'utf8')))
      }
      if (v.contains(process.argv.slice(1), '--popups')) {
        for (var mode of ['dark', 'light']) {
          var nodes = await capture('menu-' + mode, [tap(0.8, 'thread-options')], mode)
          var rects = Object.fromEntries(
            Array.from(nodes)
              .filter((n) => v.present(v.get(n, 'key')) && v.contains(n, 'rect'))
              .map((n) => [n.key, n.rect]),
          )
          const [x, y, w] = rects['dock-popup']
          v.check(w === 160 && y > rects['thread-options'][1] && x + w === rects['thread-options'][0] + 30)
          for (const [i, key] of ['toggle-projects', 'mark-all-read-toolbar', 'group-state', 'manage-conversations'].entries()) {
            v.check(v.equal(rects[key], [x + 6, y + 6 + 38 * i, 148, 38]), () => rects[key])
          }
          console.log('PASS: compact thread options menu:', mode)
        }
        for (var height of [940, 680]) {
          var nodes = await capture(
            `cog-${height}`,
            [tap(0.8, 'settings-trigger')],
            undefined,
            undefined,
            undefined,
            `1440x${height}`,
          )
          var rects = Object.fromEntries(
            Array.from(nodes)
              .filter((n) => v.present(v.get(n, 'key')) && v.contains(n, 'rect'))
              .map((n) => [n.key, n.rect]),
          )
          var [x, y, w, h] = rects['dock-popup']
          var [tx, ty, tw, th] = rects['settings-trigger']
          v.check(v.equal(x, v.concat(tx, tw) + 20) && w === 380 && y >= 12, () => rects['dock-popup'])
          v.check(Math.abs(v.concat(y, h) - Math.min(v.concat(ty, th), height - 12)) < 1, () => [y, h, ty, th])
          console.log('PASS: interface popup follows the cog:', height)
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        return null
      }
      if (v.contains(process.argv.slice(1), '--visual')) {
        for (var mode of ['dark', 'light']) {
          var nodes = await capture(
            'selected-' + mode,
            [tap(0.8, 'thread-2'), { t: 1.5, type: 'move', key: 'rail-threads' }],
            mode,
          )
          var rects = Object.fromEntries(
            Array.from(nodes)
              .filter((n) => v.present(v.get(n, 'key')) && v.contains(n, 'rect'))
              .map((n) => [n.key, n.rect]),
          )
          v.check(v.equal(rects['rail-threads'], [26, 252, 36, 36]))
          var inset = Math.trunc(Number(mode === 'light'))
          for (var i of v.range(3)) {
            var row = rects[`thread-content-${i}`]
            v.check(v.equal(row, [v.concat(169, inset), v.concat(v.concat(368, 42 * i), inset), 318 - 2 * inset, 42]), () => row)
            v.check(v.equal(rects[`thread-title-${i}`][0], row[0] + 12))
          }
          v.check(!v.present(Handler.mutations), () => Handler.mutations)
          console.log('PASS: selected session and hovered Threads rail geometry:', mode)
        }
        return null
      }
      for (var [mode, dark] of [
        ['dark', 'charcoal'],
        ['dark', 'original'],
        ['light', 'original'],
      ]) {
        var name = `${v.present(baseline) ? 'before' : 'after'}-${mode}-${dark}`
        var nodes = await capture(name, undefined, mode, dark)
        var keys = [...new Set(Array.from(nodes).map((n) => v.get(n, 'key')))]
        v.check(v.contains(keys, 'thread-0') && v.contains(keys, 'thread-2'))
        if (!v.present(baseline)) {
          v.check(['thread-options', 'search-titles', 'new-conversation', 'project-create-ThreadDeck', 'discover-projects'].every(key => keys.includes(key)))
        }
        console.log(`PASS: ${name}: real hardware sidebar, all three thread states, temporary preferences.`)
      }
      if (v.present(baseline)) {
        return null
      }
      var nodes = await capture('collapsed', [tap(0.5, 'thread-options'), tap(0.8, 'toggle-projects'), tap(1.2, 'thread-options')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-0')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'name') === 'Expand all')))
      var nodes = await capture('reopened', [tap(0.5, 'thread-options'), tap(0.8, 'toggle-projects'), tap(1.1, 'thread-options'), tap(1.4, 'toggle-projects')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-2')))
      var nodes = await capture('group-menu', [tap(0.7, 'thread-options')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'group-state')))
      var nodes = await capture('group-state', [tap(0.7, 'thread-options'), tap(1.2, 'group-state')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'group-Working')))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'dock-popup')))
      console.log('PASS: native collapse/expand and compact grouping menu are operable.')
      var nodes = await capture('pin', [tap(0.7, 'thread-pin-0')])
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'thread-pin-0' && v.present(v.get(n, 'name', '').startsWith('Unpin ')),
          ),
        ),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'text') === 'Choose a conversation')))
      var nodes = await capture('discover', [tap(0.7, 'discover-projects')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'project-browser-dialog')))
      Handler.unread = true
      var nodes = await capture('mark-project-read', [tap(0.7, 'project-unread-ThreadDeck')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-2')))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'project-unread-ThreadDeck')))
      var nodes = await capture('mark-all-read', [tap(0.7, 'filter-Working'), tap(1.0, 'thread-options'), tap(1.3, 'mark-all-read-toolbar')])
      Handler.unread = false
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'badge-unread')))
      await capture('scale-125', undefined, undefined, undefined, 1.25)
      console.log('PASS: pin does not navigate; Mark all read covers hidden threads; 125% scale renders on hardware.')
      v.check(!v.present(Handler.mutations), () => Handler.mutations)
      console.log('PASS: no backend mutations, prompts, uploads or real state changes.')
    } finally {
      fs.rmSync(temp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
