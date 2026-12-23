param([int]$Port)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class PreviewWindow {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, int m, int w, int l);
    [DllImport("user32.dll")] public static extern int MapVirtualKey(int code, int map);
    [DllImport("user32.dll")] public static extern int GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int w, int height, int flags);
    [DllImport("user32.dll")] public static extern bool IsChild(IntPtr parent, IntPtr child);
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint id, ref Gui info);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, IntPtr pid);
    [StructLayout(LayoutKind.Sequential)] struct Gui {
        public int size,flags; public IntPtr active,focus,capture,menu,move,caret; public int l,t,r,b;
    }
    public static IntPtr Focus(IntPtr h) {
        var info = new Gui { size = Marshal.SizeOf(typeof(Gui)) };
        return GetGUIThreadInfo(GetWindowThreadProcessId(h,IntPtr.Zero),ref info) ? info.focus : IntPtr.Zero;
    }
}
'@
function Wait-Step($name) {
    $deadline = (Get-Date).AddSeconds(15)
    while (!(Test-Path (Join-Path $PSScriptRoot $name))) {
        if ($p.HasExited -or (Get-Date) -gt $deadline) { throw "Timeout: $name (exited=$($p.HasExited))" }
        Start-Sleep -Milliseconds 100
    }
}
function Key($vk,$target=$hwnd) {
    $scan = [PreviewWindow]::MapVirtualKey($vk,0) -shl 16
    [void][PreviewWindow]::PostMessage($target,256,$vk,($scan -bor 1))
    [void][PreviewWindow]::PostMessage($target,257,$vk,($scan -bor 0xc0000001))
    Start-Sleep -Milliseconds 90
}
$info = [Diagnostics.ProcessStartInfo]::new((Join-Path $PSScriptRoot 'threaddeck-app-preview.exe'))
$info.UseShellExecute = $false
$info.RedirectStandardInput = $true
$info.WorkingDirectory = $PSScriptRoot
$info.EnvironmentVariables['LOCALAPPDATA'] = $PSScriptRoot
$p = [Diagnostics.Process]::Start($info)
try {
    $config = [Text.Encoding]::UTF8.GetBytes('{"dashboard_port":4444,"theme":{"mode":"dark","palette":"pink","dark":"original","light":"original"}}')
    $pipe = $p.StandardInput.BaseStream
    $pipe.Write([BitConverter]::GetBytes([long]$config.Length),0,8)
    $pipe.Write($config,0,$config.Length)
    $pipe.Flush()
    for ($i=0; $i -lt 100 -and !$p.MainWindowTitle; $i++) { Start-Sleep -Milliseconds 100; $p.Refresh() }
    $hwnd = $p.MainWindowHandle
    if ($hwnd -eq [IntPtr]::Zero) { throw 'No preview window' }
    Start-Sleep -Milliseconds 800
    $ui = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
    function Find-Control($name) {
        $match = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty,$name)
        $ui.FindFirst([Windows.Automation.TreeScope]::Descendants,$match)
    }
    Write-Output "Title: $($p.MainWindowTitle), dpi $([PreviewWindow]::GetDpiForWindow($hwnd))"
    function Click-Control($name) {
        $box = (Find-Control $name).Current.BoundingRectangle
        if (!$box.Width) {throw "Control missing: $name"}
        $x = $box.Left + $box.Width/2 - $ui.Current.BoundingRectangle.Left
        $y = $box.Top + $box.Height/2 - $ui.Current.BoundingRectangle.Top
        $point = ([int]$y -shl 16) + [int]$x
        foreach($msg in 512,513,514) { [void][PreviewWindow]::PostMessage($hwnd,$msg,[int]($msg -eq 513),$point); Start-Sleep -Milliseconds 80 }
    }
    Click-Control preview-url
    foreach ($digit in $Port.ToString().ToCharArray()) { Key ([int]$digit) }
    Key 13
    Wait-Step hot
    Write-Output 'PASS: WebView2 loaded the fixture and Vite updated the same document.'
    $history = Join-Path $PSScriptRoot 'ThreadDeckRunePrototype/app-preview-history.json'
    if ((Get-Content -Raw $history | ConvertFrom-Json).entries[0].url -ne "http://127.0.0.1:$Port/") { throw 'History mismatch' }
    Write-Output 'PASS: correct preview address in isolated history.'
    Click-Control preview-phone
    Wait-Step phone
    Write-Output 'PASS: the same live document resized to 390 CSS pixels.'
    Key 117 # F6
    Wait-Step focused
    $app = [PreviewWindow]::Focus($hwnd)
    if (![PreviewWindow]::IsChild($hwnd,$app)) { throw 'Missing embedded app focus' }
    Key 117 $app
    Start-Sleep -Milliseconds 400
    if ([PreviewWindow]::Focus($hwnd) -ne $hwnd -or !(Find-Control preview-history-list)) {throw 'F6 did not return to address history'}
    Write-Output 'PASS: F6 moves between the preview input and the native toolbar.'
    Key 40 # Down
    Key 13 # Fill, do not connect
    if ((Find-Control preview-history-list) -or (Test-Path (Join-Path $PSScriptRoot 'reloaded'))) {throw 'History selection must only fill the field'}
    Write-Output 'STOP'
    Wait-Step stopped
    Key 116 # F5
    $deadline = (Get-Date).AddSeconds(15)
    do {
        Start-Sleep -Milliseconds 200
        $failure = (Find-Control preview-status).Current.Name
        if ((Get-Date) -gt $deadline) {throw "No load failure: $failure"}
    } until ($failure -like 'Load failed:*')
    Write-Output 'START'
    Wait-Step started
    # WSL's Windows loopback forwarder may lag behind Vite.listen().
    $deadline = (Get-Date).AddSeconds(10)
    do {
        try { $ready = (Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:$Port/" -TimeoutSec 2).StatusCode -eq 200 }
        catch { $ready = $false; Start-Sleep -Milliseconds 200 }
    } until ($ready -or (Get-Date) -gt $deadline)
    if (!$ready) {throw 'Windows could not reach restarted fixture'}
    if (Test-Path (Join-Path $PSScriptRoot 'reloaded')) {throw 'Unexpected automatic retry'}
    Click-Control preview-reload
    Wait-Step reloaded
    Write-Output 'PASS: stopped server reported a load failure; explicit Reload recovered after restarting Vite.'
    $scale = [PreviewWindow]::GetDpiForWindow($hwnd) / 96
    [void][PreviewWindow]::SetWindowPos($hwnd,[IntPtr]::Zero,0,0,[int](600*$scale),[int](550*$scale),22)
    Start-Sleep -Milliseconds 600
    Click-Control preview-phone
    Wait-Step resized
    Write-Output 'PASS: leaving phone mode restores the resized desktop viewport.'
    Key 123 # F12
    $deadline = (Get-Date).AddSeconds(10)
    do {
        Start-Sleep -Milliseconds 300
        $tools = Get-Process msedgewebview2 -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like "*127.0.0.1:$Port*" -and $_.StartTime -ge $p.StartTime } | Select-Object -First 1
        if ((Get-Date) -gt $deadline) {throw 'No detached DevTools window for this fixture'}
    } until ($tools)
    if (!$tools.CloseMainWindow()) {throw 'DevTools refused to close'}
    Start-Sleep -Milliseconds 700
    $tools.Refresh()
    if ($p.HasExited -or (!$tools.HasExited -and $tools.MainWindowHandle -ne [IntPtr]::Zero)) {throw 'DevTools did not close independently'}
    Write-Output 'PASS: F12 opened detached DevTools for this app; closing them left the preview running.'
    Write-Output 'NAVIGATE'
    $deadline = (Get-Date).AddSeconds(10)
    do {
        Start-Sleep -Milliseconds 200
        $match = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty,'Navigation outside the selected app origin was blocked. Enter another local URL to switch apps.')
        $blocked = $ui.FindFirst([Windows.Automation.TreeScope]::Descendants,$match)
        if ((Get-Date) -gt $deadline) {throw 'No blocked navigation feedback'}
    } until ($blocked)
    if ((Find-Control RootWebArea).Current.Name -ne 'Details page') {throw 'Blocked navigation replaced the local page'}
    if ((Get-Content -Raw $history) -match 'private=discard|#fragment|/outside') {throw 'Private or blocked address saved'}
    Write-Output 'PASS: same-origin navigation succeeded; leaving the app was blocked with the page intact.'
} finally {
    $p.StandardInput.Close()
    if (!$p.WaitForExit(7000)) { $p.Kill(); throw 'Preview did not exit on parent close' }
}
