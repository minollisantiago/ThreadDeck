import * as v from './native-checks.mjs'
import * as fs from 'node:fs'
import * as path from 'node:path'

export const ROOT = path.resolve(import.meta.dirname, '..')
export const PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
export const local = v.output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA']).trim()
export const base = v.output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype']).trim()
export const exe = path.join(base, 'ThreadDeck-Rune-Motion-Verify.exe')
v.copy(path.join(ROOT, 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'), exe)
try {
  var temp = fs.mkdtempSync(path.join(base, 'motion-verify-'))
  try {
    var folder = temp
    var win = v.output(['wslpath', '-w', temp]).trim()
    v.copy(path.join(ROOT, 'scripts/sidebar-motion-interaction.json'), path.join(folder, 'input.json'))
    var command = `$ErrorActionPreference='Stop'; $env:LOCALAPPDATA='${win}'; $env:THREADDECK_RUNE_GPU_REPORT='${win}\\gpu.json';
$p=Start-Process -FilePath '${local}\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Motion-Verify.exe' -WorkingDirectory '${local}\\ThreadDeckRunePrototype' -ArgumentList @('--stress','--require-hardware','--fps','60','--frames','150','--out','${win}\\frames','--script','${win}\\input.json','--tree','${win}\\tree.json','--scale','1') -RedirectStandardError '${win}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode`
    var result = await v.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], {
      capture_output: true,
      text: true,
      timeout: 90,
    })
    v.check(result.returncode === 0, () => [
      result.stdout,
      result.stderr,
      fs.readFileSync(path.join(folder, 'stderr.log'), 'utf8'),
    ])
    var gpu = JSON.parse(fs.readFileSync(path.join(folder, 'gpu.json'), 'utf8'))
    v.check(v.present(gpu.hardware) && gpu.backend === 'Dx12')
    var [nodes, stack] = [[], [JSON.parse(fs.readFileSync(path.join(folder, 'tree.json'), 'utf8'))]]
    while (v.present(stack)) {
      var value = stack.pop()
      if (v.present(v.record(value))) {
        nodes.push(value)
        stack.push(...Object.values(value))
      } else {
        if (v.present(Array.isArray(value))) {
          stack.push(...value)
        }
      }
    }
    var slot = v.first(
      Array.from(nodes)
        .filter((n) => v.get(n, 'key') === 'sidebar-slot' && v.contains(n, 'rect'))
        .map((n) => n.rect),
    )
    v.check(Math.abs(slot[2] - 442) < 0.1, () => slot)
    var frames = fs.globSync(path.join(path.join(folder, 'frames'), '*.png')).sort()
    v.check(v.size(frames) === 150, () => v.size(frames))
    var concat = path.join(folder, 'frames.txt')
    fs.writeFileSync(
      concat,
      Array.from(
        Array.from(frames).map(
          (frame) => `file '${frame}'
duration ${1 / 60}
`,
        ),
      ).join(''),
      'utf8',
    )
    var ffmpeg =
      v.get(process.env, 'FFMPEG') ||
      v.which('ffmpeg') ||
      path.join(path.dirname(path.dirname(ROOT)), 'node_modules/ffmpeg-static/ffmpeg')
    if (v.present(fs.existsSync(ffmpeg))) {
      await v.run(
        [
          String(ffmpeg),
          '-hide_banner',
          '-loglevel',
          'error',
          '-y',
          '-f',
          'concat',
          '-safe',
          '0',
          '-i',
          String(concat),
          '-vf',
          'scale=960:-2',
          '-r',
          '60',
          '-c:v',
          'libx264',
          '-crf',
          '20',
          '-pix_fmt',
          'yuv420p',
          '-movflags',
          '+faststart',
          String(path.join(base, 'sidebar-motion.mp4')),
        ],
        { check: true, timeout: 60 },
      )
      console.log('Motion preview:', path.join(base, 'sidebar-motion.mp4'))
    }
    v.copy(path.join(folder, 'stderr.log'), path.join(base, 'sidebar-motion-benchmark.log'))
    console.log(fs.readFileSync(path.join(folder, 'stderr.log'), 'utf8').trim())
    console.log('PASS: 150 native D3D12 frames; rapid reversal, close and reopen finish at the correct width.')
    console.log('Offline 1,000-message workload only. Existing apps and drafts untouched.')
  } finally {
    fs.rmSync(temp, { recursive: true, force: true })
  }
} finally {
  fs.rmSync(exe, { force: true })
}
