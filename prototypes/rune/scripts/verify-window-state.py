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
    try:
        with tempfile.TemporaryDirectory(prefix='placement-verify-', dir=directory) as temp:
            state = Path(temp); state_win = subprocess.check_output(['wslpath', '-w', temp], text=True).strip()
            shutil.copy2(ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', state / 'ThreadDeck-Rune-Placement-Verify.exe')
            shutil.copy2(directory / 'libunwind.dll', state)
            script = r'''
param([string]$Executable,[string]$State,[string]$Port)
$ErrorActionPreference='Stop'; $env:LOCALAPPDATA=$State; $env:THREADDECK_RUNE_PORT=$Port
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;
using System.Text;
public static class PlacementProbe {
 [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
 [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w,out RECT rect);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w,out RECT rect);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr w,IntPtr after,int x,int y,int width,int height,uint flags);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,uint m,IntPtr a,IntPtr b);
 [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr w);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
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
function Placement {
 # Rune saves the frame position and client size, excluding the invisible
 # resize margins Windows includes in GetWindowRect.
 $frame=Rect; $r=New-Object PlacementProbe+RECT
 Require ([PlacementProbe]::GetClientRect($script:window,[ref]$r)) 'Cannot query client rectangle'
 return @($frame[0],$frame[1],$r.Right,$r.Bottom)
}
function Same-Rect($a,$b) { for($i=0;$i -lt 4;$i++) { if([Math]::Abs($a[$i]-$b[$i]) -gt 3) { return $false } }; return $true }
function Children { return @([PlacementProbe]::Windows($script:process.Id) | Where-Object { $_ -ne $script:window -and [PlacementProbe]::Title($_).StartsWith('Native composer fixture') }) }
function Button($prefix) {
 $buttons=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,(New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Button)))
 return @($buttons | Where-Object { ([string]$_.Current.Name).StartsWith($prefix) })[0]
}
function Invoke-Button($prefix) {
 Wait-For { $null -ne (Button $prefix) } "Button unavailable: $prefix"
 $button=Button $prefix
 $patterns=$button.GetSupportedPatterns()
 if ($patterns -contains [System.Windows.Automation.InvokePattern]::Pattern) { $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
 elseif ($patterns -contains [System.Windows.Automation.TogglePattern]::Pattern) { $button.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle() }
 elseif ($patterns -contains [System.Windows.Automation.ExpandCollapsePattern]::Pattern) { $button.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand() }
 else { throw "Cannot activate $prefix via $($patterns.ProgrammaticName)" }
}
$process=$null; $filename=Join-Path $State 'ThreadDeckRunePrototype\window-placements\main.json'
function Check-Initial {
 $r=Placement; $area=[System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
 $expected=[Math]::Min([double]$area.Width,430*[PlacementProbe]::GetDpiForWindow($window)/96.0)
 Write-Output "First-launch bounds: $r; expected width $expected, height $($area.Height)"
 Require (Same-Rect $r @($area.Left,$area.Top,$expected,$area.Height)) 'First launch did not match the Electron work-area bounds'
}
try {
 Start-Client
 Check-Initial
 Require ([PlacementProbe]::SetWindowPos($window,[IntPtr]::Zero,80,90,1260,780,0x14)) 'Could not move verification window'
 Wait-For { (Test-Path -LiteralPath $filename) -and ((Get-Content -Raw -LiteralPath $filename | ConvertFrom-Json).placement.position[0] -eq 80) } 'Normal placement was not saved'
 $normal=Rect; $saved=Get-Content -Raw -LiteralPath $filename | ConvertFrom-Json
 Close-Client; Start-Client
 Require (Same-Rect (Rect) $normal) "Normal placement did not restore: $(Rect), expected $normal"
 $root=[System.Windows.Automation.AutomationElement]::FromHandle($window)
 # The 1260px fixture is below the pinned-sidebar breakpoint.
 if ($null -eq (Button 'Open conversation Native composer fixture')) {
  if ($null -ne (Button 'Open workspace navigation')) { Invoke-Button 'Open workspace navigation'; Invoke-Button 'Thread browser' }
  else { Invoke-Button 'Toggle session sidebar' }
 }
 Invoke-Button 'Open conversation Native composer fixture'
 $detach='Open thread in a separate window'
 Wait-For { $null -ne (Button $detach) } 'Detached-window action did not appear'
 # Resize the actual HWND through representative Snap-sized zones without
 # injecting global shortcuts or changing desktop Snap preferences.
 $work=[System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
 foreach ($divisor in @(2,3,4)) {
  $width=[int]($work.Width/$divisor)
  if ($width -lt 430*[PlacementProbe]::GetDpiForWindow($window)/96.0) { continue }
  Require ([PlacementProbe]::SetWindowPos($window,[IntPtr]::Zero,$work.Left,$work.Top,$width,$work.Height,0x14)) 'Resize failed'
  Wait-For { [Math]::Abs((Rect)[2]-$width) -le 3 } "Window refused width $width"
  $target=if ($width*96/[PlacementProbe]::GetDpiForWindow($window) -le 760) { 'Open workspace navigation' } else { 'Toggle session sidebar' }
  Wait-For { $null -ne (Button $target) } "Missing navigation at width $width"
  Wait-For { $null -ne (Button 'Send') } "Composer action lost at width $width"
 }
 Require ([PlacementProbe]::SetWindowPos($window,[IntPtr]::Zero,$normal[0],$normal[1],$normal[2],$normal[3],0x14)) 'Could not restore normal width'
 Wait-For { $null -ne (Button 'Toggle session sidebar') } 'Desktop rail missing after restore'
 Invoke-Button $detach
 Wait-For { @(Children).Count -eq 1 } 'Detached window did not open'
 $child=@(Children)[0]
 Start-Sleep -Seconds 2
 $displays=@([System.Windows.Forms.Screen]::AllScreens)
 $area=($displays | Sort-Object Primary | Select-Object -First 1).WorkingArea
 $left=$area.Left+60; $top=$area.Top+60
 Require ([PlacementProbe]::SetWindowPos($child,[IntPtr]::Zero,$left,$top,960,760,0x14)) 'Could not move detached window'
 $childFile=Join-Path $State 'ThreadDeckRunePrototype\window-placements\thread-1580548865910898688.json'
 Wait-For { (Test-Path -LiteralPath $childFile) -and ((Get-Content -Raw -LiteralPath $childFile | ConvertFrom-Json).placement.position[0] -eq $left) } 'Detached placement did not get its own key'
 Write-Output "Windows placement: $($displays.Count) display(s), main DPI $([PlacementProbe]::GetDpiForWindow($window)), detached DPI $([PlacementProbe]::GetDpiForWindow($child))"
 # Address the fixture's editor directly. Never send global keystrokes.
 $childRoot=[System.Windows.Automation.AutomationElement]::FromHandle($child)
 $editorName='Write a prompt · Ctrl+Enter sends · Ctrl+Shift+Enter queues'
 $promptCondition=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,$editorName)
 function Prompt { $childRoot.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$promptCondition) }
 Wait-For { $null -ne (Prompt) } 'Detached editor did not appear'
 (Prompt).SetFocus()
 Wait-For { (Prompt).Current.HasKeyboardFocus } 'Detached editor could not take keyboard focus'
 # Work through UI Automation on the disposable draft, never the system clipboard.
 function EditorText { (Prompt).GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern) }
 $sample='café 日本 🦉'
 $value=(Prompt).GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
 Require (-not $value.Current.IsReadOnly) 'Prompt was exposed as read-only'
 $value.SetValue($sample)
 Wait-For { $value.Current.Value -ceq $sample } 'Accessible Unicode value differed from the draft'
 Wait-For { (Prompt).GetCurrentPropertyValue([System.Windows.Automation.AutomationElement]::IsTextPatternAvailableProperty) } 'No UI Automation TextPattern on the populated draft'
 Require ((EditorText).DocumentRange.GetText(-1) -ceq $sample) 'Accessible Unicode text differed from the draft'
 $range=(EditorText).DocumentRange
 $charUnit=[System.Windows.Automation.Text.TextUnit]::Character
 $start=[System.Windows.Automation.Text.TextPatternRangeEndpoint]::Start
 $end=[System.Windows.Automation.Text.TextPatternRangeEndpoint]::End
 $range.MoveEndpointByUnit($start,$charUnit,5) | Out-Null
 $range.MoveEndpointByRange($end,$range,$start)
 $range.MoveEndpointByUnit($end,$charUnit,2) | Out-Null
 Require ($range.GetText(-1) -ceq '日本') 'Unicode range boundaries were incorrect'
 $range.Select()
 Wait-For { (EditorText).GetSelection()[0].GetText(-1) -ceq '日本' } 'Could not select Unicode text through UI Automation'
 [PlacementProbe]::PostMessage($child,0x112,[IntPtr]0xF020,[IntPtr]::Zero) | Out-Null
 Wait-For { [PlacementProbe]::IsIconic($child) } 'Detached minimize failed'
 Invoke-Button $detach
 Wait-For { -not [PlacementProbe]::IsIconic($child) } 'Reopening did not unminimize the existing thread'
 Require (@(Children).Count -eq 1 -and @(Children)[0] -eq $child) 'Reopening duplicated the thread window'
 Wait-For { [PlacementProbe]::GetForegroundWindow() -eq $child -and (Prompt).Current.HasKeyboardFocus } 'Reopened conversation lost foreground or prompt focus'
 Require ((EditorText).GetSelection()[0].GetText(-1) -ceq '日本') 'Reopening changed the draft selection'
 $value.SetValue('')
 Wait-For { $value.Current.Value -eq '' } 'Could not clear fixture draft'
 Write-Output 'PASS: UI Automation exposed writable Unicode text and preserved selection through minimize/restore.'
 Write-Output 'PASS: restored the same detached HWND with keyboard focus still on its editor.'
 [PlacementProbe]::PostMessage($child,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
 Wait-For { -not [PlacementProbe]::IsWindow($child) } 'Detached close did not complete'
 Invoke-Button $detach
 Wait-For { @(Children).Count -eq 1 } 'Detached window did not reopen'
 $child=@(Children)[0]
 Start-Sleep -Seconds 2; $childRect=New-Object PlacementProbe+RECT
 Require ([PlacementProbe]::GetWindowRect($child,[ref]$childRect)) 'Cannot query detached rectangle'
 Require ([Math]::Abs($childRect.Left-$left) -le 3 -and [Math]::Abs($childRect.Top-$top) -le 3) "Detached placement was not restored: actual $($childRect.Left),$($childRect.Top); saved $(Get-Content -Raw -LiteralPath $childFile)"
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
 # Simulate a placement saved at double the current DPI. Only the saved
 # fixture changes; the operator's OS display settings are never touched.
 $scaled=$saved | ConvertTo-Json -Depth 8 | ConvertFrom-Json
 $scaled.placement.scale *= 2
 $scaled.placement.position=@(80,100); $scaled.placement.content_position=@(80,100)
 $scaled.placement.content_size=@(1280,960); $scaled.placement.restore=$null
 $scaled | ConvertTo-Json -Depth 8 | Set-Content -Encoding ASCII -LiteralPath $filename
 Start-Client
 Require (Same-Rect (Placement) @(40,50,640,480)) "Scaled placement did not restore: $(Placement)"
 Close-Client
 $saved.placement.position=@(-900000,-900000); $saved.placement.content_position=@(-900000,-900000); $saved.placement.restore=$null
 $saved | ConvertTo-Json -Depth 8 | Set-Content -Encoding ASCII -LiteralPath $filename
 Start-Client; $recovered=Rect
 Require ($recovered[0] -gt -100000 -and $recovered[1] -gt -100000) 'Off-screen saved position was not recovered'
 Close-Client
 Set-Content -LiteralPath $filename -Value 'corrupt'
 Start-Client; Check-Initial; Close-Client
 Write-Output 'PASS: first launch, Snap-sized resizes, detached reuse and restore, maximized restart, minimize safety, scale change, off-screen recovery and corrupt-file fallback.'
} finally { if($null -ne $process -and -not $process.HasExited) { $process.Kill(); $process.WaitForExit() } }
'''
            (state / 'verify.ps1').write_text(script, encoding='utf-8-sig')
            subprocess.run([PS, '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', state_win + '\\verify.ps1',
                            '-Executable', state_win + '\\ThreadDeck-Rune-Placement-Verify.exe', '-State', state_win, '-Port', str(server.server_port)], check=True, timeout=180)
            assert not fixture.state['submits'], 'Placement verification must not send agent prompts'
    finally:
        server.shutdown(); server.server_close()

if __name__ == '__main__':
    main()
