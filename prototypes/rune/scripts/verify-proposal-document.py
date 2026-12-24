#!/usr/bin/env python3
"""Selected proposal acceptance: synthetic API, temporary Windows state, no writes."""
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
    reviewed = 1797196702075
    projects = [{'id': id, 'name': name, 'directory': '/fixture/' + name, 'sessions': []}
                for id, name in [(FIRST, 'ThreadDeck'), (SECOND, 'BeautifulData')]]
    proposals = []
    for i, (status, title) in enumerate([
        ('inbox', 'Make published evidence easier to review'),
        ('progress', 'Improve keyboard navigation for long proposal titles'),
        ('snoozed', 'Review the café export workflow'),
        ('inbox', 'Keep uncertain session delivery guarded'),
        ('done', 'Clarify the chart legend'),
        ('dismissed', 'Explore an alternative report layout'),
    ]):
        p = {'id': f'{i+2:08d}-2222-4222-8222-222222222222', 'revision': '11111111-1111-4111-8111-111111111111',
             'projectId': projects[i//3]['id'], 'key': f'synthetic-document-{i}', 'title': title,
             'summary': 'Present the supporting evidence clearly so an operator can review the context before starting work.',
             'rationale': 'Evidence should be easy to scan without hiding the original references.\n\nKeep the proposed scope small, verify the cited source, and preserve café and Unicode text.',
             'prompt': 'Inspect the cited evidence before changing any code.\n\nPropose one focused improvement and explain the tradeoffs. Ask before expanding the scope.',
             'kind': 'idea' if i == 5 else 'observed', 'effort': 'explore' if i == 5 else 'small',
             'evidence': [{'label': 'Code reference', 'reference': 'src/proposals/pane.tsx:61'},
                          {'label': 'Published design evidence', 'reference': 'https://example.com/evidence?q=caf%C3%A9#review'}],
             'status': status, 'createdAt': reviewed-3600000, 'reviewedAt': reviewed, 'updatedAt': reviewed+1800000,
             'snoozedUntil': reviewed+90000000 if status == 'snoozed' else None,
             'decisionReason': 'Reviewed by the operator; retain this decision.' if status in ('snoozed', 'done', 'dismissed') else '',
             'session': None, 'launch': None}
        if i in (1, 3, 4):
            operation = f'{i+10:08d}-3333-4333-8333-333333333333'
            session = {'id': f'ses_fixture_{i}', 'threadId': f'10000000000000000{i}'}
            if i != 3:
                p['session'] = session
            p['launch'] = {'id': operation, 'proposalId': p['id'], 'prompt': 'Reviewed submitted prompt. Preserve this exact evidence.',
                           'approach': 'investigate', 'createdAt': reviewed, 'resolvedAt': None,
                           'receipt': {'id': operation, 'state': 'unknown' if i == 3 else 'submitted',
                                       'threadId': None if i == 3 else session['threadId'], 'sessionId': None if i == 3 else session['id'],
                                       'messageIds': [], 'updatedAt': reviewed+1000, 'error': 'Synthetic uncertain delivery; inspect Discord.' if i == 3 else None}}
            p['launch']['receipt'] = {key: value for key, value in p['launch']['receipt'].items() if value is not None}
        proposals.append(p)
    now = int(time.time()*1000)
    return {'snapshot': {'health': 'connected', 'checkedAt': now, 'lastSuccessAt': now, 'attentionAvailable': True,
                         'inventoryLimited': False, 'message': None, 'projects': projects},
            'inventory': {'proposals': proposals, 'reviewedAt': reviewed}}


class Handler(support['SidebarHandler']):
    mode, reads = 'normal', 0

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == '/api/snapshot':
            self.send_json(fixture()['snapshot'])
        elif path == '/api/chat/info':
            self.send_json({'protocol': 1, 'actor': 'local-operator', 'capabilities': ['history', 'schedules-v1']})
        elif path == '/api/schedules':
            data = runpy.run_path(str(ROOT / 'scripts/verify-schedule-ui.py'))['fixture']()['inventory']
            if self.mode == 'discovery':
                data['schedules'][4].update(name='Proposal discovery', prompt='Read routines/daily-proposal-discovery.md')
            self.send_json(data)
        elif path == '/api/proposals':
            Handler.reads += 1
            if self.mode == 'error' or self.mode == 'cached-error' and self.reads > 1:
                self.send_json({'error': 'Synthetic proposal inventory outage'}, 503)
            else:
                data = fixture()['inventory']
                if self.mode in ('empty', 'first', 'discovery'):
                    data['proposals'] = []
                if self.mode == 'first':
                    data['reviewedAt'] = None
                if self.mode == 'unregistered':
                    data['proposals'][0]['projectId'] = '100000000000000099'
                if self.mode == 'long':
                    data['proposals'][0]['title'] = 'Review the full supporting evidence for the café workflow before planning one focused improvement and preserving the existing operator safety boundaries'
                    data['proposals'][0]['evidence'][0]['reference'] = 'src/' + 'very-long-reference-'*50 + 'fixture.ts:123'
                self.send_json(data)
        else:
            super().do_GET()


def main():
    (OUT / 'proposal-document-fixture.json').write_text(json.dumps(fixture(), indent=2))
    if '--write-fixture' in sys.argv:
        return
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='proposal-document-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = Path(os.environ.get('THREADDECK_PROPOSAL_VERIFY_EXE', ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'))
            shutil.copy2(source, root / 'Proposal-Verify.exe')
            shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()

            def capture(name, events=(), light=False, mode='normal', scale=1, size='1440x940'):
                Handler.mode, Handler.reads = mode, 0
                case = root / name
                state = case / 'state/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'charcoal', 'filter': 'all'}))
                opening = [tap(.7, 'rail-proposals')] if size == '1440x940' else [tap(.6, 'workspace-menu'), tap(1.1, 'rail-proposals'), tap(1.7, 'browser-close')]
                (case / 'input.json').write_text(json.dumps({'events': [*opening, *events]}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Proposal-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','4','--size','{size}','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text())
                assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                nodes = list(flatten(json.loads((case / 'tree.json').read_text())))
                for file in ['tree.json', 'screen.png']:
                    shutil.copy2(case / file, OUT / f'proposal-document-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                return nodes

            def has(nodes, key):
                assert any(n.get('key') == key for n in nodes), key

            if '--empty' in sys.argv:
                for i, scene in enumerate(('lost-thread', 'fishing', 'sleep', 'watch')):
                    events = [tap(1.3 + j*.35, key) for j, key in enumerate(['rail-threads', 'rail-proposals'] * i)]
                    nodes = capture(scene, events, light=i%2 == 1, mode='first' if not i else 'empty')
                    art = next(n for n in nodes if n.get('key') == 'proposal-scene-' + scene and 'rect' in n)
                    assert art['rect'][2:] == [320, 192], art['rect']
                    has(nodes, 'proposal-scan')
                    title = 'No new proposals' if i else 'No proposals yet'
                    assert any(n.get('key') == 'proposal-empty-heading' and n.get('text') == title for n in nodes)
                nodes = capture('compact', size='430x900', mode='first')
                has(nodes, 'proposal-browse'); has(nodes, 'proposal-scan')
                nodes = capture('details', [tap(1.7, 'proposal-scan-details')], mode='first')
                has(nodes, 'proposal-scan-dialog'); has(nodes, 'proposal-scan-close')
                nodes = capture('filtered', [tap(1.7, 'proposal-filter-progress')], mode='empty')
                has(nodes, 'proposal-clear-filters'); has(nodes, 'proposal-scene-lost-thread')
                nodes = capture('missing-scan', [tap(1.7, 'proposal-scan')], mode='first')
                has(nodes, 'proposal-scan-error'); has(nodes, 'proposal-open-schedules')
                nodes = capture('handoff', [tap(1.7, 'proposal-scan')], mode='discovery')
                assert any(n.get('key') == 'schedule-title' and n.get('text') == 'Proposal discovery' for n in nodes)
                assert not any(n.get('key') == 'schedule-confirm-cancel' for n in nodes)
                nodes = capture('unavailable', mode='error')
                has(nodes, 'proposal-empty-refresh'); has(nodes, 'proposal-scene-lost-signal')
                print('PASS: 10 Windows DX12 empty proposal scenarios; no mutations.')
                return

            scroll = [{'t': 1.5, 'type': 'wheel', 'key': 'proposals-document', 'dy': -2500}]
            for light in (False, True):
                nodes = capture('light' if light else 'dark', light=light)
                for key in ('proposal-title', 'proposal-summary', 'proposal-facts', 'proposal-rationale', 'proposal-evidence-0', 'proposal-evidence-link-1', 'proposal-instruction'):
                    has(nodes, key)
            nodes = capture('actions', scroll)
            has(nodes, 'proposal-decision-note')
            nodes = capture('launch-review', scroll + [tap(2.3, 'proposal-start-session')])
            has(nodes, 'proposal-launch-prompt')
            note = {'t': 1.9, 'type': 'type', 'text': 'café', 'every': .12}
            nodes = capture('snooze-review', scroll + [tap(1.8, 'proposal-decision-note'), note, tap(3.2, 'proposal-decide-snoozed')])
            has(nodes, 'proposal-edit-reason')
            assert any(n.get('key') == 'proposal-edit-reason' and 'café' in str(n) for n in nodes)
            nodes = capture('dismiss-review', scroll + [tap(2.3, 'proposal-decide-dismissed')])
            has(nodes, 'proposal-decision-dialog')
            nodes = capture('technical-details', scroll + [tap(2.3, 'proposal-details-toggle')])
            has(nodes, 'proposal-details-body')
            for status, decision in [('progress', 'done'), ('snoozed', 'inbox')]:
                nodes = capture('review-' + decision, [tap(1.2, 'proposal-filter-' + status), {'t': 1.6, 'type': 'wheel', 'key': 'proposals-document', 'dy': -2500}, tap(2.3, 'proposal-decide-' + decision)])
                has(nodes, 'proposal-decision-dialog')
            nodes = capture('selection-reset', scroll + [tap(2.3, 'proposal-filter-progress')])
            assert any(n.get('key') == 'proposal-kicker' and 140 <= n.get('rect', [0, -1])[1] < 200 for n in nodes)
            nodes = capture('linked-session-check', [tap(1.2, 'proposal-filter-progress'), {'t': 1.6, 'type': 'wheel', 'key': 'proposals-document', 'dy': -2500}, tap(2.3, 'proposal-open-session')])
            has(nodes, 'proposal-link-error')
            for i in (1, 2, 4, 5):
                status = fixture()['inventory']['proposals'][i]['status']
                nodes = capture(status, [tap(1.3, 'proposal-filter-' + status)])
                assert any(n.get('key') == 'proposal-title' and n.get('text') == fixture()['inventory']['proposals'][i]['title'] for n in nodes)
                if i in (1, 4):
                    has(nodes, 'proposal-session')
            all_rows = [tap(1.2, 'proposal-filter-all')]
            nodes = capture('pending', all_rows + [tap(1.5, 'proposal-' + fixture()['inventory']['proposals'][3]['id']), {'t': 2.0, 'type': 'wheel', 'key': 'proposals-document', 'dy': -2500}])
            has(nodes, 'proposal-check-delivery')
            nodes = capture('pending-blocked', all_rows + [tap(1.5, 'proposal-' + fixture()['inventory']['proposals'][3]['id']), {'t': 2.0, 'type': 'wheel', 'key': 'proposals-document', 'dy': -2500}, tap(2.8, 'proposal-start-session')])
            assert not any(n.get('key') == 'proposal-launch-prompt' for n in nodes)
            nodes = capture('long-evidence', mode='long')
            assert any(n.get('key') == 'proposal-title' and n.get('rect', [0, 0, 0, 0])[3] > 40.5 for n in nodes)
            nodes = capture('unregistered', mode='unregistered')
            has(nodes, 'proposal-unregistered')
            nodes = capture('error', mode='error')
            has(nodes, 'proposals-error')
            nodes = capture('cached-error', [tap(1.7, 'proposals-refresh')], mode='cached-error')
            has(nodes, 'proposals-error'); has(nodes, 'proposal-title')
            nodes = capture('empty', mode='empty')
            has(nodes, 'proposal-document-empty')
            nodes = capture('hidden', [tap(1.8, 'sidebar-toggle')])
            assert next(n['rect'][2] for n in nodes if n.get('key') == 'sidebar-slot' and 'rect' in n) == 0
            capture('scale-125', scale=1.25)
            print('PASS: 24 Windows hardware scenarios; zero proposal decisions, launches or other mutations.', flush=True)
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
