param([string]$Nonce)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Dpi {
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
}
'@
[void][Dpi]::SetThreadDpiAwarenessContext([IntPtr](-4))
$form = New-Object System.Windows.Forms.Form
$form.Text = "ThreadDeck fixture $Nonce"
$form.FormBorderStyle = 'None'
$form.StartPosition = 'Manual'
$form.AutoScaleMode = 'None'
$form.Location = [Drawing.Point]::new(40,80)
$form.ClientSize = [Drawing.Size]::new(640,360)
$form.BackColor = [Drawing.Color]::FromArgb(22,22,32)
$label = New-Object System.Windows.Forms.Label
$label.Dock = 'Fill'
$label.Font = [Drawing.Font]::new('Consolas',18)
$label.ForeColor = [Drawing.Color]::White
$label.TextAlign = 'MiddleCenter'
$form.Controls.Add($label)
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 40
$clock = [Diagnostics.Stopwatch]::StartNew()
$timer.Add_Tick({
    $ms = $clock.ElapsedMilliseconds
    if ($ms -ge 12500) { $form.Close(); return }
    $label.Text = "ThreadDeck  /  capture test`n`n$ms ms"
    $label.ForeColor = if ($ms -lt 3000) { [Drawing.Color]::Pink } else { [Drawing.Color]::LightGreen }
})
$form.Add_Shown({
    [Console]::WriteLine($PID)
    $timer.Start()
})
try { [Windows.Forms.Application]::Run($form) }
finally { $timer.Dispose(); $form.Dispose() }
