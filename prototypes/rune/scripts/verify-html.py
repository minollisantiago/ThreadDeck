#!/usr/bin/env python3
"""Real Windows renderer checks, using only a disposable verification executable."""
import pathlib
import shutil
import subprocess
import tempfile
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'


def powershell(command):
    return subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', command], text=True).strip()


def wsl(value):
    return subprocess.check_output(['wslpath', '-u', value], text=True).strip()


def win(value):
    return subprocess.check_output(['wslpath', '-w', str(pathlib.Path(value).resolve())], text=True).strip()


def main():
    interactive = '--interactive' in sys.argv
    node = powershell('(Get-Command node.exe).Source')
    local = powershell('$env:LOCALAPPDATA')
    with tempfile.TemporaryDirectory(prefix='html-verify-', dir=wsl(local)) as temp:
        root = pathlib.Path(temp)
        exe = root / 'ThreadDeck-Rune-Verify.exe'
        build = ROOT / 'target/x86_64-pc-windows-gnu/preview'
        shutil.copy2(build / 'threaddeck-html-preview.exe', exe)
        shutil.copy2(build / 'WebView2Loader.dll', root)
        shutil.copy2(pathlib.Path(wsl(local)) / 'ThreadDeckRunePrototype/libunwind.dll', root)
        result = subprocess.run([wsl(node), win(ROOT / ('scripts/verify-html-interactive.cjs' if interactive else 'scripts/verify-html.cjs')), win(exe),
                                 win(ROOT.parent.parent / 'node_modules/playwright-core'), win(root)],
                                text=True, capture_output=True, timeout=180)
        pathlib.Path('/tmp/opencode/rune-html-interactive-security.log' if interactive else '/tmp/opencode/rune-html-security.log').write_text(result.stdout + result.stderr)
        if (root / 'interactive-html.png').exists():
            shutil.copy2(root / 'interactive-html.png', '/tmp/opencode/rune-interactive-html.png')
        if (root / 'isolated-html.png').exists():
            shutil.copy2(root / 'isolated-html.png', '/tmp/opencode/rune-isolated-html.png')
        print(result.stdout + result.stderr, end='')
        raise SystemExit(result.returncode)


if __name__ == '__main__':
    main()
