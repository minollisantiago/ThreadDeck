#!/usr/bin/env python3
"""Workspace rail acceptance: synthetic reads, temporary state, no backend writes."""
import http.server
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-thread-sidebar.py'))
PS, OUT, tap, flatten = (support[k] for k in ('PS', 'OUT', 'tap', 'flatten'))


class Handler(support['SidebarHandler']):
    calendar = True

    def do_GET(self):
        if self.path == '/api/plugins':
            self.send_json({'plugins': [{'id': 'calendar', 'enabled': self.calendar, 'available': True, 'reason': None, 'timezone': 'UTC'}]})
        elif self.path == '/api/proposals':
            self.send_json({'proposals': [], 'reviewedAt': None})
        elif self.path == '/api/schedules':
            self.send_json({'schedules': [], 'checkedAt': 1, 'namesSupported': True})
        else:
            super().do_GET()


def move(at, target):
    return {'t': at, 'type': 'move', 'key': target}


def main():
    (OUT / 'rail-reference-fixture.json').write_text(json.dumps(support['snapshot'](), indent=2))
    if '--write-fixture' in sys.argv:
        return
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='rail-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = Path(os.environ.get('THREADDECK_RAIL_VERIFY_EXE', ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'))
            shutil.copy2(source, root / 'Rail-Verify.exe'); shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()
            cases = 0

            def capture(name, events=(), light=False, calendar=True, unread=False, size='1440x940', at=4, scale=1):
                nonlocal cases
                Handler.calendar, Handler.unread = calendar, unread
                case = root / name; state = case / 'state/ThreadDeckRunePrototype'; state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'charcoal', 'filter': 'all'}))
                (case / 'input.json').write_text(json.dumps({'events': events}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Rail-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','{at}','--size','{size}','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text()); assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                tree = json.loads((case / 'tree.json').read_text())
                for file in ['tree.json', 'screen.png']: shutil.copy2(case / file, OUT / f'rail-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                cases += 1
                return tree, list(flatten(tree))

            if '--workspace-help' in sys.argv:
                for mode in ['dark', 'light']:
                    tree, nodes = capture('handoff-' + mode, [move(2, 'rail-schedules'), move(3.85, 'thread-options')], light=mode == 'light')
                    tip = tree.get('tooltip', {})
                    assert tree['pointer']['cursor'] == 'pointer', tree['pointer']
                    assert tip.get('text') == 'Group threads by project', tip
                    anchor = next(n['rect'] for n in nodes if n.get('key') == 'thread-options' and 'rect' in n)
                    x, y, w, h = tip['rect']
                    assert y+h < anchor[1] and 35 <= h <= 39 and abs(x+w/2-anchor[0]-anchor[2]/2) < 1, tip
                tree, _ = capture('cold-sidebar', [move(3.8, 'thread-options')])
                assert tree['pointer']['cursor'] == 'pointer', tree['pointer']
                assert not tree.get('tooltip'), tree.get('tooltip')
                tree, _ = capture('compact-menu', [move(2, 'workspace-menu')], size='430x900')
                assert tree['pointer']['cursor'] == 'pointer', tree['pointer']
                assert tree.get('tooltip', {}).get('text') == 'Open workspace navigation', tree.get('tooltip')
                tree, _ = capture('unread-help', [move(2, 'mark-all-read-toolbar')], unread=True)
                assert tree.get('tooltip', {}).get('text') == 'Mark 1 unread response as read', tree.get('tooltip')
                print('PASS: pointer, dark/light tooltip handoff, cold delay, compact menu, and unread action scope.')
                return
            for light in (False, True):
                tree, nodes = capture('light' if light else 'dark', light=light)
                for key, y in [('sidebar-toggle', 125), ('catch-up-trigger', 181), ('rail-threads', 252), ('rail-schedules', 302), ('rail-proposals', 352), ('rail-calendar', 402), ('rail-plugins', 673), ('theme-toggle', 723), ('settings-trigger', 773), ('rail-preview', 823), ('profile-trigger', 873)]:
                    rect = next(n['rect'] for n in nodes if n.get('key') == key and 'rect' in n)
                    assert rect == [26, y, 36, 36], (key, rect)
                assert not any(n.get('key') == 'rail-search' for n in nodes)
            targets = [('rail-brand', 'ThreadDeck'), ('sidebar-toggle', 'Collapse sidebar'), ('catch-up-trigger', 'Review summary'),
                       ('rail-threads', 'Threads'), ('rail-schedules', 'Schedules'), ('rail-proposals', 'Proposals'), ('rail-calendar', 'Calendar'),
                       ('rail-plugins', 'Plugins'), ('theme-toggle', 'Switch to light mode'), ('settings-trigger', 'Customize interface'), ('rail-preview', 'Local app preview (experimental)'), ('profile-trigger', 'Profile and preferences')]
            for key, text in targets:
                tree, nodes = capture('hover-' + key, [move(2.0, key)])
                assert tree.get('tooltip', {}).get('text') == text, (key, tree.get('tooltip'))
                rect = tree['tooltip']['rect']; assert rect[0] >= (67 if key == 'rail-brand' else 72) and rect[2] > 20 and 35 <= rect[3] <= 39, rect
            tree, _ = capture('tooltip-light', [move(2.0, 'rail-schedules')], light=True)
            assert tree.get('tooltip', {}).get('text') == 'Schedules'
            assert abs(tree['tooltip']['rect'][2] - 89) <= 1, tree['tooltip']
            tree, _ = capture('before-delay', [move(3.8, 'rail-schedules')]); assert not tree.get('tooltip')
            tree, _ = capture('after-delay', [move(3.5, 'rail-schedules')]); assert tree.get('tooltip', {}).get('text') == 'Schedules'
            tree, _ = capture('skip-delay', [move(2.0, 'rail-schedules'), move(3.8, 'rail-proposals')]); assert tree.get('tooltip', {}).get('text') == 'Proposals'
            tree, _ = capture('skip-outside', [move(2.0, 'rail-schedules'), {'t': 3.7, 'type': 'move', 'x': 200, 'y': 700}, move(3.8, 'rail-proposals')]); assert tree.get('tooltip', {}).get('text') == 'Proposals'
            tree, _ = capture('warm-expired', [move(2.0, 'rail-schedules'), {'t': 3.0, 'type': 'move', 'x': 200, 'y': 700}, move(3.8, 'rail-proposals')]); assert not tree.get('tooltip')
            tree, _ = capture('leave', [move(2.0, 'rail-schedules'), {'t': 3.0, 'type': 'move', 'x': 1000, 'y': 700}]); assert not tree.get('tooltip')
            tree, _ = capture('escape', [move(2.0, 'rail-schedules'), {'t': 3.0, 'type': 'key', 'name': 'Escape'}]); assert not tree.get('tooltip')
            tree, nodes = capture('click-dismiss', [move(2.0, 'sidebar-toggle'), tap(3.0, 'sidebar-toggle')]); assert not tree.get('tooltip')
            tree, _ = capture('collapsed-hover', [tap(1.5, 'sidebar-toggle'), {'t': 2.0, 'type': 'move', 'x': 200, 'y': 700}, move(2.8, 'sidebar-toggle')]); assert tree.get('tooltip', {}).get('text') == 'Open sidebar'
            tree, nodes = capture('popup-dismiss', [move(2.0, 'settings-trigger'), tap(3.0, 'settings-trigger')]); assert not tree.get('tooltip'); assert any(n.get('key') == 'dock-popup' for n in nodes)
            tree, nodes = capture('preview-notice', [tap(2.0, 'rail-preview')]); assert any(n.get('key') == 'rail-preview-notice' for n in nodes); assert not tree.get('tooltip')
            tree, nodes = capture('preview-close', [tap(2.0, 'rail-preview'), tap(3.0, 'rail-preview-close')]); assert not any(n.get('key') == 'rail-preview-notice' for n in nodes)
            tree, nodes = capture('preview-keyboard-guard', [tap(2.0, 'rail-preview'), {'t': 2.5, 'type': 'key', 'name': 'k', 'cmd': True, 'ctrl': True}, {'t': 3.0, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}]); assert any(n.get('key') == 'rail-preview-notice' for n in nodes); assert not any(n.get('key') == 'search-workspace' for n in nodes)
            tree, _ = capture('keyboard-help', [{'t': 3.8, 'focus_key': 'rail-schedules'}]); assert tree.get('tooltip', {}).get('text') == 'Schedules'
            tree, _ = capture('unseen-review', [move(2.0, 'catch-up-trigger')], unread=True); assert 'unseen' in tree.get('tooltip', {}).get('text', '')
            tree, nodes = capture('without-calendar', calendar=False); assert not any(n.get('key') == 'rail-calendar' for n in nodes)
            tree, nodes = capture('short-scroll', [{'t': 2.0, 'type': 'wheel', 'key': 'workspace-rail', 'dy': -800}], size='1120x680')
            assert any(n.get('key') == 'profile-trigger' and n.get('rect', [0, 999])[1] < 640 for n in nodes)
            capture('scale-125', [move(2.0, 'rail-schedules')], scale=1.25)
            print(f'PASS: {cases} Windows hardware scenarios; zero backend mutations, prompts or uploads.', flush=True)
    finally:
        server.shutdown(); server.server_close()


if __name__ == '__main__':
    main()
