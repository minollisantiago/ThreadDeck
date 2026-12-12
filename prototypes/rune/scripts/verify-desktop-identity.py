#!/usr/bin/env python3
"""Native Shell identity tests, with no app windows, services or agent requests."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'

def main():
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    directory = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    executable = directory / 'ThreadDeck-Rune-Identity-Verify.exe'
    shutil.copy2(ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', executable)
    with tempfile.TemporaryDirectory(prefix='identity-verify-', dir=directory) as temp:
        state = Path(temp); win = subprocess.check_output(['wslpath', '-w', temp], text=True).strip()
        script = r'''
param([string]$Executable,[string]$Directory)
$ErrorActionPreference='Stop'; $env:LOCALAPPDATA=$Directory
function Run-Identity([string[]]$arguments) {
 $quoted=@($arguments | ForEach-Object { '"'+$_+'"' })
 $process=Start-Process -FilePath $Executable -ArgumentList $quoted -Wait -PassThru -RedirectStandardOutput (Join-Path $Directory 'stdout.log') -RedirectStandardError (Join-Path $Directory 'stderr.log')
 return $process.ExitCode
}
if((Run-Identity @('--taskbar-self-test')) -ne 0) { throw "Native process identity failed: $(Get-Content -Raw (Join-Path $Directory 'stderr.log'))" }
$shell=New-Object -ComObject WScript.Shell
$explorer=New-Object -ComObject Shell.Application
function Link([string]$name,[string]$description,[string]$target) {
 $path=Join-Path $Directory $name; $shortcut=$shell.CreateShortcut($path)
 $shortcut.TargetPath=$target; $shortcut.Arguments='--require-hardware'; $shortcut.Description=$description; $shortcut.WorkingDirectory=$Directory; $shortcut.Save(); return $path
}
function Identity([string]$name) { return $explorer.Namespace($Directory).ParseName($name).ExtendedProperty('System.AppUserModel.ID') }
function Refused([string[]]$arguments) { return (Run-Identity $arguments) -ne 0 }
$managed=Link 'ThreadDeck Rust.lnk' 'ThreadDeck Rust client - native GPU' $Executable
if((Run-Identity @("--set-shortcut-identity=$managed")) -ne 0) { throw "Managed shortcut identity update failed: $(Get-Content -Raw (Join-Path $Directory 'stderr.log'))" }
if((Identity 'ThreadDeck Rust.lnk') -ne 'ThreadDeck.Rust') { throw 'Windows Shell did not read the persisted shortcut AppUserModelID' }
$check=$shell.CreateShortcut($managed)
if($check.TargetPath -ne $Executable -or $check.Arguments -ne '--require-hardware' -or $check.WorkingDirectory -ne $Directory) { throw 'Identity update changed shortcut launch semantics' }
$unmanaged=Link 'Unmanaged.lnk' 'User-owned shortcut' $Executable
if(-not (Refused @("--set-shortcut-identity=$unmanaged")) -or (Identity 'Unmanaged.lnk')) { throw 'Unmanaged shortcut was modified' }
$other=Link 'Other-target.lnk' 'ThreadDeck Rust client - native GPU' "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
if(-not (Refused @("--set-shortcut-identity=$other")) -or (Identity 'Other-target.lnk')) { throw 'Foreign-target shortcut was modified' }
if(-not (Refused @("--set-shortcut-identity=$managed",'--launch-services=do-not-run.json'))) { throw 'Shortcut mode accepted service-startup arguments' }
Write-Output 'PASS: native process identity, persisted managed-link identity, unchanged launch arguments, unmanaged/foreign-target refusal and startup-argument rejection.'
'''
        (state / 'verify.ps1').write_text(script)
        subprocess.run([PS, '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', win + '\\verify.ps1',
                        '-Executable', local + '\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Identity-Verify.exe', '-Directory', win], check=True, timeout=90)

if __name__ == '__main__':
    main()
