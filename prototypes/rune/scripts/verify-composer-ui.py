#!/usr/bin/env python3
"""Composer fidelity fixture and isolated Windows acceptance. No real submissions."""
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
import urllib.parse

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-thread-sidebar.py'))
PS, OUT, tap, flatten = (support[k] for k in ('PS', 'OUT', 'tap', 'flatten'))
THREAD = '100000000000000003'
MODEL = {'providerID': 'openai', 'id': 'gpt-6.1-sol', 'variant': 'medium'}
INFO = {'protocol': 1, 'kimakiVersion': 'isolated-composer-fixture', 'actor': 'local-operator',
        'capabilities': ['history', 'prompt', 'files', 'queue', 'abort', 'catalog', 'model-controls', 'audio-prompt']}
CATALOG = {'entries': [{'kind': 'command', 'name': 'review', 'description': 'Review the current changes'},
                       {'kind': 'skill', 'name': 'testing', 'description': 'Plan focused tests for this change'},
                       *[{'kind': 'control', 'name': name, 'description': 'Switch session model or thinking effort'} for name in ['models', 'model', 'thinking', 'variants', 'effort', 'model-variant']]]}
MESSAGES = {'messages': [{'id': str(100000000000001000 + i), 'channel_id': THREAD, 'timestamp': '2026-12-14T12:00:00Z',
                         'author': {'id': '100000000000000099', 'username': 'Fixture operator' if i % 2 == 0 else 'Fixture assistant', 'bot': bool(i % 2)},
                         'content': f'### Composer review {i + 1}\n\nKeep the chat input controls aligned, with inline slash commands and a clear route back to the latest message.\n\nThis is isolated test content, not a real conversation.',
                         'attachments': []} for i in range(24)], 'cursor': 'composer-fixture', 'before': None, 'stale': False}


def snapshot(busy=False):
    result = support['snapshot']()
    selected = result['projects'][0]['sessions'][2]
    selected.update(title='Chat input fidelity', status='working' if busy else 'idle', agentCount=int(busy), model=MODEL)
    return result


class Handler(support['Handler']):
    busy = False

    def do_POST(self):
        # A window registers protected drafts on startup. Stub only that sync;
        # never forward a request or accept any retention edits in this fixture.
        if self.path == '/api/retention':
            body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            if body.get('action') == 'sync':
                self.send_json({})
                return
        super().do_POST()

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == '/api/snapshot': self.send_json(snapshot(self.busy))
        elif path == '/api/chat/info': self.send_json(INFO)
        elif path == '/api/plugins': self.send_json({'plugins': [{'id': 'calendar', 'enabled': True, 'available': True, 'reason': None, 'timezone': 'UTC'}]})
        elif path.endswith('/models'): self.send_json({'current': MODEL, 'models': [{**MODEL, 'name': 'GPT-6.1 Sol', 'variants': ['low', 'medium', 'high']}]})
        elif path.endswith('/catalog'): self.send_json(CATALOG)
        elif path.endswith('/messages'): self.send_json(MESSAGES)
        elif path.endswith('/changes'): self.send_json({'cursor': 'composer-fixture', 'resync': False, 'changes': [], 'stale': False})
        else: super().do_GET()


