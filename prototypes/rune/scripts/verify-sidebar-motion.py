#!/usr/bin/env python3
"""Capture native GPU sidebar motion against offline stress data. No backend calls."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
base = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
exe = base / 'ThreadDeck-Rune-Motion-Verify.exe'
shutil.copy2(ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', exe)
try:
    with tempfile.TemporaryDirectory(prefix='motion-verify-', dir=base) as temp:
        folder = Path(temp)
        win = subprocess.check_output(['wslpath', '-w', temp], text=True).strip()
        shutil.copy2(ROOT / 'scripts/sidebar-motion-interaction.json', folder / 'input.json')
        command = f"""$ErrorActionPreference='Stop'; $env:LOCALAPPDATA='{win}'; $env:THREADDECK_RUNE_GPU_REPORT='{win}\\gpu.json';
$p=Start-Process -FilePath '{local}\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Motion-Verify.exe' -WorkingDirectory '{local}\\ThreadDeckRunePrototype' -ArgumentList @('--stress','--require-hardware','--fps','60','--frames','150','--out','{win}\\frames','--script','{win}\\input.json','--tree','{win}\\tree.json','--scale','1') -RedirectStandardError '{win}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
        result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=90)
        assert result.returncode == 0, (result.stdout, result.stderr, (folder / 'stderr.log').read_text())
        gpu = json.loads((folder / 'gpu.json').read_text())
        assert gpu['hardware'] and gpu['backend'] == 'Dx12'
        nodes, stack = [], [json.loads((folder / 'tree.json').read_text())]
        while stack:
            value = stack.pop()
            if isinstance(value, dict):
                nodes.append(value)
                stack.extend(value.values())
            elif isinstance(value, list):
                stack.extend(value)
        slot = next(n['rect'] for n in nodes if n.get('key') == 'sidebar-slot' and 'rect' in n)
        assert abs(slot[2] - 442) < .1, slot
        frames = sorted((folder / 'frames').glob('*.png'))
        assert len(frames) == 150, len(frames)
        # Reindex independently of Rune's frame filename convention.
        concat = folder / 'frames.txt'
        concat.write_text(''.join(f"file '{frame.as_posix()}'\nduration {1 / 60}\n" for frame in frames))
        ffmpeg = Path(os.environ.get('FFMPEG') or shutil.which('ffmpeg') or ROOT.parents[1] / 'node_modules/ffmpeg-static/ffmpeg')
        if ffmpeg.exists():
            subprocess.run([str(ffmpeg), '-hide_banner', '-loglevel', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', str(concat),
                            '-vf', 'scale=960:-2', '-r', '60', '-c:v', 'libx264', '-crf', '20', '-pix_fmt', 'yuv420p', '-movflags', '+faststart',
                            str(base / 'sidebar-motion.mp4')], check=True, timeout=60)
            print('Motion preview:', base / 'sidebar-motion.mp4')
        shutil.copy2(folder / 'stderr.log', base / 'sidebar-motion-benchmark.log')
        print((folder / 'stderr.log').read_text().strip())
        print('PASS: 150 native D3D12 frames; rapid reversal, close and reopen finish at the correct width.')
        print('Offline 1,000-message workload only. Existing apps and drafts untouched.')
finally:
    exe.unlink(missing_ok=True)
