#!/usr/bin/env python3
"""Real native tray lifecycle against the synthetic loopback backend only."""
import http.server
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading

ROOT = Path(__file__).resolve().parent.parent
PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'

def main():
    spec = importlib.util.spec_from_file_location('fixture', ROOT / 'scripts/verify-chat.py')
    fixture = importlib.util.module_from_spec(spec); spec.loader.exec_module(fixture)
    fixture.reset()
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), fixture.Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    directory = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    executable = directory / 'ThreadDeck-Rune-Desktop-Verify.exe'
    shutil.copy2(ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', executable)
    try:
        with tempfile.TemporaryDirectory(prefix='desktop-native-', dir=directory) as temp:
            state = Path(temp); (state / 'ThreadDeckRunePrototype').mkdir()
            (state / 'ThreadDeckRunePrototype/desktop.json').write_text(json.dumps({'paused': True, 'closeToTray': True}))
            state_win = subprocess.check_output(['wslpath', '-w', temp], text=True).strip()
            script = r'''
param([string]$Executable,[string]$State,[string]$Port)
$ErrorActionPreference='Stop'; $env:LOCALAPPDATA=$State; $env:THREADDECK_RUNE_PORT=$Port
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class DesktopProbe {
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,uint m,IntPtr a,IntPtr b);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w,int command);
}
'@
function Wait-For([scriptblock]$condition,[string]$message) {
 $end=[DateTime]::UtcNow.AddSeconds(15)
 do { if (& $condition) { return }; Start-Sleep -Milliseconds 100 } while ([DateTime]::UtcNow -lt $end)
 throw $message
}
function Invoke-Named($root,[string]$name) {
 $buttonCondition=New-Object System.Windows.Automation.AndCondition(
  (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,$name)),
  (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Button)))
 Wait-For { $null -ne $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$buttonCondition) } "Missing UIA button: $name"
 $element=$root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$buttonCondition)
 $pattern=$null
 if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$pattern)) { $pattern.Invoke() }
 elseif ($element.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern,[ref]$pattern)) { $pattern.Expand() }
 elseif ($element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$pattern)) { $pattern.Toggle() }
 else { throw "No accessible activation pattern for $name" }
}
$process=$null
try {
 $process=Start-Process -FilePath $Executable -ArgumentList @('--require-hardware') -PassThru
 Wait-For { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } 'Native app did not open'
 Start-Sleep -Seconds 3; $process.Refresh(); $window=$process.MainWindowHandle
 [DesktopProbe]::PostMessage($window,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
 Wait-For { -not [DesktopProbe]::IsWindowVisible($window) } 'Close-to-tray did not hide the window'
 if ($process.HasExited) { throw 'Close-to-tray exited instead of retaining the app' }
 [DesktopProbe]::ShowWindow($window,9) | Out-Null
 Wait-For { [DesktopProbe]::IsWindowVisible($window) } 'Could not restore isolated verification window'
 $root=[System.Windows.Automation.AutomationElement]::FromHandle($window)
 Invoke-Named $root 'App controls'; Invoke-Named $root 'Desktop notifications'; Invoke-Named $root 'Quit ThreadDeck Rust'
 if (-not $process.WaitForExit(15000)) { throw 'Guarded desktop Quit did not finish' }
 Write-Output 'PASS: real close-to-tray retains the native app; UI Automation opens preferences and guarded Quit exits cleanly.'
} finally { if ($null -ne $process -and -not $process.HasExited) { $process.Kill(); $process.WaitForExit() } }
'''
            path = state / 'verify.ps1'; path.write_text(script)
            subprocess.run([PS, '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', state_win + '\\verify.ps1',
                            '-Executable', local + '\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Desktop-Verify.exe', '-State', state_win, '-Port', str(server.server_port)], check=True, timeout=90)
            assert not fixture.state['submits'], 'Native lifecycle verification must never send prompts'
    finally:
        server.shutdown(); server.server_close()

if __name__ == '__main__':
    main()
