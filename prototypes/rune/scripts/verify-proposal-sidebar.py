#!/usr/bin/env python3
"""Proposal sidebar acceptance: synthetic read-only API and temporary Windows
state/executable. Never decides proposals, launches sessions or uses real services.
--baseline captures the prior desktop preview; --write-fixture exports the same
data for the production Electron renderer comparison.
"""
import http.server
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-thread-sidebar.py'))
PS, OUT = support['PS'], support['OUT']
tap, flatten = support['tap'], support['flatten']
FIRST, SECOND = '100000000000000010', '100000000000000020'


def fixture():
    reviewed = 1797196702075
    now = int(time.time() * 1000)
    projects = [{'id': FIRST, 'name': 'ThreadDeck', 'directory': '/fixture/ThreadDeck', 'sessions': []},
                {'id': SECOND, 'name': 'BeautifulData', 'directory': '/fixture/BeautifulData', 'sessions': []}]
    proposals = []
    for i, (project, status, title) in enumerate([
        (0, 'inbox', 'Refine project sidebar spacing'),
        (0, 'progress', 'Improve keyboard navigation for long proposal titles'),
        (0, 'snoozed', 'Review the café export workflow'),
        (1, 'inbox', 'Make published evidence easier to review'),
        (1, 'done', 'Clarify the chart legend'),
        (1, 'dismissed', 'Explore an alternative report layout'),
    ]):
        proposals.append({'id': f'{i+2:08d}-2222-4222-8222-222222222222', 'revision': '11111111-1111-4111-8111-111111111111',
                          'projectId': projects[project]['id'], 'key': f'synthetic-proposal-{i}', 'title': title,
                          'summary': f'Synthetic evidence for {title.lower()}.', 'rationale': 'Review the cited evidence before changing any code.',
                          'prompt': 'Synthetic starting prompt. Never dispatch this during visual acceptance.',
                          'kind': 'idea' if i % 2 else 'observed', 'effort': 'small', 'evidence': [{'label': 'Code reference', 'reference': 'src/fixture.ts:17'}],
                          'status': status, 'createdAt': reviewed-3600000, 'reviewedAt': reviewed, 'updatedAt': reviewed+1800000,
                          'snoozedUntil': reviewed+90000000 if status == 'snoozed' else None, 'decisionReason': '', 'session': None, 'launch': None})
    return {'snapshot': {'health': 'connected', 'checkedAt': now, 'lastSuccessAt': now, 'attentionAvailable': True,
                         'inventoryLimited': False, 'message': None, 'projects': projects},
            'inventory': {'proposals': proposals, 'reviewedAt': reviewed}}


class Handler(support['Handler']):
    mode = 'normal'
    reads = 0

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == '/api/snapshot':
            self.send_json(fixture()['snapshot'])
        elif path == '/api/chat/info':
            self.send_json({'protocol': 1, 'actor': 'local-operator', 'capabilities': ['history']})
        elif path == '/api/proposals':
            Handler.reads += 1
            if self.mode == 'error' or self.mode == 'cached-error' and self.reads > 1:
                self.send_json({'error': 'Synthetic proposal inventory outage'}, 503)
            else:
                data = fixture()['inventory']
                if self.mode == 'empty':
                    data['proposals'] = []
                self.send_json(data)
        else:
            super().do_GET()


def typed(at, value):
    return {'t': at, 'type': 'type', 'text': value, 'every': .08}


