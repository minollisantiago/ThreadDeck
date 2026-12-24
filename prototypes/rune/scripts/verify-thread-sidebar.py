#!/usr/bin/env python3
"""Focused hardware sidebar acceptance. Synthetic loopback API, temporary state,
separate executable: never connects to the user's backend or sends a prompt.
Screenshots/tree and a shared Electron fixture are retained in /tmp/opencode.
Use --baseline to capture the installed 6369edd5 preview without new assertions.
"""
import http.server
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
OUT = Path('/tmp/opencode')
PROJECT = '100000000000000010'


def snapshot():
    now = int(time.time() * 1000)
    return {'health': 'connected', 'checkedAt': now, 'lastSuccessAt': now,
            'attentionAvailable': True, 'inventoryLimited': False, 'message': None,
            'projects': [{'id': PROJECT, 'name': 'ThreadDeck', 'directory': '/fixture',
                          'sessions': [{'id': f'fixture-{i}', 'threadId': f'10000000000000000{i+1}',
                                        'guildId': None, 'projectId': PROJECT, 'title': title,
                                        'status': status, 'agentCount': int(status == 'working'),
                                        'updatedAt': now-i*1000, 'responseAt': None}
                                       for i, (title, status) in enumerate([
                                           ('Polish the native thread sidebar', 'working'),
                                           ('Review the generated layout', 'input'),
                                           ('Explore project navigation', 'idle')])]}]}


class Handler(http.server.BaseHTTPRequestHandler):
    mutations = []
    unread = False

    def log_message(self, *_):
        pass

    def send_json(self, data, status=200):
        body = json.dumps(data).encode()
        self.send_response(status)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == '/api/snapshot':
            value = snapshot()
            if self.unread:
                value['projects'][0]['sessions'][2]['responseAt'] = 1000
            self.send_json(value)
        elif self.path == '/api/chat/info':
            self.send_json({'capabilities': [], 'commands': [], 'models': []})
        elif self.path.startswith('/api/projects/browse?'):
            self.send_json({'directory': '/fixture', 'parent': None, 'entries': [],
                            'registered': None, 'locations': ['/fixture'], 'guilds': []})
        else:
            self.send_json({'error': 'Isolated sidebar fixture: route unavailable'}, 404)

    def do_POST(self):
        self.mutations.append(self.path)
        self.send_json({'error': 'No mutations allowed in visual acceptance'}, 403)


class SidebarHandler(Handler):
    def do_POST(self):
        # A session selection registers protected drafts. Stub that sync only.
        if self.path == '/api/retention':
            body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            if body.get('action') == 'sync':
                self.send_json({})
                return
        super().do_POST()


def flatten(value):
    if isinstance(value, dict):
        yield value
        for child in value.values():
            yield from flatten(child)
    elif isinstance(value, list):
        for child in value:
            yield from flatten(child)


def tap(at, key):
    return {'t': at, 'type': 'tap', 'key': key, 'hold': .03}