def main():
    (OUT / 'composer-reference-fixture.json').write_text(json.dumps({'snapshot': snapshot(), 'info': INFO, 'catalog': CATALOG, 'messages': MESSAGES, 'model': MODEL}, indent=2))
    if '--write-fixture' in sys.argv: return
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='composer-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = Path(os.environ.get('THREADDECK_COMPOSER_VERIFY_EXE', ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'))
            shutil.copy2(source, root / 'Composer-Verify.exe'); shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()
            count = 0

            def capture(name, events=(), light=False, busy=False, hidden=False, size='1440x940', scale=1, at=4):
                nonlocal count
                Handler.busy = busy
                case = root / name; state = case / 'state/ThreadDeckRunePrototype'; state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'graphite', 'filter': 'all', 'sidebar_hidden': hidden, 'vim': False}))
                (case / 'input.json').write_text(json.dumps({'events': [tap(.7, 'thread-2'), *events]}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}'; $env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Composer-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','30','--at','{at}','--size','{size}','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text()); assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                tree = json.loads((case / 'tree.json').read_text()); nodes = list(flatten(tree))
                for file in ['tree.json', 'screen.png']: shutil.copy2(case / file, OUT / f'composer-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                count += 1
                return tree, nodes, state

            def rect(nodes, key): return next(n['rect'] for n in nodes if n.get('key') == key and 'rect' in n)
            def move(at, key): return {'t': at, 'type': 'move', 'key': key}
            def typed(at, value): return {'t': at, 'type': 'type', 'text': value, 'every': .04}
            def key(at, name, **mods): return {'t': at, 'type': 'key', 'name': name, **mods}
            if '--compact' in sys.argv:
                last = MESSAGES['messages'][-1]['id']
                for mode in ['dark', 'light', 'busy']:
                    busy = mode == 'busy'
                    _, nodes, _ = capture('compact-' + mode, light=mode == 'light', busy=busy, size='430x940')
                    meta = rect(nodes, 'message-meta-' + last)
                    body = rect(nodes, 'markdown-' + last)
                    # Electron fixture: avatar 26 + gap 12, 14px below metadata.
                    assert meta[0] == body[0] == 66 and body[2] == 336, (meta, body)
                    assert abs(body[1] - meta[1] - meta[3] - 14) < .1, (meta, body)
                    tools = rect(nodes, 'composer-tools')
                    assert tools[3] == 54, tools
                    controls = ['attach-files', 'select-session-model', 'select-thinking-effort', 'toggle-composer']
                    if busy: controls.append('stop-turn')
                    edge = tools[0]
                    for name in [*controls, 'record-audio', 'send-message']:
                        x, y, w, h = rect(nodes, name)
                        assert x >= edge and w >= 28 and abs(y + h/2 - tools[1] - 27) < .1, (name, x, y, w, h)
                        edge = x + w
                    assert edge == tools[0] + tools[2] - 10, (edge, tools)
                    assert any(n.get('key') == 'send-message' and n.get('label') == ('Queue' if busy else 'Send') for n in nodes)
                    print('PASS: compact Windows transcript and toolbar', mode, meta, body, tools)
                return
            if '--headers' in sys.argv:
                for light in [False, True]:
                    mode = 'light' if light else 'dark'
                    _, nodes, _ = capture('header-' + mode, light=light, size='430x940')
                    header = rect(nodes, 'chat-header')
                    status = rect(nodes, 'chat-thread-status')
                    actions = rect(nodes, 'chat-session-actions')
                    assert abs(header[3] - 123.15) < 1.1, header
                    assert status[0] + status[2] < actions[0] and actions[0] + actions[2] <= 430
                    assert abs(status[1] + status[3]/2 - actions[1] - actions[3]/2) < 1
                    print('PASS: narrow Windows header', mode, header, status, actions)
                return
            for light in [False, True]:
                _, nodes, _ = capture('light' if light else 'dark', light=light)
                print('GEOMETRY:', {key: rect(nodes,key) for key in ['composer-box','composer-tools','attach-files','select-session-model','select-thinking-effort','toggle-composer','record-audio','send-message','composer-foot']}, flush=True)
                assert not any(n.get('key') in ['queue-message', 'command-picker'] for n in nodes)
                center = rect(nodes, 'send-message')[1] + 17
                for item in ['attach-files', 'select-session-model', 'select-thinking-effort', 'toggle-composer', 'record-audio']:
                    r = rect(nodes, item); assert abs(r[1] + r[3]/2 - center) < .1, (item,r,center)
            _, nodes, _ = capture('busy', busy=True); assert any(n.get('key') == 'send-message' and n.get('label') == 'Queue' for n in nodes); assert any(n.get('key') == 'stop-turn' for n in nodes)
            for target, help_text in [('select-session-model', 'openai/gpt-6.1-sol — Change model for this session'), ('select-thinking-effort', 'medium — Change variant / thinking effort for this session'), ('record-audio', 'Record audio prompt · up to 5 minutes')]:
                tree, _, _ = capture('help-' + target, [move(2, target)]); assert tree.get('tooltip', {}).get('text') == help_text, tree.get('tooltip')
            tree, _, _ = capture('help-expand', [move(2, 'toggle-composer')]); assert 'Expand composer' in tree.get('tooltip', {}).get('text','')
            for target in ['attach-files', 'send-message']:
                tree, _, _ = capture('plain-' + target, [move(2,target)]); assert not tree.get('tooltip'), tree.get('tooltip')
            slash = [tap(1.5, 'composer-' + THREAD), typed(1.7, '/rev')]
            _, nodes, _ = capture('slash', slash); assert any(n.get('key') == 'inline-slash-picker' for n in nodes); assert not any(n.get('key') == 'command-picker-dialog' for n in nodes)
            _, nodes, state = capture('slash-select', [*slash, key(2.6, 'Tab')]); assert not any(n.get('key') == 'inline-slash-picker' for n in nodes)
            saved = json.loads((state / f'drafts/{THREAD}.json').read_text()); assert saved['data']['text'] == '/review ', saved
            _, nodes, _ = capture('slash-escape', [*slash, key(2.6,'Escape')]); assert not any(n.get('key') == 'inline-slash-picker' for n in nodes)
            away = [{'t':1.6,'type':'wheel','x':980,'y':400,'dy':2200}]
            tree, nodes, _ = capture('latest', [*away,move(2.6,'jump-latest')], at=2.8)
            jump = next(n for n in nodes if n.get('key') == 'jump-latest' and 'rect' in n)
            assert jump['rect'][2:] == [36,36] and jump['radius'] == 8, jump
            assert tree['pointer']['cursor'] == 'pointer', tree['pointer']
            assert tree.get('tooltip',{}).get('text') == 'Scroll to latest message', tree.get('tooltip')
            _, nodes, _ = capture('latest-click', [*away,tap(2.6,'jump-latest')]); assert not any(n.get('key') == 'jump-latest' for n in nodes)
            _, nodes, _ = capture('stop-review', [tap(1.8,'stop-turn')],busy=True); assert any(n.get('key') == 'stop-confirmation' for n in nodes)
            _, nodes, _ = capture('model-open', [tap(1.8,'select-session-model')]); assert any(n.get('key') == 'session-model-dialog' for n in nodes)
            _, nodes, _ = capture('variant-open', [tap(1.8,'select-thinking-effort')]); assert any(n.get('key') == 'session-model-dialog' for n in nodes)
            _, nodes, _ = capture('expanded', [tap(1.8,'toggle-composer')]); assert any(n.get('key') == 'restore-compact-composer' for n in nodes)
            _, nodes, _ = capture('restored', [tap(1.5,'toggle-composer'),tap(2.3,'toggle-composer')]); assert not any(n.get('key') == 'restore-compact-composer' for n in nodes)
            capture('narrow',size='1120x940'); capture('scale-125',scale=1.25)
            print(f'PASS: {count} Windows hardware scenarios; zero submissions, uploads, recording launches, aborts or other backend mutations.',flush=True)
    finally:
        server.shutdown(); server.server_close()


if __name__ == '__main__': main()