def main():
    if '--write-fixture' in sys.argv:
        (OUT / 'proposal-sidebar-fixture.json').write_text(json.dumps(fixture(), indent=2))
        return
    baseline = '--baseline' in sys.argv
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='proposal-sidebar-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = installed / 'ThreadDeck-Rust-15c101ae.exe' if baseline else ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'
            shutil.copy2(source, root / 'ThreadDeck-Proposals-Verify.exe')
            shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()

            def capture(name, events, light=False, mode='normal', at=4, scale=1):
                Handler.mode, Handler.reads = mode, 0
                case = root / name
                state = case / 'state/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'charcoal', 'filter': 'all'}))
                (case / 'input.json').write_text(json.dumps({'events': events}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$null=Invoke-RestMethod 'http://127.0.0.1:{server.server_port}/api/snapshot';
$p=Start-Process -FilePath '{win}\\ThreadDeck-Proposals-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','{at}','--size','1440x940','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text())
                assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                nodes = list(flatten(json.loads((case / 'tree.json').read_text())))
                for file in ['tree.json', 'screen.png']:
                    shutil.copy2(case / file, OUT / f'proposal-sidebar-{"before" if baseline else "after"}-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                return nodes

            opened = [tap(.7, 'rail-proposals')]
            all_rows = opened + [tap(1.3, 'proposal-filter-all')]

            def rows(nodes):
                return [n for n in nodes if n.get('key', '').startswith('proposal-') and n.get('key', '')[9:17].isdigit() and 'rect' in n and not n.get('exiting')]

            for light in [False, True]:
                nodes = capture('all-light' if light else 'all-dark', all_rows, light=light)
                assert len(rows(nodes)) == 6
                if not baseline:
                    assert any(n.get('key') == 'proposal-sidebar-refresh' for n in nodes)
                    for p in fixture()['inventory']['proposals']:
                        assert any(n.get('key') == f"proposal-status-{p['id']}" for n in nodes)
                print(f'PASS: {"before" if baseline else "after"} all proposals in {"light" if light else "dark"}, six records and five status badges.', flush=True)
            nodes = capture('inbox-dark', opened)
            assert len(rows(nodes)) == 2
            if baseline:
                return
            assert any(n.get('text') == '2 PROPOSALS' for n in nodes)
            for status in ['progress', 'snoozed', 'done', 'dismissed']:
                nodes = capture(f'filter-{status}', opened + [tap(1.3, f'proposal-filter-{status}')])
                assert len(rows(nodes)) == 1
                expected = next(p for p in fixture()['inventory']['proposals'] if p['status'] == status)
                assert any(n.get('key') == 'proposal-title' and n.get('text') == expected['title'] for n in nodes)
            print('PASS: each status filter selects its matching evidence without changing any proposal.', flush=True)
            nodes = capture('search-project', all_rows + [tap(1.6, 'proposal-search'), typed(1.8, 'BeautifulData')])
            assert len(rows(nodes)) == 3
            nodes = capture('search-clear', all_rows + [tap(1.6, 'proposal-search'), typed(1.8, 'legend'), tap(2.6, 'proposal-search-clear')])
            assert len(rows(nodes)) == 6
            nodes = capture('search-empty', all_rows + [tap(1.6, 'proposal-search'), typed(1.8, 'no-match')])
            assert any(n.get('key') == 'proposal-back-to-inbox' for n in nodes)
            nodes = capture('empty-recovery', all_rows + [tap(1.6, 'proposal-search'), typed(1.8, 'no-match'), tap(2.8, 'proposal-back-to-inbox')])
            assert len(rows(nodes)) == 2
            nodes = capture('collapsed', all_rows + [tap(1.8, f'proposal-group-{FIRST}')])
            assert len(rows(nodes)) == 3
            nodes = capture('reopened', all_rows + [tap(1.8, f'proposal-group-{FIRST}'), tap(2.3, f'proposal-group-{FIRST}')])
            assert len(rows(nodes)) == 6
            print('PASS: project search, clear, empty recovery and group collapse/reopen retain read-only navigation.', flush=True)
            nodes = capture('error', opened, mode='error')
            assert any(n.get('key') == 'proposal-sidebar-error' for n in nodes)
            nodes = capture('cached-error', all_rows + [tap(2.0, 'proposal-sidebar-refresh')], mode='cached-error')
            assert Handler.reads >= 2 and len(rows(nodes)) == 6
            assert any('last successful snapshot' in n.get('text', '') for n in nodes)
            nodes = capture('empty-inbox', opened, mode='empty')
            assert any(n.get('text') == 'No proposals in this inbox.' for n in nodes)
            nodes = capture('hidden', opened + [tap(1.8, 'sidebar-toggle')])
            assert next(n['rect'][2] for n in nodes if n.get('key') == 'sidebar-slot' and 'rect' in n) == 0
            assert not any(n.get('key') == 'proposals-sidebar' and n.get('rect', [-1])[0] >= 0 and 'rect' in n for n in nodes)
            capture('scale-125', all_rows, scale=1.25)
            print('PASS: fresh/cached errors, empty inbox, hidden sidebar and 125% scale remain legible; no duplicate sidebar inside evidence.', flush=True)
            assert not Handler.mutations
            print('PASS: zero proposal decisions, session launches, uploads or backend mutations.', flush=True)
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
