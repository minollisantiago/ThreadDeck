#!/usr/bin/env python3
"""Main-body search acceptance; synthetic API, temporary state and separate exe.
No real backend, prompt, installation or shortcut mutation is permitted.
"""
import http.server
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import threading
import urllib.parse

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-thread-sidebar.py'))
PS, OUT = support['PS'], support['OUT']
tap, flatten = support['tap'], support['flatten']
A, B = '100000000000000001', '100000000000000002'


class Handler(support['Handler']):
    def do_GET(self):
        url = urllib.parse.urlparse(self.path)
        if url.path == '/api/search':
            query = urllib.parse.parse_qs(url.query).get('q', [''])[0]
            if 'offline' in query:
                self.send_json({'error': 'Synthetic search outage'}, 503)
            else:
                self.send_json({'hits': [] if 'missing' in query else [
                    {'title': 'Review the generated layout', 'project': 'ThreadDeck', 'threadId': B,
                     'excerpt': 'The quiet lagoon was recorded inside this published conversation. This full-width excerpt should remain readable without squeezing the project sidebar.'}],
                                'indexed': 3, 'indexing': False, 'error': None})
        elif url.path == '/api/chat/info':
            self.send_json({'protocol': 1, 'actor': 'local-operator', 'capabilities': ['history', 'prompt']})
        elif url.path.endswith('/messages'):
            self.send_json({'messages': [{'id': '100000000000000099', 'timestamp': '2026-12-13T12:00:00Z',
                                         'author': {'username': 'Fixture', 'bot': True},
                                         'content': '## Published conversation\n\nThe quiet lagoon is in this message.',
                                         'attachments': []}], 'cursor': 'fixture', 'before': None, 'stale': False})
        elif url.path.endswith('/changes'):
            self.send_json({'cursor': 'fixture', 'resync': False, 'changes': [], 'stale': False})
        else:
            super().do_GET()


def typed(at, value):
    return {'t': at, 'type': 'type', 'text': value, 'every': .08}


def key(at, name, **modifiers):
    if modifiers.get('ctrl'):
        modifiers['cmd'] = True
    return {'t': at, 'type': 'key', 'name': name, **modifiers}


