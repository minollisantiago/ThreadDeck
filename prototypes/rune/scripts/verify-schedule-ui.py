#!/usr/bin/env python3
"""Synthetic Windows schedule browsing. Reject every mutation; use temporary state."""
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
import time
import urllib.parse

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-thread-sidebar.py'))
PS, OUT, tap, flatten = (support[k] for k in ('PS', 'OUT', 'tap', 'flatten'))
FIRST, SECOND = '100000000000000010', '100000000000000020'


def fixture():
    projects = [{'id': id, 'name': name, 'directory': '/fixture/' + name, 'sessions': []}
                for id, name in [(FIRST, 'ThreadDeck'), (SECOND, 'BeautifulData')]]
    rows = []
    for i, (project, name, status, kind, zone, when) in enumerate([
        (0, 'Weekly project review', 'planned', 'cron', 'America/Bogota', '2027-01-04T17:00:00Z'),
        (0, 'Release reminder', 'planned', 'at', 'UTC', '2027-01-06T15:00:00Z'),
        (1, 'Nightly test sweep', 'running', 'cron', 'America/New_York', '2027-01-05T02:00:00Z'),
        (1, 'Report notification', 'failed', 'at', 'UTC', '2026-12-12T15:00:00Z'),
        (1, 'Monthly evidence summary', 'planned', 'cron', 'Europe/Berlin', '2027-02-01T08:00:00Z'),
    ]):
        rows.append({'id': i+1, 'projectId': projects[project]['id'], 'name': name, 'status': status,
                     'kind': kind, 'expression': when if kind == 'at' else '0 12 * * 1' if i == 0 else '0 21 * * *',
                     'timezone': zone, 'nextRunAt': when,
                     'prompt': None if i == 3 else 'Review the project’s recent changes and outstanding decisions.\n\nSummarize the evidence, note any risks, and recommend the next small step. Preserve café and Unicode text.',
                     'preview': 'Saved payload preview only', 'threadId': '100000000000000003' if i == 2 else None,
                     'notifyOnly': i in (1, 3), 'agent': 'build' if i == 0 else None,
                     'model': 'openai/gpt-6.1-sol' if i == 0 else None,
                     'preRun': 'git status --short' if i == 0 else None, 'allowConcurrency': i == 2,
                     'lastError': 'Synthetic dispatch error: destination unavailable.' if i == 3 else None,
                     'revision': chr(ord('a') + i)*64, 'editable': status == 'planned'})
    now = int(time.time()*1000)
    return {'snapshot': {'health': 'connected', 'checkedAt': now, 'lastSuccessAt': now,
                         'attentionAvailable': True, 'inventoryLimited': False, 'message': None, 'projects': projects},
            'inventory': {'schedules': rows, 'checkedAt': 1797196702075, 'namesSupported': True}}


class Handler(support['SidebarHandler']):
    mode, reads = 'normal', 0

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == '/api/snapshot':
            self.send_json(fixture()['snapshot'])
        elif path == '/api/chat/info':
            self.send_json({'protocol': 1, 'actor': 'local-operator', 'capabilities': ['schedules-v1', 'schedule-names-v1']})
        elif path == '/api/schedules':
            Handler.reads += 1
            if self.mode == 'error' or self.mode == 'cached-error' and self.reads > 1:
                self.send_json({'error': 'Synthetic schedule inventory outage'}, 503)
            else:
                data = fixture()['inventory']
                if self.mode == 'empty':
                    data['schedules'] = []
                self.send_json(data)
        else:
            super().do_GET()