def main():
    baseline = '--baseline' in sys.argv
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    build = ROOT / 'target/x86_64-pc-windows-gnu/preview'
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), SidebarHandler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    (OUT / 'sidebar-reference-fixture.json').write_text(json.dumps(snapshot()))
    try:
        with tempfile.TemporaryDirectory(prefix='sidebar-verify-', dir=installed) as temp:
            root = Path(temp)
            shutil.copy2(installed / 'ThreadDeck-Rust-6369edd5.exe' if baseline else build / 'threaddeck-rune-prototype.exe', root / 'ThreadDeck-Sidebar-Verify.exe')
            shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()

            def capture(name, events=(), mode='dark', dark='charcoal', scale=1, size='1440x940'):
                case = root / name
                state = case / 'state/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': mode, 'dark': dark, 'filter': 'all'}))
                (case / 'input.json').write_text(json.dumps({'events': list(events)}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$null=Invoke-RestMethod 'http://127.0.0.1:{server.server_port}/api/snapshot';
$p=Start-Process -FilePath '{win}\\ThreadDeck-Sidebar-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','3','--size','{size}','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text())
                assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                for source in ['tree.json', 'screen.png']:
                    shutil.copy2(case / source, OUT / f'sidebar-{name}-{source}')
                if name in ('mark-all-read', 'mark-project-read'):
                    receipts = json.loads((state / 'review-seen.json').read_text())['read']
                    assert receipts['100000000000000003'] == 1000
                return list(flatten(json.loads((case / 'tree.json').read_text())))

            if '--popups' in sys.argv:
                for mode in ['dark', 'light']:
                    nodes = capture('menu-' + mode, [tap(.8, 'thread-options')], mode=mode)
                    rects = {n['key']: n['rect'] for n in nodes if n.get('key') and 'rect' in n}
                    assert rects['dock-popup'] == [339, 310, 160, 84], rects['dock-popup']
                    assert rects['group-project'] == [345, 316, 148, 36]
                    assert rects['group-state'] == [345, 352, 148, 36]
                    print('PASS: grouping menu matches Chromium geometry:', mode, flush=True)
                for height in [940, 680]:
                    nodes = capture(f'cog-{height}', [tap(.8, 'settings-trigger')], size=f'1440x{height}')
                    rects = {n['key']: n['rect'] for n in nodes if n.get('key') and 'rect' in n}
                    x, y, w, h = rects['dock-popup']
                    tx, ty, tw, th = rects['settings-trigger']
                    assert x == tx + tw + 20 and w == 380 and y >= 12, rects['dock-popup']
                    assert abs(y + h - min(ty + th, height - 12)) < 1, (y, h, ty, th)
                    print('PASS: interface popup follows the cog:', height, flush=True)
                assert not Handler.mutations, Handler.mutations
                return
            if '--visual' in sys.argv:
                for mode in ['dark', 'light']:
                    nodes = capture('selected-' + mode, [tap(.8, 'thread-2'),
                        {'t': 1.5, 'type': 'move', 'key': 'rail-threads'}], mode=mode)
                    rects = {n['key']: n['rect'] for n in nodes if n.get('key') and 'rect' in n}
                    assert rects['rail-threads'] == [26, 252, 36, 36]
                    inset = int(mode == 'light')
                    for i in range(3):
                        row = rects[f'thread-content-{i}']
                        assert row == [169 + inset, 368 + 42*i + inset, 318 - 2*inset, 42], row
                        assert rects[f'thread-title-{i}'][0] == row[0] + 12
                    assert not Handler.mutations, Handler.mutations
                    print('PASS: selected session and hovered Threads rail geometry:', mode)
                return
            for mode, dark in [('dark', 'charcoal'), ('dark', 'original'), ('light', 'original')]:
                name = f'{"before" if baseline else "after"}-{mode}-{dark}'
                nodes = capture(name, mode=mode, dark=dark)
                keys = {n.get('key') for n in nodes}
                assert 'thread-0' in keys and 'thread-2' in keys
                if not baseline:
                    assert {'toggle-projects', 'mark-all-read-toolbar', 'project-create-ThreadDeck', 'discover-projects'} <= keys
                print(f'PASS: {name}: real hardware sidebar, all three thread states, temporary preferences.', flush=True)
            if baseline:
                return
            nodes = capture('collapsed', [tap(.7, 'toggle-projects')])
            assert not any(n.get('key') == 'thread-0' for n in nodes)
            assert any(n.get('name') == 'Expand all projects' for n in nodes)
            nodes = capture('reopened', [tap(.7, 'toggle-projects'), tap(1.2, 'toggle-projects')])
            assert any(n.get('key') == 'thread-2' for n in nodes)
            nodes = capture('group-menu', [tap(.7, 'thread-options')])
            assert any(n.get('key') == 'group-state' for n in nodes)
            nodes = capture('group-state', [tap(.7, 'thread-options'), tap(1.2, 'group-state')])
            assert any(n.get('key') == 'group-Working' for n in nodes)
            assert not any(n.get('key') == 'dock-popup' for n in nodes)
            print('PASS: native collapse/expand and compact grouping menu are operable.', flush=True)
            nodes = capture('pin', [tap(.7, 'thread-pin-0')])
            assert any(n.get('key') == 'thread-pin-0' and n.get('name', '').startswith('Unpin ') for n in nodes)
            assert any(n.get('text') == 'Choose a conversation' for n in nodes)
            nodes = capture('discover', [tap(.7, 'discover-projects')])
            assert any(n.get('key') == 'project-browser-dialog' for n in nodes)
            Handler.unread = True
            nodes = capture('mark-project-read', [tap(.7, 'project-unread-ThreadDeck')])
            assert any(n.get('key') == 'thread-2' for n in nodes)
            assert not any(n.get('key') == 'project-unread-ThreadDeck' for n in nodes)
            nodes = capture('mark-all-read', [tap(.7, 'filter-Working'), tap(1.2, 'mark-all-read-toolbar')])
            Handler.unread = False
            assert not any(n.get('key') == 'badge-unread' for n in nodes)
            capture('scale-125', scale=1.25)
            print('PASS: pin does not navigate; Mark all read covers hidden threads; 125% scale renders on hardware.', flush=True)
            assert not Handler.mutations, Handler.mutations
            print('PASS: no backend mutations, prompts, uploads or real state changes.', flush=True)
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
