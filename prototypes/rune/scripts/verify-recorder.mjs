import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as helper from './verify-html.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')

export async function main() {
  var node = helper.powershell('(Get-Command node.exe).Source')
  var local = helper.powershell('$env:LOCALAPPDATA')
  var temp = fs.mkdtempSync(path.join(helper.wsl(local), 'recorder-verify-'))
  try {
    var root = temp
    var build = path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview')
    var exe = path.join(root, 'ThreadDeck-Rune-Verify.exe')
    v.copy(path.join(build, 'threaddeck-audio-recorder.exe'), exe)
    v.copy(path.join(build, 'WebView2Loader.dll'), root)
    v.copy(path.join(helper.wsl(local), 'ThreadDeckRunePrototype/libunwind.dll'), root)
    var result = await v.run(
      [
        helper.wsl(node),
        helper.win(path.join(ROOT, 'scripts/verify-recorder.cjs')),
        helper.win(exe),
        helper.win(path.join(path.dirname(path.dirname(ROOT)), 'node_modules/playwright-core')),
        helper.win(root),
      ],
      { text: true, capture_output: true, timeout: 600 },
    )
    fs.writeFileSync('/tmp/opencode/rune-recorder-webview.log', v.concat(result.stdout, result.stderr), 'utf8')
    for (var name of ['recorder-dark', 'recorder-light']) {
      if (v.present(fs.existsSync(path.join(root, `${name}.png`)))) {
        v.copy(path.join(root, `${name}.png`), `/tmp/opencode/rune-${name}.png`)
      }
    }
    console.log(v.concat(result.stdout, result.stderr))
    process.exitCode = result.returncode
  } finally {
    fs.rmSync(temp, { recursive: true, force: true })
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