def main():
    (OUT / 'schedules-ui-fixture.json').write_text(json.dumps(fixture(), indent=2))
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='schedule-ui-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = Path(os.environ.get('THREADDECK_SCHEDULE_VERIFY_EXE', ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'))
            shutil.copy2(source, root / 'Schedule-Verify.exe')
            shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()

            def capture(name, events=(), light=False, mode='normal', scale=1):
                Handler.mode, Handler.reads = mode, 0
                case = root / name
                state = case / 'state/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'charcoal', 'filter': 'all'}))
                (case / 'input.json').write_text(json.dumps({'events': [tap(.7, 'rail-schedules'), *events]}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Schedule-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','4','--size','1440x940','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text())
                assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                nodes = list(flatten(json.loads((case / 'tree.json').read_text())))
                for file in ['tree.json', 'screen.png']:
                    shutil.copy2(case / file, OUT / f'schedule-ui-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                print('PASS: ' + name, flush=True)
                return nodes

            def rows(nodes):
                return [n for n in nodes if n.get('key', '').removeprefix('schedule-').isdigit() and 'rect' in n and not n.get('exiting')]

            if '--locale' in sys.argv:
                stamp = fixture()['inventory']['checkedAt']
                expected = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command',
                    f'[DateTimeOffset]::FromUnixTimeMilliseconds({stamp}).LocalDateTime.ToString("T")'], text=True).strip()
                nodes = capture('error', mode='error')
                assert not any('Last successful refresh:' in str(n.get('text')) for n in nodes)
                nodes = capture('cached-error', [tap(1.8, 'schedules-sidebar-refresh')], mode='cached-error')
                assert len(rows(nodes)) == 5
                assert any(f'Last successful refresh: {expected}. Displayed data may be stale; changes are disabled.' in str(n.get('text')) for n in nodes), expected
                print('PASS: Windows local time on cached failure only; no mutations.')
                return
            for light in (False, True):
                nodes = capture('light' if light else 'dark', light=light)
                assert len(rows(nodes)) == 5
                for key in ('schedule-title', 'schedule-instruction', 'schedule-configuration', 'schedule-prerun-command', 'schedule-next-run'):
                    assert any(n.get('key') == key for n in nodes), key
            for kind, count in [('cron', 3), ('at', 2)]:
                assert len(rows(capture('filter-' + kind, [tap(1.4, 'schedule-filter-' + kind)]))) == count
            typed = {'t': 1.6, 'type': 'type', 'text': 'BeautifulData', 'every': .05}
            assert len(rows(capture('search', [tap(1.3, 'schedule-search'), typed]))) == 3
            assert len(rows(capture('clear', [tap(1.3, 'schedule-search'), typed, tap(2.6, 'schedule-search-clear')]))) == 5
            assert len(rows(capture('collapse', [tap(1.5, 'schedule-group-' + FIRST)]))) == 3
            for id in (2, 3, 4):
                nodes = capture('selected-' + str(id), [tap(1.5, f'schedule-{id}')])
                assert any(n.get('key') == 'schedule-title' and n.get('text') == fixture()['inventory']['schedules'][id-1]['name'] for n in nodes)
            nodes = capture('review-run', [tap(1.5, 'schedule-row-run-1')])
            assert any(n.get('key') == 'schedule-run-shell-warning' for n in nodes)
            nodes = capture('create-project', [tap(1.5, 'schedule-project-add-' + SECOND)])
            assert any(n.get('key') == 'schedule-edit-prompt' for n in nodes)
            scrolled = [{'t': 1.5, 'type': 'wheel', 'key': 'schedules-document', 'dy': -1600}]
            nodes = capture('actions', scrolled)
            assert any(n.get('key') == 'schedule-run' and 141 <= n.get('rect', [0, -1])[1] < 900 for n in nodes)
            nodes = capture('review-delete', scrolled + [tap(2.4, 'schedule-delete')])
            assert any(n.get('key') == 'schedule-confirm-submit' for n in nodes)
            nodes = capture('edit', scrolled + [tap(2.4, 'schedule-edit')])
            assert any(n.get('key') == 'schedule-edit-prompt' for n in nodes)
            nodes = capture('technical-details', scrolled + [tap(2.4, 'schedule-details-toggle')])
            assert any(n.get('key') == 'schedule-details-body' for n in nodes)
            nodes = capture('error', mode='error')
            assert any(n.get('key') == 'schedule-sidebar-error' for n in nodes)
            nodes = capture('cached-error', [tap(1.8, 'schedules-sidebar-refresh')], mode='cached-error')
            assert len(rows(nodes)) == 5 and any(n.get('key') == 'schedules-error' for n in nodes)
            nodes = capture('empty', mode='empty')
            assert any(n.get('key') == 'schedules-empty' for n in nodes)
            nodes = capture('hidden', [tap(1.8, 'sidebar-toggle')])
            assert next(n['rect'][2] for n in nodes if n.get('key') == 'sidebar-slot' and 'rect' in n) == 0
            capture('scale-125', scale=1.25)
            print('PASS: 21 hardware scenarios; zero backend mutations.', flush=True)
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
