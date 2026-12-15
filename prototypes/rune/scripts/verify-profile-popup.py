#!/usr/bin/env python3
"""Profile popup Windows smoke checks: temporary state, synthetic read-only API."""
import http.server
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-workspace-rail.py'))
PS, OUT, tap, flatten = (support[k] for k in ('PS', 'OUT', 'tap', 'flatten'))


class Handler(support['Handler']):
    def do_GET(self):
        if self.path.startswith('/api/chat/profile'):
            self.send_json({'profile': {'id': '219193146045628418', 'username': 'operator', 'displayName': 'Local operator', 'avatarUrl': None}})
        else:
            super().do_GET()


def main():
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='profile-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = Path(os.environ.get('THREADDECK_PROFILE_VERIFY_EXE', ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'))
            shutil.copy2(source, root / 'Profile-Verify.exe')
            shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()
            count = 0

            def capture(name, events=(), mode='dark', profile='', size='1440x940', scale=1):
                nonlocal count
                case = root / name
                state = case / 'state/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': mode, 'dark': 'graphite', 'light': 'original', 'profile': profile, 'filter': 'all'}))
                # The compact rail intentionally scrolls its bottom controls.
                reveal = [{'t': .4, 'type': 'wheel', 'key': 'workspace-rail', 'dy': -800}] if int(size.split('x')[1]) <= 680 else []
                (case / 'input.json').write_text(json.dumps({'events': [*reveal, tap(.7, 'profile-trigger'), *events]}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Profile-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','3','--size','{size}','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text())
                assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                nodes = list(flatten(json.loads((case / 'tree.json').read_text())))
                for file in ['tree.json', 'screen.png']:
                    shutil.copy2(case / file, OUT / f'profile-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                count += 1
                return nodes

            def rect(nodes, key):
                return next(n['rect'] for n in nodes if n.get('key') == key and 'rect' in n)

            for mode in ['dark', 'light']:
                nodes = capture(mode, mode=mode)
                assert rect(nodes, 'dock-popup')[2] == 360
                assert rect(nodes, 'profile-avatar-large')[2:] == [46, 46]
                assert rect(nodes, 'profile-id')[3] == 36
                assert any(n.get('key') == 'discord-profile' for n in nodes)
                assert not any(n.get('key') == 'diagnostics-toggle' for n in nodes)
            nodes = capture('local', profile='local')
            assert not any(n.get('key') == 'discord-profile' for n in nodes)
            nodes = capture('invalid', [tap(1.3, 'profile-load')], profile='local')
            assert any(n.get('key') == 'identity-error' for n in nodes)
            nodes = capture('native-tools', [tap(1.3, 'profile-native-toggle')])
            assert any(n.get('key') == 'diagnostics-toggle' for n in nodes)
            for name, events in [('close', [tap(1.3, 'popup-close')]), ('escape', [{'t': 1.3, 'type': 'key', 'name': 'Escape'}])]:
                nodes = capture(name, events)
                assert not any(n.get('key') == 'dock-popup' for n in nodes)
                assert any(n.get('key') == 'profile-trigger' and n.get('focused') for n in nodes)
            nodes = capture('short', size='1120x680')
            x, y, w, h = rect(nodes, 'dock-popup')
            assert y >= 12 and y + h <= 668
            capture('scale-125', scale=1.25)
            print(f'PASS: {count} Windows hardware profile scenarios; temporary state and zero backend mutations.')
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
