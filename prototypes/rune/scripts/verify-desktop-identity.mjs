import { pathToFileURL } from 'node:url'
import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'

export const ROOT = path.resolve(import.meta.dirname, '..')
export const PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
export async function main() {
  var local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
  var directory = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
  var executable = path.join(directory, 'ThreadDeck-Rune-Identity-Verify.exe')
  v.copy(path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'), executable)
  var temp = fs.mkdtempSync(path.join(directory, 'identity-verify-'))
  try {
    var state = temp
    var win = v.output(['wslpath', '-w', temp]).trim()
    var script =
      "\nparam([string]$Executable,[string]$Directory)\n$ErrorActionPreference='Stop'; $env:LOCALAPPDATA=$Directory\nfunction Run-Identity([string[]]$arguments) {\n $quoted=@($arguments | ForEach-Object { '\"'+$_+'\"' })\n $process=Start-Process -FilePath $Executable -ArgumentList $quoted -Wait -PassThru -RedirectStandardOutput (Join-Path $Directory 'stdout.log') -RedirectStandardError (Join-Path $Directory 'stderr.log')\n return $process.ExitCode\n}\nif((Run-Identity @('--taskbar-self-test')) -ne 0) { throw \"Native process identity failed: $(Get-Content -Raw (Join-Path $Directory 'stderr.log'))\" }\n$shell=New-Object -ComObject WScript.Shell\n$explorer=New-Object -ComObject Shell.Application\nfunction Link([string]$name,[string]$description,[string]$target) {\n $path=Join-Path $Directory $name; $shortcut=$shell.CreateShortcut($path)\n $shortcut.TargetPath=$target; $shortcut.Arguments='--require-hardware'; $shortcut.Description=$description; $shortcut.WorkingDirectory=$Directory; $shortcut.Save(); return $path\n}\nfunction Identity([string]$name) { return $explorer.Namespace($Directory).ParseName($name).ExtendedProperty('System.AppUserModel.ID') }\nfunction Refused([string[]]$arguments) { return (Run-Identity $arguments) -ne 0 }\n$managed=Link 'ThreadDeck Rust.lnk' 'ThreadDeck Rust client - native GPU' $Executable\nif((Run-Identity @(\"--set-shortcut-identity=$managed\")) -ne 0) { throw \"Managed shortcut identity update failed: $(Get-Content -Raw (Join-Path $Directory 'stderr.log'))\" }\nif((Identity 'ThreadDeck Rust.lnk') -ne 'ThreadDeck.Rust') { throw 'Windows Shell did not read the persisted shortcut AppUserModelID' }\n$check=$shell.CreateShortcut($managed)\nif($check.TargetPath -ne $Executable -or $check.Arguments -ne '--require-hardware' -or $check.WorkingDirectory -ne $Directory) { throw 'Identity update changed shortcut launch semantics' }\n$unmanaged=Link 'Unmanaged.lnk' 'User-owned shortcut' $Executable\nif(-not (Refused @(\"--set-shortcut-identity=$unmanaged\")) -or (Identity 'Unmanaged.lnk')) { throw 'Unmanaged shortcut was modified' }\n$other=Link 'Other-target.lnk' 'ThreadDeck Rust client - native GPU' \"$env:WINDIR\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\"\nif(-not (Refused @(\"--set-shortcut-identity=$other\")) -or (Identity 'Other-target.lnk')) { throw 'Foreign-target shortcut was modified' }\nif(-not (Refused @(\"--set-shortcut-identity=$managed\",'--launch-services=do-not-run.json'))) { throw 'Shortcut mode accepted service-startup arguments' }\nWrite-Output 'PASS: native process identity, persisted managed-link identity, unchanged launch arguments, unmanaged/foreign-target refusal and startup-argument rejection.'\n"
    fs.writeFileSync(path.join(state, 'verify.ps1'), script, 'utf8')
    await v.run(
      [
        PS,
        '-NoProfile',
        '-NonInteractive',
        '-ExecutionPolicy',
        'Bypass',
        '-File',
        win + '\\verify.ps1',
        '-Executable',
        local + '\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Identity-Verify.exe',
        '-Directory',
        win,
      ],
      { check: true, timeout: 90 },
    )
  } finally {
    fs.rmSync(temp, { recursive: true, force: true })
  }
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) await main()
