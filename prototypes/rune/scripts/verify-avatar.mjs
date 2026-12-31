import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'

export const user = process.argv.slice(1)[1]
v.check(v.present(/^\d+$/.test(user)) && 17 <= v.size(user) && v.size(user) <= 20)
const response = await fetch(`http://127.0.0.1:43127/api/chat/profile?userId=${user}`, { signal: AbortSignal.timeout(4000) })
var identity = await response.json()
v.check(v.present(v.get(v.get(identity, 'profile', {}), 'avatarUrl')), () => 'Selected profile has no avatar')
export class Handler extends v.Handler {
  async do_GET() {
    var value = v.present(this.path.startsWith('/api/chat/profile')) ? identity : { projects: [] }
    var body = Buffer.from(JSON.stringify(value))
    this.response.statusCode = 200
    this.response.setHeader('Content-Type', 'application/json')
    this.response.setHeader('Content-Length', String(v.size(body)))
    this.response.flushHeaders()
    this.response.write(body)
  }
}
export const ps = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
export const local = v.output([ps, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
export const directory = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
export const exe = path.join(directory, 'ThreadDeck-Rune-Avatar-Verify.exe')
export const root = path.resolve(import.meta.dirname, '..')
v.copy(path.join(root, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'), exe)
export const server = await v.serve(Handler)

try {
  var temp = fs.mkdtempSync(path.join(directory, 'avatar-verify-'))
  try {
    var folder = temp
    var win = v.output(['wslpath', '-w', temp]).trim()
    fs.writeFileSync(
      path.join(folder, 'input.json'),
      JSON.stringify({
        events: [
          { t: 0.8, type: 'tap', key: 'profile-trigger', hold: 0.03 },
          { t: 1, type: 'tap', key: 'discord-avatar', wait_s: 15, hold: 0.03 },
        ],
      }),
      'utf8',
    )
    var command = `$ErrorActionPreference='Stop'; $env:LOCALAPPDATA='${win}'; $env:THREADDECK_RUNE_PORT='${server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='${win}\\gpu.json';
$null=Invoke-RestMethod -Uri 'http://127.0.0.1:${server.server_port}/api/snapshot' -TimeoutSec 10;
$p=Start-Process -FilePath '${local}\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Avatar-Verify.exe' -WorkingDirectory '${local}\\ThreadDeckRunePrototype' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','2','--script','${win}\\input.json','--tree','${win}\\tree.json','--scale','1') -RedirectStandardError '${win}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode`
    var result = await v.run([ps, '-NoProfile', '-NonInteractive', '-Command', command], {
      capture_output: true,
      text: true,
      timeout: 45,
    })
    v.check(result.returncode === 0, () => [
      result.stdout,
      result.stderr,
      fs.readFileSync(path.join(folder, 'stderr.log'), 'utf8'),
    ])
    var [nodes, stack] = [[], [JSON.parse(fs.readFileSync(path.join(folder, 'tree.json'), 'utf8'))]]
    while (v.present(stack)) {
      var value = stack.pop()
      if (v.present(v.record(value))) {
        nodes.push(value)
        stack.push(...Object.values(value))
      } else {
        if (v.present(Array.isArray(value))) {
          stack.push(...value)
        }
      }
    }
    var errors = Array.from(nodes)
      .filter((n) => v.get(n, 'key') === 'identity-error' && v.present(v.get(n, 'text')))
      .map((n) => v.get(n, 'text'))
    v.check(
      v.present(Array.from(nodes).some((n) => v.get(n, 'key') === 'discord-avatar')),
      () => `Native CDN avatar missing; alerts: ${errors}`,
    )
    var gpu = JSON.parse(fs.readFileSync(path.join(folder, 'gpu.json'), 'utf8'))
    v.check(v.present(gpu.hardware) && gpu.backend === 'Dx12')
    console.log('PASS: profile endpoint -> HTTPS Discord CDN -> native image decode -> hardware GPU avatar.')
    console.log('Synthetic inventory only; no prompts sent, no profile selection persisted, temporary captures removed.')
  } finally {
    fs.rmSync(temp, { recursive: true, force: true })
  }
} finally {
  server.close()
  fs.rmSync(exe, { force: true })
}