def main():
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='search-workspace-verify-', dir=installed) as tmp:
            root = Path(tmp)
            shutil.copy2(ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', root / 'ThreadDeck-Search-Verify.exe')
            shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()

            def capture(name, events, at=3.5, light=False, hidden=False, size='1440x940'):
                case = root / name
                state = case / 'state/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'charcoal', 'filter': 'all', 'sidebar_hidden': hidden, 'vim': False}))
                (case / 'input.json').write_text(json.dumps({'events': events}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$null=Invoke-RestMethod 'http://127.0.0.1:{server.server_port}/api/snapshot';
$p=Start-Process -FilePath '{win}\\ThreadDeck-Search-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','{at}','--size','{size}','--scale','1','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text())
                assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                nodes = list(flatten(json.loads((case / 'tree.json').read_text())))
                for source in ['tree.json', 'screen.png']:
                    shutil.copy2(case / source, OUT / f'search-workspace-{name}-{source}')
                assert not Handler.mutations, Handler.mutations
                return nodes, state

            for light in [False, True]:
                nodes, _ = capture('titles-light' if light else 'titles-dark', [tap(.6, 'sidebar-search'), typed(1.0, 'Review')], light=light)
                search = next(n['rect'] for n in nodes if n.get('key') == 'search-workspace' and 'rect' in n)
                result = next(n['rect'] for n in nodes if n.get('key') == 'finder-hit-0' and 'rect' in n)
                assert search[0] == 530 and result[0] >= 550 and result[2] > 750, (search, result)
                assert any(n.get('key') == 'collapse-ThreadDeck' for n in nodes)
                for cap in ['navigate', 'open', 'return', 'scope', 'tabs']:
                    rect = next(n['rect'] for n in nodes if n.get('key') == f'search-keycap-{cap}' and 'rect' in n)
                    assert rect[3] == 20 and rect[2] >= 20, (cap, rect)
            print('PASS: title results use the main document width in dark/light; project navigation remains visible.', flush=True)
            cycle = [key(.6, 'Tab', ctrl=True), typed(1.0, 'lagoon'), key(1.8, 'Tab', ctrl=True)]
            nodes, _ = capture('ctrl-tab-history', cycle)
            assert any(n.get('key') == 'thread-search' and n.get('text') == 'lagoon' and n.get('focused') for n in nodes)
            assert any('full-width excerpt' in n.get('text', '') for n in nodes)
            nodes, _ = capture('ctrl-tab-titles', cycle + [key(2.4, 'Tab', ctrl=True)])
            assert any(n.get('key') == 'thread-search' and n.get('text') == 'lagoon' and n.get('focused') for n in nodes)
            assert any(n.get('key') == 'search-scope-threads' and 'checked' in n.get('states', []) for n in nodes)
            nodes, _ = capture('ctrl-shift-tab', cycle + [key(2.4, 'Tab', ctrl=True, shift=True), key(2.7, 'Tab', ctrl=True, shift=True)])
            assert any('full-width excerpt' in n.get('text', '') for n in nodes)
            print('PASS: Ctrl+Tab and Ctrl+Shift+Tab cycle search scopes while preserving the query and input focus; footer uses Electron-sized keycaps.', flush=True)
            history = [tap(.6, 'sidebar-search'), tap(.95, 'search-scope-messages'), typed(1.2, 'lagoon')]
            nodes, _ = capture('messages', history)
            assert any('full-width excerpt' in n.get('text', '') for n in nodes)
            nodes, _ = capture('opened', history + [key(2.5, 'Enter')], 4)
            assert not any(n.get('key') == 'search-workspace' for n in nodes)
            assert any('quiet lagoon is in this message' in n.get('text', '') for n in nodes)
            print('PASS: published-message search shows full excerpts; Enter renders the chosen Markdown conversation in the same document area.', flush=True)
            nodes, _ = capture('back', history + [key(2.5, 'Enter'), tap(3.2, 'navigate-back')], 4.5)
            assert any(n.get('key') == 'thread-search' and n.get('text') == 'lagoon' for n in nodes)
            assert any(n.get('key') == 'finder-hit-0' for n in nodes)
            nodes, _ = capture('forward', history + [key(2.5, 'Enter'), tap(3.2, 'navigate-back'), tap(4.2, 'search-navigate-forward')], 5.5)
            assert not any(n.get('key') == 'search-workspace' for n in nodes)
            assert any('quiet lagoon is in this message' in n.get('text', '') for n in nodes)
            print('PASS: Back restores the search query/results; Forward returns to the matching conversation.', flush=True)
            opened = [tap(.6, 'thread-0'), tap(1.0, f'composer-{A}'), typed(1.2, 'Preserve my unsent draft'), key(3.4, 'k', ctrl=True)]
            nodes, state = capture('cancel-preserves-draft', opened + [typed(3.8, 'Review'), key(4.6, 'Enter', ctrl=True), key(4.9, 'Escape')], 6)
            saved = json.loads((state / f'drafts/{A}.json').read_text())
            assert saved['data']['text'] == 'Preserve my unsent draft'
            assert not any(n.get('key') == 'search-workspace' for n in nodes)
            assert any(n.get('key') == f'composer-{A}' and n.get('focused') for n in nodes)
            print('PASS: Ctrl+Enter cannot send from search; Escape restores composer focus and the exact saved draft.', flush=True)
            nodes, _ = capture('hidden-sidebar', [key(.6, 'k', ctrl=True), tap(.95, 'search-scope-messages'), typed(1.2, 'lagoon')], hidden=True)
            assert next(n['rect'][2] for n in nodes if n.get('key') == 'sidebar-slot' and 'rect' in n) == 0
            assert next(n['rect'][0] for n in nodes if n.get('key') == 'search-workspace' and 'rect' in n) == 88
            nodes, _ = capture('empty', [tap(.6, 'sidebar-search'), typed(1.0, 'zz-no-matches')])
            assert any(n.get('key') == 'finder-empty' for n in nodes)
            nodes, _ = capture('error', [tap(.6, 'search-titles'), tap(.95, 'search-scope-messages'), typed(1.2, 'offline')])
            assert any(n.get('key') == 'search-error' for n in nodes)
            assert any(n.get('key') == 'search-retry' for n in nodes)
            nodes, _ = capture('narrow', history, size='1120x940')
            assert next(n['rect'][2] for n in nodes if n.get('key') == 'finder-hit-0' and 'rect' in n) > 450
            print('PASS: hidden sidebar stays hidden; empty/error states offer readable recovery without mutations.', flush=True)
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
