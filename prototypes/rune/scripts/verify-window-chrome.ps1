param([Parameter(Mandatory=$true)][string]$Executable, [Parameter(Mandatory=$true)][string]$Report)
$ErrorActionPreference = 'Stop'
if ([IO.Path]::GetFileName($Executable) -ne 'ThreadDeck-Rune-Chrome-Verify.exe') { throw 'Use the isolated chrome verification executable only.' }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class ChromeProbe {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr w, ref POINT p);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
}
'@
function Require($condition, $message) { if (-not $condition) { throw $message } }
function Wait-For([scriptblock]$condition, [string]$message) {
  $end = [DateTime]::UtcNow.AddSeconds(10)
  do { if (& $condition) { return }; Start-Sleep -Milliseconds 100 } while ([DateTime]::UtcNow -lt $end)
  throw $message
}
function Hit([IntPtr]$window, [int]$x, [int]$y) {
  $point = New-Object ChromeProbe+POINT; $point.X=$x; $point.Y=$y
  Require ([ChromeProbe]::ClientToScreen($window,[ref]$point)) 'ClientToScreen failed'
  $packed = ([long]($point.Y -band 65535) -shl 16) -bor ($point.X -band 65535)
  return [ChromeProbe]::SendMessage($window,0x84,[IntPtr]::Zero,[IntPtr]$packed).ToInt32()
}
$process = $null
try {
  # Demo mode is fully offline: never launches services or sends real prompts.
  $process = Start-Process -FilePath $Executable -ArgumentList @('--demo','--require-hardware') -PassThru
  Wait-For { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } 'Native test window did not appear'
  $window = $process.MainWindowHandle
  Start-Sleep -Seconds 3
  $process.Refresh(); $window = $process.MainWindowHandle
  $rect = New-Object ChromeProbe+RECT
  Require ([ChromeProbe]::GetClientRect($window,[ref]$rect)) 'GetClientRect failed'
  $scale = [ChromeProbe]::GetDpiForWindow($window) / 96.0
  Write-Output ("Chrome probe HWND={0} title={1} client={2}x{3} scale={4} maxHit={5}" -f $window,$process.MainWindowTitle,$rect.Right,$rect.Bottom,$scale,(Hit $window ($rect.Right-[int](69*$scale)) ([int](19*$scale))))
  Require ((Hit $window ($rect.Right-[int](69*$scale)) ([int](19*$scale))) -eq 9) 'Maximize must be HTMAXBUTTON, not an ordinary client button'
  Require ((Hit $window ($rect.Right-[int](115*$scale)) ([int](19*$scale))) -eq 8) 'Minimize hit target mismatch'
  Require ((Hit $window ($rect.Right-[int](23*$scale)) ([int](19*$scale))) -eq 20) 'Close hit target mismatch'
  Require ((Hit $window ([int](300*$scale)) ([int](19*$scale))) -eq 2) 'Title strip is not native HTCAPTION'
  Require ((Hit $window ([int](300*$scale)) 1) -eq 12) 'Top native resize band was lost'

  $root = [System.Windows.Automation.AutomationElement]::FromHandle($window)
  $buttons = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty,[System.Windows.Automation.ControlType]::Button)))
  $maximize = @($buttons | Where-Object { $_.Current.Name -eq 'Maximize' })
  Require ($maximize.Count -ge 1) 'UI Automation did not expose named Maximize'
  $invoke = $maximize[0].GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
  $invoke.Invoke()
  Wait-For { [ChromeProbe]::IsZoomed($window) } 'UIA Maximize did not reach the OS'
  $restoreCondition = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,'Restore')
  Wait-For { $null -ne $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$restoreCondition) } 'Confirmed maximization did not update the accessible Restore label'
  $restore = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$restoreCondition)
  Require ($null -ne $restore) 'Confirmed maximization did not update the accessible Restore label'
  $restore.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
  Wait-For { -not [ChromeProbe]::IsZoomed($window) } 'UIA Restore did not reach the OS'
  [ChromeProbe]::SendMessage($window,0x112,[IntPtr]0xF020,[IntPtr]::Zero) | Out-Null
  Wait-For { [ChromeProbe]::IsIconic($window) } 'Native minimize was not preserved'
  [ChromeProbe]::SendMessage($window,0x112,[IntPtr]0xF120,[IntPtr]::Zero) | Out-Null
  Wait-For { -not [ChromeProbe]::IsIconic($window) } 'Native restore after minimize failed'
  # Post user-close, not terminate: exercise the production close-request path.
  [ChromeProbe]::PostMessage($window,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null
  Require ($process.WaitForExit(10000)) 'Guarded user-close did not finish in the offline fixture'
  @{ os=[Environment]::OSVersion.Version.ToString(); scale=$scale; captionHitTests=$true; nativeResizeBand=$true; uiaMaximizeRestore=$true; minimizeRestore=$true; userClose=$true;
     notVerified=@('Windows 11 Snap Layout hover','Aero Snap gesture','mixed-monitor DPI transition','Alt+Space interaction','screen-reader speech') } | ConvertTo-Json -Depth 3 | Set-Content -LiteralPath $Report
  Write-Output "PASS: native caption hit-testing, resize band, UIA maximize/restore, minimize/restore and user-close ($scale scale)."
} finally {
  if ($null -ne $process -and -not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
}
