#!/usr/bin/env python3
"""Calendar UI acceptance against synthetic reports and refresh jobs."""
from datetime import datetime, timedelta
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
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-thread-sidebar.py'))
PS, OUT, tap, flatten = (support[k] for k in ('PS', 'OUT', 'tap', 'flatten'))
REPORT = '11111111-1111-4111-8111-111111111111'
ZONE = 'America/Bogota'


def request():
    today = datetime.now(ZoneInfo(ZONE)).date()
    start = today - timedelta(days=(today.weekday()+1) % 7)
    return {'from': str(start), 'to': str(start+timedelta(days=6)), 'timezone': ZONE, 'projects': []}


def fixture(req=None):
    req = req or request()
    start = datetime.fromisoformat(req['from']).replace(tzinfo=ZoneInfo(req['timezone']))
    count = (datetime.fromisoformat(req['to'])-datetime.fromisoformat(req['from'])).days+1
    stamp = lambda day, minute: int((start+timedelta(days=day, minutes=minute)).timestamp()*1000)
    usage = {'total': 184200, 'recorded': 12, 'missing': 2, 'input': 9000, 'output': 4200, 'reasoning': 1600, 'cache': {'read': 170000, 'write': 1000}, 'delegated': 3}
    projects = [{'name': name, 'directory': '/fixture/'+name, 'color': color, 'hours': hours, 'sessions': 3, 'usage': usage}
                for name, color, hours in [('ThreadDeck', '#f5a0ba', 4.5), ('BeautifulData', '#9ccfbd', 2.75)]]
    sessions, blocks = [], []
    for i, (day, minute, duration, project, title, linked, lane, lanes) in enumerate([
        (0, 480, 120, 0, 'Review the native Calendar layout', True, 0, 2),
        (0, 540, 60, 1, 'Investigate reporting coverage', False, 1, 2),
        (1, 660, 135, 0, 'Plan the café export workflow', False, 0, 1),
        (2, 540, 45, 1, 'Verify retained activity evidence', True, 0, 1),
        (3, 900, 0, 0, 'Isolated event · duration unknown', False, 0, 1),
        (6, 1410, 30, 1, 'Review the midnight boundary', True, 0, 1),
    ]):
        if day >= count:
            continue
        p = projects[project]
        commits = [{'hash': 'a'*40, 'subject': 'Keep report evidence explicit', 'files': ['src/fixture.ts', 'docs/fixture.md'], 'stats': {'added': 24, 'deleted': 7, 'binary': 0}}] if linked else []
        session = {'id': f'ses_calendar_{i}', 'title': title, 'directory': p['directory'], 'projectDirectory': p['directory'], 'project': p['name'],
                   'guild': '1526236793048141935', 'thread': '100000000000000001', 'models': ['openai/gpt-6.1-sol'],
                   'prompt': 'Inspect the retained evidence before making a change.\nPreserve café and Unicode text.',
                   'outcome': 'Recorded final response with a scoped recommendation. This is not a current completion audit.',
                   'status': 'No final response recorded' if i == 4 else 'Final response', 'color': p['color'], 'estimatedHours': duration/60,
                   'commits': commits, 'possible': [] if linked else [{'hash': 'b'*40, 'subject': 'Possible time-only match', 'files': ['src/other.ts']}], 'usage': usage}
        sessions.append(session)
        blocks.append({'session': session['id'], 'day': day, 'start': stamp(day, minute), 'end': stamp(day, minute+duration),
                       'minute': minute, 'duration': duration, 'lane': lane, 'lanes': lanes, 'usage': usage})
    daily = [2, 2.25, .75, 0, 0, 0, .5][:count]
    data = {'week': req['from'], 'timezone': req['timezone'], 'hours': 5.5, 'daily': daily,
            'dates': [stamp(day, 0) for day in range(count)], 'projects': projects, 'sessions': sessions, 'blocks': blocks,
            'usage': usage, 'dailyUsage': [usage]*count, 'notes': ['Synthetic coverage only. Unavailable Git evidence is not zero.'],
            'method': 'Activity intervals retained from agent events; parallel intervals counted once.',
            'repositoryActivity': [{'directory': p['directory'], 'days': [{'available': day != 3, 'commits': (day+i) % 4, 'files': 2, 'added': 24, 'deleted': 7, 'binary': 0, 'missingStats': 0} for day in range(count)]} for i, p in enumerate(projects)],
            'branches': [{'project': 'ThreadDeck', 'name': 'prototype/rune-client', 'commits': 3}], 'unattributedBranchCommits': 1, 'possibleCommits': 2,
            'inventory': [{'project': p['name'], 'sessions': 3, 'excludedSubagents': 1} for p in projects],
            'summary': {'lines': ['Reviewed interface evidence and planned focused improvements.', 'Research and planning can succeed without commits.'],
                        'followups': [{'id': sessions[0]['id'], 'text': 'Verify the Calendar presentation against retained evidence.'}] if sessions else []}}
    return {'report': {'id': REPORT, 'generatedAt': int(time.time()*1000), 'request': req, 'data': data}, 'refreshing': False, 'error': None}


