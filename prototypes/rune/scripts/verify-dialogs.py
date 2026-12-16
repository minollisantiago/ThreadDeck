#!/usr/bin/env python3
"""Windows dialog presentation/keyboard checks with temporary state, no mutations."""
import http.server
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-search-workspace.py'))
PS, OUT, tap, flatten, key, typed = (support[k] for k in ('PS', 'OUT', 'tap', 'flatten', 'key', 'typed'))


class Handler(support['Handler']):
    def do_GET(self):
        if self.path.startswith('/api/projects/browse'):
            self.send_json({'directory': '/srv/projects', 'parent': '/srv', 'registered': None, 'locations': ['/srv/projects', '/home/operator'], 'guilds': ['100000000000000999'], 'entries': [
                {'name': 'threaddeck', 'directory': '/srv/projects/threaddeck', 'repository': True, 'registered': None},
                {'name': 'notes', 'directory': '/srv/projects/notes', 'repository': False, 'registered': None}]})
        elif self.path == '/api/chat/info':
            self.send_json({'protocol': 1, 'actor': 'local-operator', 'capabilities': ['prompt', 'history', 'abort']})
        else:
            super().do_GET()


def main():
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='dialogs-verify-', dir=installed) as tmp:
            root = Path(tmp)
            shutil.copy2(ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', root / 'Dialogs-Verify.exe')
            shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()
            count = 0

            def capture(name, events, light=False, size='1440x940'):
                nonlocal count
                case = root / name
                state = case / 'state/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'original', 'filter': 'all', 'vim': False}))
                (case / 'input.json').write_text(json.dumps({'events': events}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Dialogs-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','3.5','--size','{size}','--scale','1','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text())
                assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                nodes = list(flatten(json.loads((case / 'tree.json').read_text())))
                for file in ['tree.json', 'screen.png']:
                    shutil.copy2(case / file, OUT / f'dialogs-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                count += 1
                return nodes

            def rect(nodes, name):
                return next(n['rect'] for n in nodes if n.get('key') == name and 'rect' in n)

            for light in [False, True]:
                suffix = 'light' if light else 'dark'
                nodes = capture('discovery-' + suffix, [tap(.7, 'discover-projects')], light)
                x, y, w, h = rect(nodes, 'project-browser')
                assert x == 370 and abs(y - 75.2) < .1 and w == 700 and h == 660, (x, y, w, h)
                assert rect(nodes, 'project-directory')[3] == 43.25
                assert any(n.get('key') == 'project-folder-0' for n in nodes)
                nodes = capture('new-session-' + suffix, [tap(.7, 'new-conversation')], light)
                assert rect(nodes, 'project-create-panel')[2] == 650
                nodes = capture('rename-' + suffix, [tap(.6, 'thread-0'), tap(1.3, 'rename-session')], light)
                assert rect(nodes, 'rename-panel')[2] == 440 and rect(nodes, 'rename-title')[3] == 40
                nodes = capture('stop-' + suffix, [tap(.6, 'thread-0'), tap(1.3, 'stop-turn')], light)
                assert rect(nodes, 'stop-panel')[2] == 440
                assert any(n.get('key') == 'cancel-stop' and n.get('focused') for n in nodes)
            nodes = capture('registration-review', [tap(.7, 'discover-projects'), tap(1.6, 'project-register')])
            assert any(n.get('key') == 'project-register-confirmation' for n in nodes)
            assert any(n.get('key') == 'project-register-cancel' and n.get('focused') for n in nodes)
            nodes = capture('new-session-empty', [tap(.7, 'new-conversation'), typed(1.2, 'missing')])
            assert any(n.get('key') == 'project-create-empty' for n in nodes)
            nodes = capture('stop-cancel-keyboard', [tap(.6, 'thread-0'), tap(1.3, 'stop-turn'), key(1.8, 'Enter')])
            assert not any(n.get('key') == 'stop-confirmation' for n in nodes)
            nodes = capture('rename-escape', [tap(.6, 'thread-0'), tap(1.3, 'rename-session'), key(1.8, 'Escape')])
            assert not any(n.get('key') == 'rename-dialog' for n in nodes)
            for name, opening in [('discovery', [tap(.7, 'discover-projects')]), ('new-session', [tap(.7, 'new-conversation')])]:
                nodes = capture(name + '-small', opening, size='900x680')
                box = rect(nodes, 'project-browser' if name == 'discovery' else 'project-create-panel')
                assert box[0] >= 12 and box[1] >= 12 and box[0] + box[2] <= 888 and box[1] + box[3] <= 668, box
            print(f'PASS: {count} Windows dialog scenarios; source dimensions, dark/light, compact layouts and safe keyboard cancellation; zero mutations.')
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
