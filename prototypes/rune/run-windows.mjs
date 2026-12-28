import { execFileSync } from 'node:child_process'
import { mkdir, copyFile, readdir, readFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { homedir } from 'node:os'

const root = path.dirname(fileURLToPath(import.meta.url))
const powershell = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
const run = (command, args) => execFileSync(command, args, { encoding: 'utf8' }).trim()
const quote = value => `'${value.replaceAll("'", "''")}'`
if (process.platform !== 'linux' || !process.env.WSL_DISTRO_NAME) throw new Error('Run this launcher from WSL.')
const options = process.argv.slice(2)
if (options.some(arg => !['--demo', '--replay', '--stress', '--ui-preview'].includes(arg))) throw new Error('Supported launch options: --demo, --replay, --stress, --ui-preview')
const preview = options.includes('--ui-preview')
const args = options.filter(arg => arg !== '--ui-preview')
execFileSync('bash', [path.join(root, 'build-windows.sh')], { stdio: 'inherit' })
const local = run(powershell, ['-NoProfile', '-NonInteractive', '-Command', '[Environment]::GetFolderPath("LocalApplicationData")'])
const windowsDirectory = `${local}\\ThreadDeckRunePrototype`
const directory = run('wslpath', ['-u', windowsDirectory])
await mkdir(directory, { recursive: true })
const executable = preview ? 'ThreadDeck-Rune-UI.exe' : 'ThreadDeck-Rune-GPU.exe'
await copyFile(path.join(root, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'), path.join(directory, executable))
for (const file of ['stream-interaction.json', 'finder-interaction.json', 'history-interaction.json', 'virtual-history-interaction.json', 'sidebar-motion-interaction.json']) {
  await copyFile(path.join(root, 'scripts', file), path.join(directory, file))
}
const toolchain = path.join(process.env.XDG_CACHE_HOME || path.join(homedir(), '.cache'), 'threaddeck-rune', 'llvm-mingw-20261202-ucrt-ubuntu-22.04-x86_64')
const runtime = path.join(toolchain, 'x86_64-w64-mingw32/bin')
const runtimeFiles = new Map((await readdir(runtime)).map(file => [file.toLowerCase(), file]))
const pending = [path.join(directory, executable)]
for (const file of ['threaddeck-voice.exe', 'WebView2Loader.dll']) {
  const destination = path.join(directory, file)
  await copyFile(path.join(root, 'target/x86_64-pc-windows-gnu/preview', file), destination)
  pending.push(destination)
}
const copied = new Set()
while (pending.length) {
  const imports = run(path.join(toolchain, 'bin/llvm-readobj'), ['--coff-imports', pending.pop()])
  for (const [, name] of imports.matchAll(/Name: ([^\r\n]+\.dll)/gi)) {
    const file = runtimeFiles.get(name.trim().toLowerCase())
    if (!file || copied.has(file)) continue
    copied.add(file)
    const source = path.join(runtime, file), destination = path.join(directory, file)
    const identical = await readFile(destination).then(bytes => readFile(source).then(other => bytes.equals(other))).catch(() => false)
    if (!identical) await copyFile(source, destination)
    pending.push(path.join(runtime, file))
  }
}
execFileSync(process.execPath, [path.join(root, 'install-shortcut.mjs'), '--exe', executable], { stdio: 'inherit' })
const port = Number(process.env.THREADDECK_RUNE_PORT || 43127)
if (!Number.isInteger(port) || port < 1024 || port > 65535) throw new Error('Invalid backend port')
const report = preview ? 'ui-gpu-report.json' : 'gpu-report.json'
const command = `$ErrorActionPreference='Stop'; $env:THREADDECK_RUNE_PORT=${quote(String(port))}; $env:THREADDECK_RUNE_GPU_REPORT=${quote(`${windowsDirectory}\\${report}`)}; `
  + `$p=Start-Process -FilePath ${quote(`${windowsDirectory}\\${executable}`)} -WorkingDirectory ${quote(windowsDirectory)} -ArgumentList @('--require-hardware'${args.map(arg => `,${quote(arg)}`).join('')}) -PassThru; `
  + `$p.Id`
const pid = run(powershell, ['-NoProfile', '-NonInteractive', '-Command', command])
console.log(`ThreadDeck Rust client launched on the native Windows GPU (PID ${pid}).`)
console.log(`GPU report: ${windowsDirectory}\\${report}`)
console.log('The current Electron client and WSL backend were not restarted.')