class Handler(support['SidebarHandler']):
    mode, reads, refreshes = 'normal', 0, 0

    def do_GET(self):
        if self.path == '/api/plugins':
            self.send_json({'plugins': [{'id': 'calendar', 'enabled': True, 'available': True, 'reason': None, 'timezone': ZONE}]})
        else:
            super().do_GET()

    def do_POST(self):
        if self.path == '/api/plugins/calendar/refresh' and self.mode in ('first-open', 'lost-ack', 'stale', 'manual', 'pending', 'reopen'):
            value = json.loads(self.rfile.read(int(self.headers.get('Content-Length', '0'))))
            assert value == request()
            Handler.refreshes += 1
            if self.mode == 'lost-ack':
                return self.send_json({'error': 'Synthetic lost acknowledgement'}, 503)
            if self.mode in ('stale', 'manual', 'pending', 'reopen'):
                return self.send_json(dict(fixture(value), refreshing=True))
            return self.send_json({'report': None, 'refreshing': True, 'error': None})
        if self.path in ('/api/plugins/calendar/read', '/api/plugins/calendar/saved'):
            value = json.loads(self.rfile.read(int(self.headers.get('Content-Length', '0'))))
            Handler.reads += 1
            if self.mode == 'error' or self.mode == 'cached-error' and Handler.reads > 1:
                self.send_json({'error': 'Synthetic Calendar report unavailable'}, 503)
                return
            report = fixture(value if self.path.endswith('/read') else request())
            stale = self.mode == 'stale' or self.mode == 'reopen' and Handler.reads > 1
            if self.mode == 'pending' or stale and not Handler.refreshes:
                report['report']['generatedAt'] -= 300_000
                report['refreshing'] = bool(Handler.refreshes)
            elif self.mode in ('stale', 'manual', 'reopen') and Handler.refreshes:
                report['report']['id'] = '22222222-2222-4222-8222-222222222222'
                report['report']['data']['sessions'][0]['title'] = 'Newly collected activity'
            if self.mode in ('first-open', 'lost-ack') and not Handler.refreshes:
                report['report'] = None
            if self.mode == 'collecting':
                report['refreshing'] = True
            self.send_json(report)
        else:
            super().do_POST()


