#!/usr/bin/env python3
"""Real Windows codecs and media controls; disposable verification host only."""
import pathlib
import shutil
import subprocess
import tempfile
from importlib.machinery import SourceFileLoader

ROOT = pathlib.Path(__file__).resolve().parent.parent
helper = SourceFileLoader('html_verify', str(ROOT / 'scripts/verify-html.py')).load_module()


def main():
    node = helper.powershell('(Get-Command node.exe).Source')
    local = helper.powershell('$env:LOCALAPPDATA')
    with tempfile.TemporaryDirectory(prefix='audio-verify-', dir=helper.wsl(local)) as temp:
        root = pathlib.Path(temp)
        exe = root / 'ThreadDeck-Rune-Verify.exe'
        build = ROOT / 'target/x86_64-pc-windows-gnu/preview'
        shutil.copy2(build / 'threaddeck-audio-player.exe', exe)
        shutil.copy2(build / 'WebView2Loader.dll', root)
        shutil.copy2(pathlib.Path(helper.wsl(local)) / 'ThreadDeckRunePrototype/libunwind.dll', root)
        result = subprocess.run([helper.wsl(node), helper.win(ROOT / 'scripts/verify-playback.cjs'), helper.win(exe),
                                 helper.win(ROOT.parent.parent / 'node_modules/playwright-core'), helper.win(root)],
                                text=True, capture_output=True, timeout=300)
        pathlib.Path('/tmp/opencode/rune-playback-codecs.log').write_text(result.stdout + result.stderr)
        for name in ('audio-dark', 'audio-light'):
            if (root / f'{name}.png').exists():
                shutil.copy2(root / f'{name}.png', f'/tmp/opencode/rune-{name}.png')
        print(result.stdout + result.stderr, end='')
        raise SystemExit(result.returncode)


if __name__ == '__main__':
    main()
