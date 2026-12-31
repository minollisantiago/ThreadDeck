import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-thread-sidebar.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const [PS, OUT] = [support.PS, support.OUT]
export const [tap, flatten] = [support.tap, support.flatten]
export const [A, B] = ['100000000000000001', '100000000000000002']
export class Handler extends support.Handler {
  async do_GET() {
    var url = v.route(this.path)
    if (url.path === '/api/search') {
      var query = v.get(v.query(url.query), 'q', [''])[0]
      if (v.contains(query, 'offline')) {
        this.send_json({ error: 'Synthetic search outage' }, 503)
      } else {
        this.send_json({
          hits: v.contains(query, 'missing')
            ? []
            : [
                {
                  title: 'Review the generated layout',
                  project: 'ThreadDeck',
                  threadId: B,
                  excerpt:
                    'The quiet lagoon was recorded inside this published conversation. This full-width excerpt should remain readable without squeezing the project sidebar.',
                },
              ],
          indexed: 3,
          indexing: false,
          error: null,
        })
      }
    } else {
      if (url.path === '/api/chat/info') {
        this.send_json({ protocol: 1, actor: 'local-operator', capabilities: ['history', 'prompt'] })
      } else {
        if (v.present(url.path.endsWith('/messages'))) {
          this.send_json({
            messages: [
              {
                id: '100000000000000099',
                timestamp: '2026-12-13T12:00:00Z',
                author: { username: 'Fixture', bot: true },
                content: '## Published conversation\n\nThe quiet lagoon is in this message.',
                attachments: [],
              },
            ],
            cursor: 'fixture',
            before: null,
            stale: false,
          })
        } else {
          if (v.present(url.path.endsWith('/changes'))) {
            this.send_json({ cursor: 'fixture', resync: false, changes: [], stale: false })
          } else {
            await super.do_GET()
          }
        }
      }
    }
  }
}
export function typed(at, value) {
  return { t: at, type: 'type', text: value, every: 0.08 }
}
export function key(at, name, modifiers = {}) {
  if (v.present(v.get(modifiers, 'ctrl'))) {
    modifiers.cmd = true
  }
  return { t: at, type: 'key', name: name, ...modifiers }
}
export async function main() {
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var installed = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var server = await v.serve(Handler)

  try {
    var tmp = fs.mkdtempSync(path.join(installed, 'search-workspace-verify-'))
    try {
      var root = tmp
      v.copy(
        path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'),
        path.join(root, 'ThreadDeck-Search-Verify.exe'),
      )
      v.copy(path.join(installed, 'libunwind.dll'), root)
      var win = v.output(['wslpath', '-w', String(root)]).trim()
      async function capture(name, events, at = 3.5, light = false, hidden = false, size = '1440x940') {
        var scenario = path.join(root, name)
        var state = path.join(scenario, 'state/ThreadDeckRunePrototype')
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({
            mode: v.present(light) ? 'light' : 'dark',
            dark: 'charcoal',
            filter: 'all',
            sidebar_hidden: hidden,
            vim: false,
          }),
          'utf8',
        )
        fs.writeFileSync(path.join(scenario, 'input.json'), JSON.stringify({ events: events }), 'utf8')
        var endpoint = v.concat(win + '\\', name)
        var command = `$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='${endpoint}\\state'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${endpoint}\\gpu.json';
$null=Invoke-RestMethod 'http://127.0.0.1:${server.server_port}/api/snapshot';
$p=Start-Process -FilePath '${win}\\ThreadDeck-Search-Verify.exe' -WorkingDirectory '${win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','${at}','--size','${size}','--scale','1','--script','${endpoint}\\input.json','--tree','${endpoint}\\tree.json','--snap','${endpoint}\\screen.png') -RedirectStandardError '${endpoint}\\stderr.log' -Wait -PassThru;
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
        for (var source of ['tree.json', 'screen.png']) {
          v.copy(path.join(scenario, source), path.join(OUT, `search-workspace-${name}-${source}`))
        }
        v.check(!v.present(Handler.mutations), () => Handler.mutations)
        return [nodes, state]
      }
      for (var light of [false, true]) {
        var [nodes, _] = await capture(
          v.present(light) ? 'titles-light' : 'titles-dark',
          [tap(0.6, 'sidebar-search'), typed(1.0, 'Review')],
          undefined,
          light,
        )
        var search = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'search-workspace' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        var result = v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'finder-hit-0' && v.contains(n, 'rect'))
            .map((n) => n.rect),
        )
        v.check(search[0] === 530 && result[0] >= 550 && result[2] > 750, () => [search, result])
        v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'collapse-ThreadDeck')))
        for (var cap of ['navigate', 'open', 'return', 'scope', 'tabs']) {
          var rect = v.first(
            Array.from(nodes)
              .filter((n) => v.equal(v.get(n, 'key'), `search-keycap-${cap}`) && v.contains(n, 'rect'))
              .map((n) => n.rect),
          )
          v.check(rect[3] === 20 && rect[2] >= 20, () => [cap, rect])
        }
      }
      console.log('PASS: title results use the main document width in dark/light; project navigation remains visible.')
      var cycle = [key(0.6, 'Tab', { ctrl: true }), typed(1.0, 'lagoon'), key(1.8, 'Tab', { ctrl: true })]
      var [nodes, _] = await capture('ctrl-tab-history', cycle)
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'thread-search' && v.get(n, 'text') === 'lagoon' && v.present(v.get(n, 'focused')),
          ),
        ),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'full-width excerpt'))))
      var [nodes, _] = await capture('ctrl-tab-titles', cycle.concat([key(2.4, 'Tab', { ctrl: true })]))
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'thread-search' && v.get(n, 'text') === 'lagoon' && v.present(v.get(n, 'focused')),
          ),
        ),
      )
      v.check(
        v.present(
          Array.from(nodes).some(
            (n) => v.get(n, 'key') === 'search-scope-threads' && v.contains(v.get(n, 'states', []), 'checked'),
          ),
        ),
      )
      var [nodes, _] = await capture(
        'ctrl-shift-tab',
        cycle.concat([key(2.4, 'Tab', { ctrl: true, shift: true }), key(2.7, 'Tab', { ctrl: true, shift: true })]),
      )
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'full-width excerpt'))))
      console.log(
        'PASS: Ctrl+Tab and Ctrl+Shift+Tab cycle search scopes while preserving the query and input focus; footer uses Electron-sized keycaps.',
      )
      var history = [tap(0.6, 'sidebar-search'), tap(0.95, 'search-scope-messages'), typed(1.2, 'lagoon')]
      var [nodes, _] = await capture('messages', history)
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'full-width excerpt'))))
      var [nodes, _] = await capture('opened', history.concat([key(2.5, 'Enter')]), 4)
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-workspace')))
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'quiet lagoon is in this message'))))
      console.log(
        'PASS: published-message search shows full excerpts; Enter renders the chosen Markdown conversation in the same document area.',
      )
      var [nodes, _] = await capture('back', history.concat([key(2.5, 'Enter'), tap(3.2, 'navigate-back')]), 4.5)
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'thread-search' && v.get(n, 'text') === 'lagoon')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'finder-hit-0')))
      var [nodes, _] = await capture(
        'forward',
        history.concat([key(2.5, 'Enter'), tap(3.2, 'navigate-back'), tap(4.2, 'search-navigate-forward')]),
        5.5,
      )
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-workspace')))
      v.check(v.present(Array.from(nodes).some((n) => v.contains(v.get(n, 'text', ''), 'quiet lagoon is in this message'))))
      console.log('PASS: Back restores the search query/results; Forward returns to the matching conversation.')
      var opened = [
        tap(0.6, 'thread-0'),
        tap(1.0, `composer-${A}`),
        typed(1.2, 'Preserve my unsent draft'),
        key(3.4, 'k', { ctrl: true }),
      ]
      var [nodes, state] = await capture(
        'cancel-preserves-draft',
        opened.concat([typed(3.8, 'Review'), key(4.6, 'Enter', { ctrl: true }), key(4.9, 'Escape')]),
        6,
      )
      var saved = JSON.parse(fs.readFileSync(path.join(state, `drafts/${A}.json`), 'utf8'))
      v.check(saved.data.text === 'Preserve my unsent draft')
      v.check(!v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-workspace')))
      v.check(
        v.present(Array.from(nodes).some((n) => v.equal(v.get(n, 'key'), `composer-${A}`) && v.present(v.get(n, 'focused')))),
      )
      console.log('PASS: Ctrl+Enter cannot send from search; Escape restores composer focus and the exact saved draft.')
      var [nodes, _] = await capture(
        'hidden-sidebar',
        [key(0.6, 'k', { ctrl: true }), tap(0.95, 'search-scope-messages'), typed(1.2, 'lagoon')],
        undefined,
        undefined,
        true,
      )
      v.check(
        v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'sidebar-slot' && v.contains(n, 'rect'))
            .map((n) => n.rect[2]),
        ) === 0,
      )
      v.check(
        v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'search-workspace' && v.contains(n, 'rect'))
            .map((n) => n.rect[0]),
        ) === 88,
      )
      var [nodes, _] = await capture('empty', [tap(0.6, 'sidebar-search'), typed(1.0, 'zz-no-matches')])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'finder-empty')))
      var [nodes, _] = await capture('error', [
        tap(0.6, 'search-titles'),
        tap(0.95, 'search-scope-messages'),
        typed(1.2, 'offline'),
      ])
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-error')))
      v.check(v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'search-retry')))
      var [nodes, _] = await capture('narrow', history, undefined, undefined, undefined, '1120x940')
      v.check(
        v.first(
          Array.from(nodes)
            .filter((n) => v.get(n, 'key') === 'finder-hit-0' && v.contains(n, 'rect'))
            .map((n) => n.rect[2]),
        ) > 450,
      )
      console.log('PASS: hidden sidebar stays hidden; empty/error states offer readable recovery without mutations.')
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