def main():
    (OUT / 'calendar-ui-fixture.json').write_text(json.dumps(fixture(), indent=2))
    if '--write-fixture' in sys.argv:
        return
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    installed = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        with tempfile.TemporaryDirectory(prefix='calendar-ui-verify-', dir=installed) as tmp:
            root = Path(tmp)
            source = Path(os.environ.get('THREADDECK_CALENDAR_VERIFY_EXE', ROOT / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe'))
            shutil.copy2(source, root / 'Calendar-Verify.exe'); shutil.copy2(installed / 'libunwind.dll', root)
            win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()

            def capture(name, events=(), light=False, mode='normal', scale=1):
                Handler.mode, Handler.reads, Handler.refreshes = mode, 0, 0
                case = root / name; state = case / 'state/ThreadDeckRunePrototype'; state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'light' if light else 'dark', 'dark': 'charcoal', 'filter': 'all'}))
                (case / 'input.json').write_text(json.dumps({'events': [tap(.8, 'rail-plugins'), tap(1.4, 'plugin-calendar-open'), *events]}))
                path = win + '\\' + name
                command = f"""$ErrorActionPreference='Stop';
$env:LOCALAPPDATA='{path}\\state'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{path}\\gpu.json';
$p=Start-Process -FilePath '{win}\\Calendar-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','5','--size','1440x940','--scale','{scale}','--script','{path}\\input.json','--tree','{path}\\tree.json','--snap','{path}\\screen.png') -RedirectStandardError '{path}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
                result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=60)
                assert result.returncode == 0, (result.stdout, result.stderr, (case / 'stderr.log').read_text())
                gpu = json.loads((case / 'gpu.json').read_text()); assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
                nodes = list(flatten(json.loads((case / 'tree.json').read_text())))
                for file in ['tree.json', 'screen.png']: shutil.copy2(case / file, OUT / f'calendar-ui-{name}-{file}')
                assert not Handler.mutations, Handler.mutations
                return nodes

            def has(nodes, key):
                assert any(n.get('key') == key for n in nodes), key

            for mode, events in [('manual', [tap(2.3, 'calendar-collect')]), ('stale', []),
                                 ('reopen', [tap(2, 'rail-threads'), tap(2.6, 'rail-calendar')])]:
                nodes = capture(mode, events, mode=mode)
                has(nodes, 'calendar-block-0')
                assert Handler.refreshes == 1 and Handler.reads == (2 if mode == 'stale' else 3), (mode, Handler.refreshes, Handler.reads)
                assert any(n.get('key') == 'calendar-status' and 'Calendar updated' in n['label'] for n in nodes)
                assert any(n.get('key') == 'calendar-collect' and n.get('focusable') is True for n in nodes)
                assert any('Newly collected activity' in n.get('label', '') for n in nodes)
            nodes = capture('pending', mode='pending')
            assert Handler.refreshes == 1 and Handler.reads >= 2
            has(nodes, 'calendar-block-0')
            assert any(n.get('key') == 'calendar-status' and 'Updating calendar' in n['label'] and 'Collecting' in n['label'] for n in nodes)
            assert any(n.get('key') == 'calendar-collect' and n.get('focusable') is False for n in nodes)
            if '--refresh-only' in sys.argv:
                print('PASS: stale and manual refresh, cached grid, busy and ready indicators, updated events')
                return
            open_dates = [tap(2.0,'calendar-settings'), tap(2.4,'calendar-pick-from')]
            nodes = capture('month', open_dates); has(nodes, 'calendar-month')
            start = datetime.fromisoformat(request()['from'])
            tomorrow = str((start+timedelta(days=1)).date())
            nodes = capture('date-keyboard', open_dates + [{'t':2.8,'type':'key','name':'Right'}, {'t':3.1,'type':'key','name':'Enter'}])
            assert any(n.get('key')=='calendar-from' and n.get('text')==tomorrow for n in nodes)
            nodes = capture('date-pointer',open_dates + [tap(2.9,'calendar-date-'+tomorrow),tap(3.4,'calendar-pick-to'),tap(3.8,'calendar-month-next'),{'t':4.2,'type':'key','name':'Escape'}])
            for key, value in [('calendar-from',tomorrow), ('calendar-to', request()['to'])]:
                assert any(n.get('key')==key and n.get('text')==value for n in nodes)
            assert Handler.reads==1
            if '--dates-only' in sys.argv: return
            hover = [{'t':2.3,'type':'move','key':'calendar-block-0'}]
            nodes = capture('hover', hover); has(nodes, 'calendar-event-preview')
            assert any(n.get('text')=='Confirmed commits' for n in nodes)
            nodes = capture('hover-dismiss', hover+[{'t':3.3,'type':'key','name':'Escape'}])
            assert not any(n.get('key')=='calendar-event-preview' for n in nodes)
            if '--hover-only' in sys.argv: return
            nodes = capture('first-open', mode='first-open')
            assert Handler.refreshes == 1 and Handler.reads >= 2, (Handler.refreshes, Handler.reads)
            has(nodes, 'calendar-block-0')
            nodes = capture('lost-ack', mode='lost-ack'); has(nodes, 'calendar-collection-status')
            assert Handler.refreshes == 1
            if '--first-open' in sys.argv: return
            for light in (False, True):
                nodes = capture('light' if light else 'dark', light=light)
                for key in ('calendar-workspace', 'calendar-timeline', 'calendar-day-0', 'calendar-block-0', 'calendar-summary', 'calendar-repository-table'):
                    has(nodes, key)
            nodes = capture('project-filter', [tap(2.2, 'calendar-summary-project-0')])
            assert not any(n.get('key') == 'calendar-block-1' and not n.get('exiting') for n in nodes)
            nodes = capture('project-clear', [tap(2.2, 'calendar-summary-project-0'), tap(2.9, 'calendar-summary-project-0')])
            has(nodes, 'calendar-block-1')
            nodes = capture('detail', [tap(2.3, 'calendar-block-0')]); has(nodes, 'calendar-detail')
            nodes = capture('unlinked-detail', [tap(2.3, 'calendar-block-1')]); has(nodes, 'calendar-detail-evidence')
            nodes = capture('settings', [tap(2.3, 'calendar-settings')]); has(nodes, 'calendar-from')
            for day in (0, 3):
                nodes = capture('repository-' + str(day), [tap(2.3, f'calendar-repository-0-{day}')]); has(nodes, 'calendar-repository-dialog')
            nodes = capture('tokens', [tap(2.3, 'calendar-token-toggle')]); assert any(n.get('text') == 'Reasoning¹' for n in nodes)
            nodes = capture('coverage', [{'t': 2.0, 'type': 'wheel', 'key': 'calendar-sidebar', 'dy': -4000}, tap(2.8, 'calendar-coverage-toggle')]); has(nodes, 'calendar-coverage')
            nodes = capture('detail-source', [tap(2.3, 'calendar-block-0'), tap(3.0, 'calendar-detail-source-toggle')]); has(nodes, 'calendar-detail-source')
            nodes = capture('detail-close', [tap(2.3, 'calendar-block-0'), tap(3.0, 'calendar-detail-close')]); assert not any(n.get('key') == 'calendar-detail' for n in nodes)
            nodes = capture('linked-session-check', [tap(2.3, 'calendar-block-0'), tap(3.0, 'calendar-open-session')]); has(nodes, 'calendar-detail-error')
            nodes = capture('scroll-read', [{'t': 2.0, 'type': 'wheel', 'key': 'calendar-timeline', 'dy': -200}, tap(2.8, 'calendar-read')]); assert any(n.get('key') == 'calendar-block-0' and n.get('rect', [0, 999])[1] < 100 for n in nodes)
            nodes = capture('saved', [tap(2.0, 'calendar-settings'), tap(2.3, 'calendar-settings-advanced'), tap(2.8, 'calendar-saved-id'), {'t': 3.0, 'paste': REPORT}, tap(3.5, 'calendar-saved-open')]); has(nodes, 'calendar-block-0')
            assert any(n.get('key') == 'calendar-collect' and n.get('focusable') is False for n in nodes)
            nodes = capture('invalid-range', [tap(2.1, 'calendar-settings'), tap(2.5, 'calendar-from'), {'t': 2.7, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True}, {'t': 2.8, 'paste': '2026-02-30'}, tap(3.3, 'calendar-apply')]); has(nodes, 'calendar-settings-error')
            nodes = capture('previous', [tap(2.3, 'calendar-previous')]); has(nodes, 'calendar-block-0')
            nodes = capture('next', [tap(2.3, 'calendar-next')]); has(nodes, 'calendar-block-0')
            nodes = capture('this-week', [tap(2.3, 'calendar-this-week')]); has(nodes, 'calendar-block-0')
            nodes = capture('read', [tap(2.3, 'calendar-read')]); assert Handler.reads >= 2
            nodes = capture('error', mode='error'); has(nodes, 'calendar-error')
            nodes = capture('cached-error', [tap(2.3, 'calendar-read')], mode='cached-error'); has(nodes, 'calendar-error'); has(nodes, 'calendar-block-0')
            nodes = capture('collecting', mode='collecting'); has(nodes, 'calendar-status')
            nodes = capture('hidden', [tap(2.3, 'sidebar-toggle')]); assert next(n['rect'][2] for n in nodes if n.get('key') == 'sidebar-slot' and 'rect' in n) == 0
            capture('scale-125', scale=1.25)
            print('PASS: Windows Calendar scenarios with isolated synthetic collections.', flush=True)
    finally:
        server.shutdown(); server.server_close()


if __name__ == '__main__':
    main()
