import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'
import * as fixture from './verify-chat.mjs'

export const ROOT = path.resolve(import.meta.dirname, '..')
export const PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
export async function main() {
  fixture.reset()
  var server = await v.serve(fixture.Handler)

  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var directory = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var executable = path.join(directory, 'ThreadDeck-Rune-Desktop-Verify.exe')
  v.copy(path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'), executable)
  try {
    var temp = fs.mkdtempSync(path.join(directory, 'desktop-native-'))
    try {
      var state = temp
      fs.mkdirSync(path.join(state, 'ThreadDeckRunePrototype'), { recursive: true })
      fs.writeFileSync(
        path.join(state, 'ThreadDeckRunePrototype/desktop.json'),
        JSON.stringify({ paused: true, closeToTray: true }),
        'utf8',
      )
      var state_win = v.output(['wslpath', '-w', temp]).trim()
      var script =
        "\nparam([string]$Executable,[string]$State,[string]$Port)\n$ErrorActionPreference='Stop'; $env:LOCALAPPDATA=$State; $env:THREADDECK_RUNE_PORT=$Port\nAdd-Type -AssemblyName UIAutomationClient,UIAutomationTypes\nAdd-Type @'\nusing System;\nusing System.Runtime.InteropServices;\npublic static class DesktopProbe {\n [DllImport(\"user32.dll\")] public static extern bool PostMessage(IntPtr w,uint m,IntPtr a,IntPtr b);\n [DllImport(\"user32.dll\")] public static extern bool IsWindowVisible(IntPtr w);\n [DllImport(\"user32.dll\")] public static extern bool ShowWindow(IntPtr w,int command);\n}\n'@\nfunction Wait-For([scriptblock]$condition,[string]$message) {\n $end=[DateTime]::UtcNow.AddSeconds(15)\n do { if (& $condition) { return }; Start-Sleep -Milliseconds 100 } while ([DateTime]::UtcNow -lt $end)\n throw $message\n}\nfunction Invoke-Named($root,[string]$name) {\n $buttonCondition=New-Object System.Windows.Automation.AndCondition(\n  (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,$name)),\n  (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Button)))\n Wait-For { $null -ne $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$buttonCondition) } \"Missing UIA button: $name\"\n $element=$root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$buttonCondition)\n $pattern=$null\n if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$pattern)) { $pattern.Invoke() }\n elseif ($element.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern,[ref]$pattern)) { $pattern.Expand() }\n elseif ($element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$pattern)) { $pattern.Toggle() }\n else { throw \"No accessible activation pattern for $name\" }\n}\n$process=$null\ntry {\n $process=Start-Process -FilePath $Executable -ArgumentList @('--require-hardware') -PassThru\n Wait-For { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } 'Native app did not open'\n Start-Sleep -Seconds 3; $process.Refresh(); $window=$process.MainWindowHandle\n [DesktopProbe]::PostMessage($window,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null\n Wait-For { -not [DesktopProbe]::IsWindowVisible($window) } 'Close-to-tray did not hide the window'\n if ($process.HasExited) { throw 'Close-to-tray exited instead of retaining the app' }\n [DesktopProbe]::ShowWindow($window,9) | Out-Null\n Wait-For { [DesktopProbe]::IsWindowVisible($window) } 'Could not restore isolated verification window'\n $root=[System.Windows.Automation.AutomationElement]::FromHandle($window)\n Invoke-Named $root 'App controls'; Invoke-Named $root 'Desktop notifications'; Invoke-Named $root 'Quit ThreadDeck Rust'\n if (-not $process.WaitForExit(15000)) { throw 'Guarded desktop Quit did not finish' }\n Write-Output 'PASS: real close-to-tray retains the native app; UI Automation opens preferences and guarded Quit exits cleanly.'\n} finally { if ($null -ne $process -and -not $process.HasExited) { $process.Kill(); $process.WaitForExit() } }\n"
      var endpoint = path.join(state, 'verify.ps1')
      fs.writeFileSync(endpoint, script, 'utf8')
      await v.run(
        [
          PS,
          '-NoProfile',
          '-NonInteractive',
          '-ExecutionPolicy',
          'Bypass',
          '-File',
          state_win + '\\verify.ps1',
          '-Executable',
          local + '\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Desktop-Verify.exe',
          '-State',
          state_win,
          '-Port',
          String(server.server_port),
        ],
        { check: true, timeout: 90 },
      )
      v.check(!v.present(fixture.state.submits), () => 'Native lifecycle verification must never send prompts')
    } finally {
      fs.rmSync(temp, { recursive: true, force: true })
    }
  } finally {
    server.close()
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
