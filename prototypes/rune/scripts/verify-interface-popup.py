#!/usr/bin/env python3
"""Native popup parity: synthetic API, temporary preferences, zero backend writes."""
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
PS, OUT, Handler, tap, flatten = (support[k] for k in ('PS', 'OUT', 'Handler', 'tap', 'flatten'))


def main():
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='interface-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = Path(os.environ.get('THREADDECK_INTERFACE_VERIFY_EXE', ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'))
            shutil.copy2(source, root / 'Interface-Verify.exe'); shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()
            count = 0

            def capture(name, events=(), mode='dark', background='graphite', paused=False, error=False, size='1440x940', scale=1, state_name=None):
                nonlocal count
                case = root / name; case.mkdir(parents=True); state_root = root / state_name if state_name else case
                state = state_root / 'state/ThreadDeckRunePrototype'; state.mkdir(parents=True, exist_ok=True)
                preferences = {'mode': mode, 'dark': background if mode == 'dark' else 'graphite', 'light': background if mode == 'light' else 'original', 'filter': 'all'}
                if not (state / 'preferences.json').exists(): (state / 'preferences.json').write_text(json.dumps(preferences))
                desktop = {'paused': paused, 'completionAlerts': True, 'attentionAlerts': True, 'sounds': True, 'closeToTray': False}
                if not (state / 'desktop.json').exists(): (state / 'desktop.json').write_text('{broken' if error else json.dumps(desktop))
                (case / 'input.json').write_text(json.dumps({'events': [tap(.7, 'settings-trigger'), *events]}))
                path = win + '\\' + name
                state_path = win + '\\' + (state_name or name)
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{state_path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Interface-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','4','--size','{size}','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text()); assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                tree = json.loads((case / 'tree.json').read_text()); nodes = list(flatten(tree))
                for file in ['tree.json', 'screen.png']: shutil.copy2(case / file, OUT / f'interface-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                count += 1
                return tree, nodes, state

            def rect(nodes, key):
                return next(n['rect'] for n in nodes if n.get('key') == key and 'rect' in n)

            for mode, background in [('dark', 'graphite'), ('light', 'original')]:
                _, nodes, _ = capture(mode, mode=mode, background=background)
                for key, expected in [('dock-popup', [82, 215, 380, 594]), ('interface-heading', [83, 216, 378, 68]), ('interface-section', [101, 284, 342, 157]), ('interface-notifications', [101, 461, 342, 264]), ('desktop-paused-track', [411, 522, 32, 19]), ('interface-links', [101, 743, 342, 47])]:
                    assert rect(nodes, key) == expected, (key, rect(nodes, key))
                assert not any(n.get('key') in ['mode-dark', 'diagnostics-toggle', 'desktop-quit'] for n in nodes)
            for name in ['pink', 'lavender', 'blue', 'green', 'peach']:
                _, _, state = capture('palette-' + name, [tap(1.5, 'palette-' + name)])
                assert json.loads((state / 'preferences.json').read_text())['palette'] == name
            for mode, options in [('dark', ['Original', 'Charcoal', 'Midnight', 'Graphite']), ('light', ['Original', 'Porcelain', 'Paper', 'Slate'])]:
                for name in options:
                    _, _, state = capture(mode + '-' + name, [tap(1.5, 'background-' + name)], mode=mode, background='original')
                    assert json.loads((state / 'preferences.json').read_text())[mode] == name.lower()
            _, nodes, state = capture('paused', [tap(1.5, 'desktop-paused'), tap(2.0, 'desktop-completion'), tap(2.3, 'desktop-attention'), tap(2.6, 'desktop-sounds')])
            saved = json.loads((state / 'desktop.json').read_text()); assert saved['paused'] and saved['completionAlerts'] and saved['attentionAlerts'] and saved['sounds'], saved
            _, _, state = capture('resume-and-change', [tap(1.5, 'desktop-paused'), tap(1.8, 'desktop-paused'), tap(2.1, 'desktop-completion'), tap(2.4, 'desktop-attention'), tap(2.7, 'desktop-sounds')])
            saved = json.loads((state / 'desktop.json').read_text()); assert not any(saved.values()), saved
            _, _, state = capture('tray-unavailable', [tap(1.5, 'desktop-close-to-tray')]); assert not json.loads((state / 'desktop.json').read_text())['closeToTray']
            _, nodes, _ = capture('error', error=True); assert any(n.get('key') == 'interface-notification-error' for n in nodes)
            for name, events in [('close', [tap(1.5, 'popup-close')]), ('escape', [{'t': 1.5, 'type': 'key', 'name': 'Escape'}]), ('outside', [{'t': 1.5, 'type': 'tap', 'x': 1000, 'y': 700}])]:
                _, nodes, _ = capture(name, events); assert not any(n.get('key') == 'dock-popup' for n in nodes)
                assert any(n.get('key') == 'settings-trigger' and n.get('focused') for n in nodes)
            _, nodes, _ = capture('shortcuts', [tap(1.5, 'shortcuts-open')]); assert not any(n.get('key') == 'interface-heading' for n in nodes); assert any('Ctrl+K' == n.get('text') for n in nodes)
            _, nodes, _ = capture('initial-focus'); assert any(n.get('key') == 'popup-close' and n.get('focused') for n in nodes)
            capture('persist-write', [tap(1.5, 'palette-blue'), tap(1.8, 'background-Midnight'), tap(2.1, 'desktop-sounds')], state_name='saved-preferences')
            _, nodes, state = capture('persist-read', state_name='saved-preferences')
            assert json.loads((state / 'preferences.json').read_text())['palette'] == 'blue'
            assert json.loads((state / 'preferences.json').read_text())['dark'] == 'midnight'
            assert any(n.get('key') == 'desktop-sounds' and 'unchecked' in n.get('states', []) for n in nodes)
            assert any(n.get('key') == 'background-Midnight' and 'checked' in n.get('states', []) for n in nodes)
            _, nodes, _ = capture('keyboard-tab', [{'t': 1.5, 'type': 'key', 'name': 'Tab'}]); assert any(n.get('key') == 'palette-pink' and n.get('focused') for n in nodes)
            _, nodes, _ = capture('keyboard-guard', [{'t': 1.5, 'type': 'key', 'name': 'k', 'cmd': True, 'ctrl': True}, {'t': 2.0, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}]); assert any(n.get('key') == 'interface-heading' for n in nodes); assert not any(n.get('key') == 'search-workspace' for n in nodes)
            tree, _, _ = capture('swatch-help', [{'t': 1.5, 'type': 'move', 'key': 'palette-blue'}]); assert tree.get('tooltip', {}).get('text') == 'blue accent'
            _, nodes, _ = capture('short', size='1120x680'); assert rect(nodes, 'dock-popup') == [82, 12, 380, 582], rect(nodes,'dock-popup')
            _, nodes, _ = capture('short-scroll', [{'t': 1.5, 'type': 'wheel', 'key': 'interface-body', 'dy': -800}], size='1120x680'); assert rect(nodes, 'shortcuts-open')[1]+32 <= 593
            capture('scale-125', scale=1.25)
            print(f'PASS: {count} Windows hardware scenarios; native local preferences only, zero backend mutations, prompts, uploads or external app launches.', flush=True)
    finally:
        server.shutdown(); server.server_close()


if __name__ == '__main__':
    main()
