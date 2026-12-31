import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-thread-sidebar.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT, tap, flatten] = Array.from(['PS', 'OUT', 'tap', 'flatten']).map((k) => support[k])
export const THREAD = '100000000000000003'
export const MODEL = { providerID: 'openai', id: 'gpt-6.1-sol', variant: 'medium' }
export const INFO = {
  protocol: 1,
  kimakiVersion: 'isolated-composer-fixture',
  actor: 'local-operator',
  capabilities: ['history', 'prompt', 'files', 'queue', 'abort', 'catalog', 'model-controls', 'audio-prompt'],
}
export const CATALOG = {
  entries: [
    { kind: 'command', name: 'review', description: 'Review the current changes' },
    { kind: 'skill', name: 'testing', description: 'Plan focused tests for this change' },
    ...Array.from(['models', 'model', 'thinking', 'variants', 'effort', 'model-variant']).map((name) => ({
      kind: 'control',
      name: name,
      description: 'Switch session model or thinking effort',
    })),
  ],
}
export const MESSAGES = {
  messages: Array.from(v.range(24)).map((i) => ({
    id: String(100000000000001000n + BigInt(i)),
    channel_id: THREAD,
    timestamp: '2026-12-14T12:00:00Z',
    author: { id: '100000000000000099', username: i % 2 === 0 ? 'Fixture operator' : 'Fixture assistant', bot: v.present(i % 2) },
    content: `### Composer review ${i + 1}

Keep the chat input controls aligned, with inline slash commands and a clear route back to the latest message.

This is isolated test content, not a real conversation.`,
    attachments: [],
  })),
  cursor: 'composer-fixture',
  before: null,
  stale: false,
}
export function snapshot(busy = false) {
  var result = support.snapshot()
  var selected = result.projects[0].sessions[2]
  Object.assign(selected, {
    title: 'Chat input fidelity',
    status: v.present(busy) ? 'working' : 'idle',
    agentCount: Math.trunc(Number(busy)),
    model: MODEL,
  })
  return result
}
export class Handler extends support.Handler {
  static busy = false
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
  async do_GET() {
    var endpoint = v.route(this.path).path
    if (endpoint === '/api/snapshot') {
      this.send_json(snapshot(this.busy))
    } else {
      if (endpoint === '/api/chat/info') {
        this.send_json(INFO)
      } else {
        if (endpoint === '/api/plugins') {
          this.send_json({ plugins: [{ id: 'calendar', enabled: true, available: true, reason: null, timezone: 'UTC' }] })
        } else {
          if (v.present(endpoint.endsWith('/models'))) {
            this.send_json({ current: MODEL, models: [{ ...MODEL, name: 'GPT-6.1 Sol', variants: ['low', 'medium', 'high'] }] })
          } else {
            if (v.present(endpoint.endsWith('/catalog'))) {
              this.send_json(CATALOG)
            } else {
              if (v.present(endpoint.endsWith('/messages'))) {
                this.send_json(MESSAGES)
              } else {
                if (v.present(endpoint.endsWith('/changes'))) {
                  this.send_json({ cursor: 'composer-fixture', resync: false, changes: [], stale: false })
                } else {
                  await super.do_GET()
                }
              }
            }
          }
        }
      }
    }
  }
}
export async function main() {
  fs.writeFileSync(
    path.join(OUT, 'composer-reference-fixture.json'),
    JSON.stringify({ snapshot: snapshot(), info: INFO, catalog: CATALOG, messages: MESSAGES, model: MODEL }),
    'utf8',
  )
  if (v.contains(process.argv.slice(1), '--write-fixture')) {
    return null
  }
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'composer-verify-'))
    try {
      var root = tmp
      var source = v.get(
        process.env,
        'THREADDECK_COMPOSER_VERIFY_EXE',
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
      )
      v.copy(source, path.join(root, 'Composer-Verify.exe'))
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      var count = 0
      async function capture(
        name,
        events = [],
        light = false,
        busy = false,
        hidden = false,
        size = '1440x940',
        scale = 1,
        at = 4,
      ) {
        Handler.busy = busy
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({
            mode: v.present(light) ? 'light' : 'dark',
            dark: 'graphite',
            filter: 'all',
            sidebar_hidden: hidden,
            vim: false,
          }),
          'utf8',
        )
        fs.writeFileSync(path.join(scenario, 'input.json'), JSON.stringify({ events: [tap(0.7, 'thread-2'), ...events] }), 'utf8')
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$p=Start-Process -FilePath '${win}\\Composer-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','${at}','--size','${size}','--scale','${scale}','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
          v.copy(path.join(scenario, file), path.join(OUT, `composer-${name}-${file}`))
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
      function move(at, key) {
        return { t: at, type: 'move', key: key }
      }
      function typed(at, value) {
        return { t: at, type: 'type', text: value, every: 0.04 }
      }
      function key(at, name, mods = {}) {
        return { t: at, type: 'key', name: name, ...mods }
      }
      if (v.contains(process.argv.slice(1), '--compact')) {
        var last = MESSAGES.messages.at(-1).id
        for (var mode of ['dark', 'light', 'busy']) {
          var busy = mode === 'busy'
          var [_, nodes, _] = await capture('compact-' + mode, undefined, mode === 'light', busy, undefined, '430x940')
          var meta = rect(nodes, 'message-meta-' + last)
          var body = rect(nodes, 'markdown-' + last)
          v.check(v.equal(meta[0], body[0]) && body[0] === 66 && body[2] === 336, () => [meta, body])
          v.check(Math.abs(body[1] - meta[1] - meta[3] - 14) < 0.1, () => [meta, body])
          var tools = rect(nodes, 'composer-tools')
          v.check(tools[3] === 54, () => tools)
          var controls = ['attach-files', 'select-session-model', 'select-thinking-effort', 'toggle-composer']
          if (v.present(busy)) {
            controls.push('stop-turn')
          }
          var edge = tools[0]
          for (var name of [...controls, 'record-audio', 'send-message']) {
            var [x, y, w, h] = rect(nodes, name)
            v.check(x >= edge && w >= 28 && Math.abs(v.concat(y, h / 2) - tools[1] - 27) < 0.1, () => [name, x, y, w, h])
            var edge = v.concat(x, w)
          }
          v.check(v.equal(edge, v.concat(tools[0], tools[2]) - 10), () => [edge, tools])
          v.check(
            v.present(
              Array.from(nodes).some(
                (n) => v.get(n, 'key') === 'send-message' && v.equal(v.get(n, 'label'), v.present(busy) ? 'Queue' : 'Send'),
              ),
            ),
          )
          console.log('PASS: compact Windows transcript and toolbar', mode, meta, body, tools)
        }
        return null
      }
      if (v.contains(process.argv.slice(1), '--headers')) {
        for (var light of [false, true]) {
          var mode = v.present(light) ? 'light' : 'dark'
          var [_, nodes, _] = await capture('header-' + mode, undefined, light, undefined, undefined, '430x940')
          var header = rect(nodes, 'chat-header')
          var status = rect(nodes, 'chat-thread-status')
          var actions = rect(nodes, 'chat-session-actions')
          v.check(Math.abs(header[3] - 123.15) < 1.1, () => header)
          v.check(v.concat(status[0], status[2]) < actions[0] && v.concat(actions[0], actions[2]) <= 430)
          v.check(Math.abs(v.concat(status[1], status[3] / 2) - actions[1] - actions[3] / 2) < 1)
          console.log('PASS: narrow Windows header', mode, header, status, actions)
        }
        return null
      }
      for (var light of [false, true]) {
        var [_, nodes, _] = await capture(v.present(light) ? 'light' : 'dark', undefined, light)
        console.log(
          'GEOMETRY:',
          Object.fromEntries(
            Array.from([
              'composer-box',
              'composer-tools',
              'attach-files',
              'select-session-model',
              'select-thinking-effort',
              'toggle-composer',
              'record-audio',
              'send-message',
              'composer-foot',
            ]).map((key) => [key, rect(nodes, key)]),
          ),
        )
        v.check(!v.present(Array.from(nodes).some((n) => v.contains(['queue-message', 'command-picker'], v.get(n, 'key')))))
        var center = rect(nodes, 'send-message')[1] + 17
        for (var item of ['attach-files', 'select-session-model', 'select-thinking-effort', 'toggle-composer', 'record-audio']) {
          var r = rect(nodes, item)
          v.check(Math.abs(v.concat(r[1], r[3] / 2) - center) < 0.1, () => [item, r, center])
        }
      }
      var [_, nodes, _] = await capture('busy', undefined, undefined, true)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'send-message' && v.get(n, 'label') === 'Queue')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'stop-turn')))
      for (var [target, help_text] of [
        ['select-session-model', 'openai/gpt-6.1-sol — Change model for this session'],
        ['select-thinking-effort', 'medium — Change variant / thinking effort for this session'],
        ['record-audio', 'Record audio prompt · up to 5 minutes'],
      ]) {
        var [tree, _, _] = await capture('help-' + target, [move(2, target)])
        v.check(v.equal(v.get(v.get(tree, 'tooltip', {}), 'text'), help_text), () => v.get(tree, 'tooltip'))
      }
      var [tree, _, _] = await capture('help-expand', [move(2, 'toggle-composer')])
      v.check(v.contains(v.get(v.get(tree, 'tooltip', {}), 'text', ''), 'Expand composer'))
      for (var target of ['attach-files', 'send-message']) {
        var [tree, _, _] = await capture('plain-' + target, [move(2, target)])
        v.check(!v.present(v.get(tree, 'tooltip')), () => v.get(tree, 'tooltip'))
      }
      var slash = [tap(1.5, 'composer-' + THREAD), typed(1.7, '/rev')]
      var [_, nodes, _] = await capture('slash', slash)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'inline-slash-picker')))
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'command-picker-dialog')))
      var [_, nodes, state] = await capture('slash-select', [...slash, key(2.6, 'Tab')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'inline-slash-picker')))
      var saved = JSON.parse(fs.readFileSync(path.join(state, `drafts/${THREAD}.json`), 'utf8'))
      v.check(saved.data.text === '/review ', () => saved)
      var [_, nodes, _] = await capture('slash-escape', [...slash, key(2.6, 'Escape')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'inline-slash-picker')))
      var away = [{ t: 1.6, type: 'wheel', x: 980, y: 400, dy: 2200 }]
      var [tree, nodes, _] = await capture(
        'latest',
        [...away, move(2.6, 'jump-latest')],
        undefined,
        undefined,
        undefined,
        undefined,
        undefined,
        2.8,
      )
      var jump = v.first(
        Array.from(nodes)
          .filter((n) => v.get(n, 'key') === 'jump-latest' && v.contains(n, 'rect'))
          .map((n) => n),
      )
      v.check(v.equal(jump.rect.slice(2), [36, 36]) && jump.radius === 8, () => jump)
      v.check(tree.pointer.cursor === 'pointer', () => tree.pointer)
      v.check(v.get(v.get(tree, 'tooltip', {}), 'text') === 'Scroll to latest message', () => v.get(tree, 'tooltip'))
      var [_, nodes, _] = await capture('latest-click', [...away, tap(2.6, 'jump-latest')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'jump-latest')))
      var [_, nodes, _] = await capture('stop-review', [tap(1.8, 'stop-turn')], undefined, true)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'stop-confirmation')))
      var [_, nodes, _] = await capture('model-open', [tap(1.8, 'select-session-model')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'session-model-dialog')))
      var [_, nodes, _] = await capture('variant-open', [tap(1.8, 'select-thinking-effort')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'session-model-dialog')))
      var [_, nodes, _] = await capture('expanded', [tap(1.8, 'toggle-composer')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'restore-compact-composer')))
      var [_, nodes, _] = await capture('restored', [tap(1.5, 'toggle-composer'), tap(2.3, 'toggle-composer')])
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'restore-compact-composer')))
      await capture('narrow', undefined, undefined, undefined, undefined, '1120x940')
      await capture('scale-125', undefined, undefined, undefined, undefined, undefined, 1.25)
      console.log(
        `PASS: ${count} Windows hardware scenarios; zero submissions, uploads, recording launches, aborts or other backend mutations.`,
      )
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
