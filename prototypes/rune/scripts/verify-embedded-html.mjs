import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as support from './verify-chat.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export const PS = support.PS
export const HTML = Buffer.from(
  '3c21646f63747970652068746d6c3e3c7374796c653e626f64797b6261636b67726f756e643a233136323433613b636f6c6f723a236565663466663b666f6e743a313870782073616e732d73657269663b70616464696e673a333270787d68317b636f6c6f723a233738643262347d627574746f6e7b70616464696e673a313270783b626f726465722d7261646975733a3670787d3c2f7374796c653e0a3c68313e456d6265646465642048544d4c206174746163686d656e743c2f68313e3c703e5468697320646f63756d656e7420697320696e7369646520746865205275737420636861742070616e656c2e3c2f703e0a3c627574746f6e2069643d22636f756e74657222206f6e636c69636b3d22746869732e74657874436f6e74656e743d27436f756e743a20272b282b2b77696e646f772e636f756e7429223e436f756e743a20303c2f627574746f6e3e0a3c7363726970743e77696e646f772e5f5f65786563757465643d747275653b77696e646f772e636f756e743d303b3c2f7363726970743e3c703e536f757263652c20646f776e6c6f616420616e6420747275737420636f6e74726f6c732073746179206e61746976652e3c2f703e',
  'hex',
)
export class Handler extends support.Handler {
  async do_GET() {
    if (v.present(this.server.video) && v.present(this.path.split('?')[0].endsWith('/messages'))) {
      this.respond({
        cursor: 'video:0',
        before: null,
        stale: false,
        messages: [
          {
            id: '100000000000000099',
            channel_id: support.A,
            timestamp: '2026-10-29T00:00:00Z',
            author: { id: 'bot', username: 'Kimaki', bot: true },
            attachments: [{ id: support.FILE, filename: 'Relay.mp4', size: 0 }],
          },
        ],
      })
    } else {
      if (v.present(this.server.video) && v.present(this.path.endsWith(support.FILE + '?thumbnail=1'))) {
        this.respond(this.server.thumbnail, 200, true)
      } else {
        if (v.contains(this.path, '/attachments/') && v.present(this.path.endsWith(support.FILE))) {
          this.server.downloads += 1
          this.respond(this.server.video || HTML, 200, true)
        } else {
          await super.do_GET()
        }
      }
    }
  }
}
export function ps(command) {
  return v.output([PS, '-NoProfile', '-NonInteractive', '-Command', command]).trim()
}
export function win(endpoint) {
  return v.output(['wslpath', '-w', String(endpoint)]).trim()
}
export async function main() {
  support.reset('html-source')
  var server = await v.serve(Handler)
  server.video = null
  server.downloads = 0
  if (v.contains(process.argv.slice(1), '--video')) {
    var ffmpeg = v.output(['node', '-p', 'require("ffmpeg-static")']).trim()
    server.video = v.binary(
      [
        ffmpeg,
        '-loglevel',
        'error',
        '-f',
        'lavfi',
        '-i',
        'testsrc2=size=320x180:rate=12:duration=6',
        '-c:v',
        'libx264',
        '-movflags',
        'frag_keyframe+empty_moov',
        '-f',
        'mp4',
        'pipe:1',
      ],
      undefined,
    )
    server.thumbnail = v.binary(
      [ffmpeg, '-loglevel', 'error', '-i', 'pipe:0', '-frames:v', '1', '-f', 'mjpeg', 'pipe:1'],
      server.video,
    )
  }

  var local = ps('$env:LOCALAPPDATA')
  var directory = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  try {
    var tmp = fs.mkdtempSync(path.join(directory, 'embedded-html-verify-'))
    try {
      var root = tmp
      var build = path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview')
      for (var [source, target] of [
        ['threaddeck-rune-prototype.exe', 'Embedded-Verify.exe'],
        ['threaddeck-html-preview.exe', 'threaddeck-html-preview.exe'],
        ['WebView2Loader.dll', 'WebView2Loader.dll'],
      ]) {
        v.copy(path.join(build, source), path.join(root, target))
      }
      v.copy(path.join(directory, 'libunwind.dll'), root)
      var node = v.output(['wslpath', '-u', ps('(Get-Command node.exe).Source')]).trim()
      for (var mode of v.present(server.video) ? ['video'] : ['safe', 'interactive']) {
        support.reset('html-source')
        var state = path.join(root, `state-${mode}/ThreadDeckRunePrototype`)
        fs.mkdirSync(state, { recursive: true })
        fs.writeFileSync(
          path.join(state, 'preferences.json'),
          JSON.stringify({ mode: 'dark', dark: 'original', filter: 'all', vim: false }),
          'utf8',
        )
        var result = await v.run(
          [
            String(node),
            win(path.join(ROOT, 'scripts/verify-embedded-html.cjs')),
            win(path.join(root, 'Embedded-Verify.exe')),
            win(path.join(path.dirname(path.dirname(ROOT)), 'node_modules/playwright-core')),
            win(root),
            String(server.server_port),
            mode,
          ],
          { text: true, capture_output: true, timeout: 180 },
        )
        console.log(v.concat(result.stdout, result.stderr))
        if (v.present(result.returncode)) {
          break
        }
      }
      for (var name of ['embedded-html.png', 'embedded-html-window.png', 'live-tree.json', 'main-stderr.log']) {
        if (v.present(fs.existsSync(path.join(root, name)))) {
          v.copy(path.join(root, name), path.join('/tmp/opencode', 'rune-' + name))
        }
      }
      v.check(result.returncode === 0, () => 'Live embedded HTML verification failed')
      if (v.present(server.video)) {
        v.check(server.downloads === 1)
      }
      v.check(!v.present(support.state.submits) && !v.present(support.state.uploads))
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
