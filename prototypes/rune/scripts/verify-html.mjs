import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'

export const ROOT = path.resolve(import.meta.dirname, '..')
export const PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
export function powershell(command) {
  return v.output([PS, '-NoProfile', '-NonInteractive', '-Command', command]).trim()
}
export function wsl(value) {
  return v.output(['wslpath', '-u', value]).trim()
}
export function win(value) {
  return v.output(['wslpath', '-w', String(value)]).trim()
}
export async function main() {
  var interactive = v.contains(process.argv.slice(1), '--interactive')
  var node = powershell('(Get-Command node.exe).Source')
  var local = powershell('$env:LOCALAPPDATA')
  var temp = fs.mkdtempSync(path.join(wsl(local), 'html-verify-'))
  try {
    var root = temp
    var exe = path.join(root, 'ThreadDeck-Rune-Verify.exe')
    var build = path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview')
    v.copy(path.join(build, 'threaddeck-html-preview.exe'), exe)
    v.copy(path.join(build, 'WebView2Loader.dll'), root)
    v.copy(path.join(wsl(local), 'ThreadDeckRunePrototype/libunwind.dll'), root)
    var result = await v.run(
      [
        wsl(node),
        win(path.join(ROOT, v.present(interactive) ? 'scripts/verify-html-interactive.cjs' : 'scripts/verify-html.cjs')),
        win(exe),
        win(path.join(path.dirname(path.dirname(ROOT)), 'node_modules/playwright-core')),
        win(root),
      ],
      { text: true, capture_output: true, timeout: 180 },
    )
    fs.writeFileSync(
      v.present(interactive) ? '/tmp/opencode/rune-html-interactive-security.log' : '/tmp/opencode/rune-html-security.log',
      v.concat(result.stdout, result.stderr),
      'utf8',
    )
    if (v.present(fs.existsSync(path.join(root, 'interactive-html.png')))) {
      v.copy(path.join(root, 'interactive-html.png'), '/tmp/opencode/rune-interactive-html.png')
    }
    if (v.present(fs.existsSync(path.join(root, 'isolated-html.png')))) {
      v.copy(path.join(root, 'isolated-html.png'), '/tmp/opencode/rune-isolated-html.png')
    }
    console.log(v.concat(result.stdout, result.stderr))
    process.exitCode = result.returncode
  } finally {
    fs.rmSync(temp, { recursive: true, force: true })
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
