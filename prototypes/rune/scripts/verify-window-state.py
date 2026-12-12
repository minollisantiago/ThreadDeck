#!/usr/bin/env python3
"""Real Windows placement restart checks; synthetic loopback backend only."""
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
    fixture = importlib.util.module_from_spec(spec); spec.loader.exec_module(fixture); fixture.reset()
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), fixture.Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    directory = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    shutil.copy2(ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', directory / 'ThreadDeck-Rune-Placement-Verify.exe')
    try:
        with tempfile.TemporaryDirectory(prefix='placement-verify-', dir=directory) as temp:
            state = Path(temp); state_win = subprocess.check_output(['wslpath', '-w', temp], text=True).strip()
            script = r'''
param([string]$Executable,[string]$State,[string]$Port)
$ErrorActionPreference='Stop'; $env:LOCALAPPDATA=$State; $env:THREADDECK_RUNE_PORT=$Port
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;
using System.Text;
public static class PlacementProbe {
 [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w,out RECT rect);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr w,IntPtr after,int x,int y,int width,int height,uint flags);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,uint m,IntPtr a,IntPtr b);
 [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
 public delegate bool EnumProc(IntPtr w,IntPtr data);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback,IntPtr data);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w,out uint process);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
 [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr w);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr w,StringBuilder text,int max);
 public static string Title(IntPtr w) { var text=new StringBuilder(512); GetWindowText(w,text,512); return text.ToString(); }
 public static IntPtr[] Windows(uint process) {
  var list=new List<IntPtr>(); EnumWindows((w,d)=>{uint p; GetWindowThreadProcessId(w,out p); if(p==process && IsWindowVisible(w)) list.Add(w); return true;},IntPtr.Zero); return list.ToArray();
 }
}
'@
[PlacementProbe]::SetThreadDpiAwarenessContext([IntPtr](-4)) | Out-Null
function Require($value,[string]$message) { if (-not $value) { throw $message } }
function Wait-For([scriptblock]$check,[string]$message) {
 $end=[DateTime]::UtcNow.AddSeconds(20)
 do { if (& $check) { return }; Start-Sleep -Milliseconds 100 } while ([DateTime]::UtcNow -lt $end)
 throw $message
}
function Start-Client {
 $script:process=Start-Process -FilePath $Executable -ArgumentList @('--require-hardware') -PassThru
 Wait-For { $script:process.Refresh(); $script:process.MainWindowHandle -ne [IntPtr]::Zero } 'Placement test window did not appear'
 Start-Sleep -Seconds 2; $script:process.Refresh(); $script:window=$script:process.MainWindowHandle
}
function Close-Client {
 [PlacementProbe]::PostMessage($script:window,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
 Require ($script:process.WaitForExit(15000)) 'Guarded close did not finish'
}
function Rect {
 $r=New-Object PlacementProbe+RECT; Require ([PlacementProbe]::GetWindowRect($script:window,[ref]$r)) 'Cannot query window rectangle'
 return @($r.Left,$r.Top,($r.Right-$r.Left),($r.Bottom-$r.Top))
}
function Same-Rect($a,$b) { for($i=0;$i -lt 4;$i++) { if([Math]::Abs($a[$i]-$b[$i]) -gt 3) { return $false } }; return $true }
function Children { return @([PlacementProbe]::Windows($script:process.Id) | Where-Object { $_ -ne $script:window -and [PlacementProbe]::Title($_).StartsWith('Native composer fixture') }) }
$process=$null; $filename=Join-Path $State 'ThreadDeckRunePrototype\window-placements\main.json'
try {
 Start-Client
 Require ([PlacementProbe]::SetWindowPos($window,[IntPtr]::Zero,80,90,1260,780,0x14)) 'Could not move verification window'
 Wait-For { (Test-Path -LiteralPath $filename) -and ((Get-Content -Raw -LiteralPath $filename | ConvertFrom-Json).placement.position[0] -eq 80) } 'Normal placement was not saved'
 $normal=Rect; $saved=Get-Content -Raw -LiteralPath $filename | ConvertFrom-Json
 Close-Client; Start-Client
 Require (Same-Rect (Rect) $normal) "Normal placement did not restore: $(Rect), expected $normal"
 $root=[System.Windows.Automation.AutomationElement]::FromHandle($window)
 $buttons=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Button)))
 $thread=@($buttons | Where-Object { $_.Current.Name.StartsWith('Open conversation Native composer fixture') })[0]
 $thread.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
 $detachCondition=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Open thread in a separate window')
 Wait-For { $null -ne $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$detachCondition) } 'Detached-window action did not appear'
 $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$detachCondition).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
 Wait-For { @(Children).Count -eq 1 } 'Detached window did not open'
 $child=@(Children)[0]
 Start-Sleep -Seconds 2
 Require ([PlacementProbe]::SetWindowPos($child,[IntPtr]::Zero,160,180,960,760,0x14)) 'Could not move detached window'
 $childFile=Join-Path $State 'ThreadDeckRunePrototype\window-placements\thread-1580548865910898688.json'
 Wait-For { (Test-Path -LiteralPath $childFile) -and ((Get-Content -Raw -LiteralPath $childFile | ConvertFrom-Json).placement.position[0] -eq 160) } 'Detached placement did not get its own key'
 [PlacementProbe]::PostMessage($child,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
 Wait-For { -not [PlacementProbe]::IsWindow($child) } 'Detached close did not complete'
 $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$detachCondition).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
 Wait-For { @(Children).Count -eq 1 } 'Detached window did not reopen'
 $child=@(Children)[0]
 Start-Sleep -Seconds 2; $childRect=New-Object PlacementProbe+RECT
 Require ([PlacementProbe]::GetWindowRect($child,[ref]$childRect)) 'Cannot query detached rectangle'
 Require ([Math]::Abs($childRect.Left-160) -le 3 -and [Math]::Abs($childRect.Top-180) -le 3) "Detached placement was not restored: actual $($childRect.Left),$($childRect.Top); saved $(Get-Content -Raw -LiteralPath $childFile)"
 Require (Same-Rect (Rect) $normal) 'Detached geometry overwrote the main window'
 [PlacementProbe]::PostMessage($child,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
 Wait-For { -not [PlacementProbe]::IsWindow($child) } 'Reopened detached close did not complete'
 [PlacementProbe]::PostMessage($window,0x112,[IntPtr]0xF030,[IntPtr]::Zero) | Out-Null
 Wait-For { [PlacementProbe]::IsZoomed($window) } 'Native maximize did not happen'
 Wait-For { (Get-Content -Raw -LiteralPath $filename | ConvertFrom-Json).placement.maximized } 'Maximized placement was not saved'
 [PlacementProbe]::PostMessage($window,0x112,[IntPtr]0xF020,[IntPtr]::Zero) | Out-Null
 Wait-For { [PlacementProbe]::IsIconic($window) } 'Native minimize did not happen'
 Close-Client; Start-Client
 Require (-not [PlacementProbe]::IsIconic($window)) 'Restart reopened minimized'
 Require ([PlacementProbe]::IsZoomed($window)) 'Minimizing overwrote the prior maximized state'
 [PlacementProbe]::PostMessage($window,0x112,[IntPtr]0xF120,[IntPtr]::Zero) | Out-Null
 Wait-For { -not [PlacementProbe]::IsZoomed($window) } 'Native restore did not happen'
 Require (Same-Rect (Rect) $normal) "Normal restore bounds lost after maximized restart: $(Rect), expected $normal"
 Close-Client
 $saved.placement.position=@(-900000,-900000); $saved.placement.content_position=@(-900000,-900000); $saved.placement.restore=$null
 $saved | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $filename
 Start-Client; $recovered=Rect
 Require ($recovered[0] -gt -100000 -and $recovered[1] -gt -100000) 'Off-screen saved position was not recovered'
 Close-Client
 Set-Content -LiteralPath $filename -Value 'corrupt'
 Start-Client; Require ((Rect)[2] -ge 1080) 'Corrupt placement did not fall back to a usable window'; Close-Client
 Write-Output 'PASS: normal bounds, independent detached restore, maximized restart, minimize safety, native restore bounds, off-screen recovery and corrupt-file fallback.'
} finally { if($null -ne $process -and -not $process.HasExited) { $process.Kill(); $process.WaitForExit() } }
'''
            (state / 'verify.ps1').write_text(script)
            subprocess.run([PS, '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', state_win + '\\verify.ps1',
                            '-Executable', local + '\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Placement-Verify.exe', '-State', state_win, '-Port', str(server.server_port)], check=True, timeout=180)
            assert not fixture.state['submits'], 'Placement verification must not send agent prompts'
    finally:
        server.shutdown(); server.server_close()

if __name__ == '__main__':
    main()
