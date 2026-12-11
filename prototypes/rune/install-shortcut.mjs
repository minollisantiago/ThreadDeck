// Current-user Windows shortcuts only. Does not launch apps or manage services.
import { execFileSync } from 'node:child_process'
import { copyFile, readFile, readdir, stat } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const root = path.dirname(fileURLToPath(import.meta.url))
const powershell = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
const run = (command, args) => execFileSync(command, args, { encoding: 'utf8' }).trim()
const quote = value => `'${value.replaceAll("'", "''")}'`
if (process.platform !== 'linux' || !process.env.WSL_DISTRO_NAME) throw new Error('Run this installer from WSL with Windows interop.')
const args = process.argv.slice(2)
if (args.length && (args.length !== 2 || args[0] !== '--exe')) throw new Error('Usage: node prototypes/rune/install-shortcut.mjs [--exe installed-filename.exe]')
const local = run(powershell, ['-NoProfile', '-NonInteractive', '-Command', '[Environment]::GetFolderPath("LocalApplicationData")'])
const windowsDirectory = `${local}\\ThreadDeckRunePrototype`
const directory = run('wslpath', ['-u', windowsDirectory])
const supported = /^ThreadDeck-Rune-(?:GPU|UI|(?:Style|Animated)-[a-f0-9]{8})\.exe$/
let executable = args[1]
if (!executable) {
  const candidates = await Promise.all((await readdir(directory)).filter(file => supported.test(file))
    .map(async name => ({ name, modified: (await stat(path.join(directory, name))).mtimeMs })))
  candidates.sort((a, b) => b.modified - a.modified || a.name.localeCompare(b.name))
  executable = candidates[0]?.name
}
if (!executable || !supported.test(executable)) throw new Error('No installed prototype found. Build/install the native client first.')
if (!(await stat(path.join(directory, executable))).isFile()) throw new Error('Prototype executable is unavailable.')
const icon = path.join(directory, 'ThreadDeck-Prototype.ico')
const sourceIcon = path.resolve(root, '../../electron/ThreadDeck.ico')
const sameIcon = await readFile(icon).then(bytes => readFile(sourceIcon).then(other => bytes.equals(other))).catch(() => false)
if (!sameIcon) await copyFile(sourceIcon, icon)
const command = `$ErrorActionPreference='Stop'; `
  + `$directory=${quote(windowsDirectory)}; $target=Join-Path $directory ${quote(executable)}; `
  + `$folders=@([Environment]::GetFolderPath('Desktop'),[Environment]::GetFolderPath('Programs')); `
  + `$shell=New-Object -ComObject WScript.Shell; $links=@(); `
  + `foreach($folder in $folders) { if(-not $folder) { throw 'Windows shortcut folder is unavailable' }; `
  + `$link=Join-Path $folder 'ThreadDeck Rune Prototype.lnk'; `
  + `if(Test-Path -LiteralPath $link) { $old=$shell.CreateShortcut($link); `
  + `if($old.Description -ne 'ThreadDeck Rune prototype - native GPU client') { throw "Refusing to overwrite an unmanaged shortcut: $link" } }; $links += $link }; `
  + `foreach($link in $links) { $shortcut=$shell.CreateShortcut($link); $shortcut.TargetPath=$target; `
  + `$shortcut.Arguments='--require-hardware'; $shortcut.WorkingDirectory=$directory; `
  + `$shortcut.Description='ThreadDeck Rune prototype - native GPU client'; `
  + `$shortcut.IconLocation=(Join-Path $directory 'ThreadDeck-Prototype.ico')+',0'; $shortcut.Save() }; `
  + `@($links | ForEach-Object { $check=$shell.CreateShortcut($_); `
  + `if($check.TargetPath -ne $target -or $check.Arguments -ne '--require-hardware' -or $check.WorkingDirectory -ne $directory) { throw "Shortcut verification failed: $_" }; `
  + `@{ shortcut=$_; target=$check.TargetPath; arguments=$check.Arguments } }) | ConvertTo-Json -Compress`
console.log(run(powershell, ['-NoProfile', '-NonInteractive', '-Command', command]))
console.log('Installed Desktop and Start menu shortcuts. No windows or services were started or stopped.')
