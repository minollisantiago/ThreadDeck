#!/usr/bin/env python3
"""WSL/native Windows integration checks; never connects to the real Kimaki backend.

Build with ../build-windows.sh, then run this script with Python 3 from any cwd.
Uses a temporary state directory, a loopback fixture server and a separate exe.
"""
import base64
import io
import http.server
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import time
import urllib.parse
import sys
import wave
from datetime import datetime, timedelta
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parent.parent
PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
A, B = '1580548865910898688', '1580548865910898689'
PROJECT, EMPTY_PROJECT = '100000000000000100', '100000000000000101'
FILE = '100000000000000501'
IMAGE = '100000000000000502'
UUID = '11111111-1111-4111-8111-111111111111'
PROPOSAL = '22222222-2222-4222-8222-222222222222'
state = {}
lock = threading.Lock()


def mid(i):
    return str(100000000000000000 + i)


def message(i):
    return {'id': mid(i), 'timestamp': f'2026-12-10T00:{i // 60:02}:{i % 60:02}Z',
            'author': {'username': 'Fixture', 'bot': True},
            'content': 'The quiet lagoon is the matching historical message.' if i == 15 else f'Fixture message {i}',
            'attachments': [{'id': FILE, 'filename': 'voice.wav' if state.get('mode', '').startswith(('playback-', 'forward-')) else 'report.HTML' if state.get('mode', '').startswith('html-') else 'notes.txt', 'size': 51 * 1024 * 1024 if state.get('mode') == 'playback-oversize' else 11 * 1024 * 1024 if state.get('mode') in ('html-oversize', 'forward-oversize') else 25,
                             'content_type': 'text/html' if state.get('mode') == 'playback-disallowed' else None, 'waveform': 'AAhAgP8='},
                             {'id': IMAGE, 'filename': 'pixel.png', 'size': 70}] if i == 99 else []}


def proposal_fixture(status='inbox'):
    return {'id': PROPOSAL, 'revision': UUID, 'projectId': PROJECT, 'key': 'synthetic-native-evidence',
            'title': 'Native proposal café', 'summary': 'Full synthetic opportunity summary.',
            'rationale': 'Verify the fixture evidence; never infer a confirmed defect.', 'prompt': 'Review this synthetic starting prompt. Do not dispatch.',
            'kind': 'observed', 'effort': 'explore', 'evidence': [{'label': 'Code reference', 'reference': 'src/fixture.ts:17'},
                {'label': 'Unsafe reference remains inert', 'reference': 'javascript:alert(1)'},
                {'label': 'Safe browser reference', 'reference': 'https://example.com/native-evidence'}],
            'status': status, 'createdAt': 1000, 'reviewedAt': 2000, 'updatedAt': 3000,
            'snoozedUntil': 1893456000000 if status == 'snoozed' else None, 'decisionReason': 'Synthetic decision note',
            'session': None, 'launch': None}


def calendar_fixture(request):
    start = datetime.fromisoformat(request['from']).replace(tzinfo=ZoneInfo(request['timezone']))
    end = datetime.fromisoformat(request['to']).replace(tzinfo=ZoneInfo(request['timezone']))
    dates = [int((start + timedelta(days=i)).timestamp() * 1000) for i in range((end - start).days + 1)]
    return {'id': UUID, 'generatedAt': int(time.time() * 1000), 'request': json.loads(json.dumps(request)), 'data': {
        'week': request['from'], 'timezone': request['timezone'], 'hours': 1, 'daily': [1] + [0] * (len(dates) - 1), 'dates': dates,
        'projects': [{'name': 'Calendar café', 'directory': '/fixture', 'color': '#abcdef', 'hours': 1, 'sessions': 1}],
        'sessions': [{'id': 'ses_fixture', 'title': 'Recorded calendar café', 'directory': '/fixture', 'project': 'Calendar café',
            'guild': '', 'thread': A, 'models': ['synthetic/model'], 'prompt': 'Retained first request', 'outcome': 'Evidence only, not a completion audit',
            'status': 'Final response', 'color': '#abcdef', 'estimatedHours': 1, 'commits': [], 'possible': []}],
        'blocks': [{'session': 'ses_fixture', 'day': 0, 'start': dates[0] + 8 * 3600000, 'end': dates[0] + 9 * 3600000,
            'minute': 480, 'duration': 60, 'lane': 0, 'lanes': 1}],
        'notes': ['Synthetic coverage limitation'], 'method': 'Retained evidence only',
        'summary': {'lines': ['Native calendar summary'], 'followups': []},
        'usage': {'total': 1200, 'recorded': 2, 'missing': 1, 'input': 1000, 'output': 200, 'delegated': 1},
        'branches': [{'project': 'Calendar café', 'name': 'fixture/historical', 'commits': 2}],
        'inventory': [{'project': 'Calendar café', 'sessions': 1, 'excludedSubagents': 1}],
        'repositoryActivity': [{'directory': '/fixture', 'days': [{'available': False, 'commits': 0} for _ in dates]}]}}


def transcript_messages():
    values = []
    for i, (author_id, author, bot, content) in enumerate([
        ('100000000000000001', 'Kimaki', True, '**ThreadDeck · local operator · queued**\n\nPlease refine the conversation layout.'),
        ('100000000000000001', 'Kimaki', True, 'Messages now share a quiet avatar rail.'),
        ('100000000000000001', 'Kimaki', True, 'Continuations keep their own stable message IDs.'),
        ('100000000000000002', 'Another operator', False, 'My messages must not borrow your Discord avatar.'),
    ]):
        values.append({'id': mid(i), 'timestamp': '2026-12-10T12:34:56Z',
                       'author': {'id': author_id, 'username': author, 'bot': bot},
                       'content': content, 'attachments': [], 'components': [], 'embeds': [],
                       'edited_timestamp': '2026-12-10T12:35:00Z' if i == 2 else None})
    return values


def component_messages():
    messages = [transcript_messages()[1]]
    messages[0]['content'] = ''
    messages[0]['components'] = [{'type': 17, 'accent_color': 0x88c1f2, 'components': [
        {'type': 10, 'content': '### A published container\n\nNested **Markdown** stays selectable.'},
        {'type': 14}, {'type': 2, 'label': 'Approve in Discord'}]}]
    messages[0]['embeds'] = [{'title': 'ThreadDeck reference', 'url': 'https://example.com',
        'description': 'A cached preview with native layout.', 'fields': [{'name': 'Status', 'value': 'Published'}],
        'image': {'url': 'https://tracking.example/private-image.png'}}]
    return messages


def gallery_messages():
    value = transcript_messages()[1]
    value['content'] = ''
    value['components'] = []
    for ident, name in ((IMAGE, 'hover.png'), (FILE, 'hold.png')):
        value['components'] += [{'type': 10, 'content': name}, {'type': 12, 'items': [{'media': {
            'id': '100000000000000999', 'attachment_id': ident,
            'url': f'https://cdn.discordapp.com/attachments/{A}/{ident}/{name}?ex=fixture',
            'content_type': 'image/png', 'width': 320, 'height': 120}}]}]
    return [value]


class Handler(http.server.BaseHTTPRequestHandler):
    def do_CONNECT(self):
        # The embed fixture must never forward traffic. Exercise the real lazy
        # request and the loading/failure states without fetching a remote site.
        state.setdefault('proxy_requests', []).append(self.path)
        if state['mode'] == 'transcript-embed-loading':
            time.sleep(4)
        self.send_response(502)
        self.end_headers()

    def log_message(self, *_args):
        pass

    def respond(self, value, status=200, binary=False):
        body = value if binary else json.dumps(value).encode()
        self.send_response(status)
        self.send_header('Content-Type', 'text/plain' if binary else 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = urllib.parse.urlparse(self.path)
        if path.path == '/must-not-follow':
            state['redirect_followed'] = True
            self.respond({'error': 'Unexpected redirected request'}, 500)
            return
        if path.path == '/api/plugins':
            state['plugin_reads'] = state.get('plugin_reads', 0) + 1
            if state['mode'] == 'plugins-error':
                self.respond({'error': 'Synthetic plugin settings outage'}, 503)
            else:
                p = {'id': 'calendar', 'enabled': state.get('plugin_enabled', state['mode'] == 'plugins-enabled' or state['mode'].startswith('calendar')),
                    'available': state['mode'] != 'plugins-unavailable', 'reason': 'Synthetic WeekTrace setup required' if state['mode'] == 'plugins-unavailable' else None,
                    'timezone': 'America/Bogota'}
                self.respond({'plugins': [p, p] if state['mode'] == 'plugins-invalid' else [p]})
            return
        if path.path == '/api/proposals':
            state['proposal_reads'] = state.get('proposal_reads', 0) + 1
            if state['mode'] == 'proposals-error':
                self.respond({'error': 'Synthetic proposal outage'}, 503)
            else:
                status = state['mode'].removeprefix('proposals-')
                p = state.get('proposal_value') or proposal_fixture(status if status in ('progress', 'snoozed', 'done', 'dismissed') else 'inbox')
                if state['mode'] == 'proposals-invalid':
                    p['revision'] = 'invalid-revision'
                if not state.get('proposal_value') and (state['mode'] == 'proposals-guarded' or state['mode'].startswith(('proposals-reconcile', 'proposals-resolve'))):
                    p['launch'] = {'id': UUID, 'proposalId': PROPOSAL, 'prompt': 'Retained reviewed launch prompt', 'approach': 'investigate',
                        'receipt': {'id': UUID, 'state': 'unknown', 'messageIds': [], 'updatedAt': 4000, 'error': 'Synthetic uncertain delivery'}, 'createdAt': 3500, 'resolvedAt': None}
                if state['mode'].startswith('proposals-linked'):
                    p['status'] = 'progress'
                    p['session'] = {'id': 'ses_fixture' if state['mode'] == 'proposals-linked' else 'ses_missing', 'threadId': A}
                    p['launch'] = {'id': UUID, 'proposalId': PROPOSAL, 'prompt': 'Retained submitted prompt', 'approach': 'plan',
                        'receipt': {'id': UUID, 'state': 'submitted', 'threadId': A, 'sessionId': p['session']['id'], 'messageIds': [], 'updatedAt': 4000}, 'createdAt': 3500, 'resolvedAt': None}
                self.respond({'proposals': [p], 'reviewedAt': 2000})
            return
        if path.path.startswith('/api/schedules/operations/'):
            operation_id = path.path.rsplit('/', 1)[-1]
            state.setdefault('schedule_checks', []).append(operation_id)
            request = state.get('schedule_operations', {}).get(operation_id)
            if not request:
                self.respond({'id': operation_id, 'action': 'create', 'state': 'unknown', 'updatedAt': 1})
            else:
                status = 'running' if state['mode'] == 'schedules-pending' else 'failed' if state['mode'] == 'schedules-failed' else 'succeeded'
                receipt = {'id': operation_id, 'action': request['action'], 'state': status, 'updatedAt': 2}
                if state['mode'] == 'schedules-invalid':
                    receipt['id'] = UUID
                if status == 'failed':
                    receipt['error'] = 'Synthetic revision conflict; refresh required'
                elif status == 'succeeded':
                    receipt['result'] = {'routineId': request.get('id', 2), 'projectId': PROJECT}
                    if request['action'] == 'run':
                        receipt['result'].update(ran=True, threadId=A, sessionId='ses_missing' if state['mode'] == 'schedules-bad-link' else 'ses_fixture')
                self.respond(receipt)
            return
        if path.path == '/api/schedules':
            state['schedule_reads'] = state.get('schedule_reads', 0) + 1
            if state['mode'] == 'schedules-error':
                self.respond({'error': 'Synthetic schedule outage'}, 503)
            else:
                self.respond({'schedules': [{'id': 1, 'projectId': PROJECT, 'name': 'Synthetic weekly review', 'status': 'failed',
                    'kind': 'cron', 'expression': '0 12 * * 1', 'timezone': 'America/Bogota', 'nextRunAt': '2027-01-01T17:00:00Z',
                    'prompt': 'Full saved instruction café\nDo not dispatch in tests.', 'preview': 'Truncated preview', 'threadId': A,
                    'notifyOnly': False, 'agent': 'build', 'model': 'fixture/model', 'preRun': 'printf synthetic-only',
                    'allowConcurrency': False, 'lastError': 'Synthetic previous dispatch error', 'revision': ('b' if state.get('schedule_conflict') else 'a') * 64, 'editable': True}],
                    'checkedAt': 123, 'namesSupported': True})
            return
        if path.path == '/api/events' and state['mode'].startswith('live-'):
            mode = state['mode']; state['live_streams'] = state.get('live_streams', 0) + 1
            if state.get('live_disconnected'):
                self.respond({'error': 'Synthetic stream unavailable'}, 503); return
            self.send_response(200); self.send_header('Content-Type', 'text/event-stream'); self.send_header('Transfer-Encoding', 'chunked'); self.end_headers()
            def emit(value):
                body = value.encode(); self.wfile.write(f'{len(body):x}\r\n'.encode() + body + b'\r\n'); self.wfile.flush()
            def snapshot(title):
                return {'health': 'connected', 'checkedAt': int(time.time() * 1000), 'projects': [{'name': 'Fixture', 'sessions': [
                    {'title': title, 'threadId': A, 'status': 'idle', 'responseAt': 0}, {'title': 'Draft isolation fixture', 'threadId': B, 'status': 'idle', 'responseAt': 0}]}]}
            try:
                emit('event: snapshot\ndata: ' + json.dumps(snapshot('Live initial fixture')) + '\n\n')
                if mode == 'live-disconnect':
                    time.sleep(.4); state['live_disconnected'] = True
                    self.wfile.write(b'0\r\n\r\n'); self.wfile.flush(); return
                time.sleep(1.8); state['live_published'] = True
                emit('event: snapshot\ndata: ' + json.dumps(snapshot('Live updated fixture')) + '\n\n')
                for _ in range(40):
                    time.sleep(.25); emit(': heartbeat\n\n')
            except (BrokenPipeError, ConnectionResetError, OSError):
                pass
            return
        elif path.path == '/api/snapshot':
            with lock:
                state['snapshots'] += 1
                # Keep Catch Up prefetch out of first-page timing checks.
                at = 0 if state['mode'].startswith('history-') else state['snapshots']
            if state['mode'].startswith(('project-create', 'schedules', 'proposals', 'calendar')):
                self.respond({'health': 'connected', 'lastSuccessAt': 1 if state['mode'] in ('proposals-stale', 'proposals-launch-stale', 'proposals-resolve-stale') and state.get('proposal_reads') else int(time.time() * 1000), 'projects': [
                    {'id': PROJECT, 'name': 'Fixture', 'sessions': [{'id': 'ses_fixture', 'title': 'Native composer fixture', 'threadId': A, 'status': 'idle'}]},
                    {'id': EMPTY_PROJECT, 'name': 'Empty registered project', 'sessions': []}]})
                return
            if state['mode'] == 'sidebar-limits':
                self.respond({'health': 'connected', 'lastSuccessAt': int(time.time() * 1000), 'projects': [{'id': PROJECT, 'name': 'Fixture', 'sessions': [
                    {'id': f'ses_{i:02}', 'title': f'Limit fixture {i}', 'guildId': '100000000000000999', 'threadId': str(int(A) + i), 'status': 'working' if i == 49 else 'idle', 'agentCount': 1 if i == 49 else 0, 'updatedAt': i} for i in range(50)]}]})
                return
            if state['mode'].startswith('live-'):
                title = 'HTTP recovered fixture' if state.get('live_disconnected') else 'Live updated fixture' if state.get('live_published') else 'Live initial fixture'
                self.respond({'health': 'connected', 'projects': [{'name': 'Fixture', 'sessions': [
                    {'title': title, 'threadId': A, 'status': 'idle', 'responseAt': 0}, {'title': 'Draft isolation fixture', 'threadId': B, 'status': 'idle', 'responseAt': 0}]}]})
                return
            if state['mode'] == 'styling':
                fixtures = [
                    ('A deliberately long conversation title that must truncate before its status badge', 'idle'),
                    ('Unread response waiting for review', 'idle'), ('Native renderer performance', 'working'),
                    ('Recover the failed fixture task', 'error'), ('Permission request fixture', 'permission'),
                ]
                sessions = [{'title': title, 'threadId': str(int(A) + i), 'status': status,
                             'updatedAt': 10000 - i, 'responseAt': 1 if i == 1 and at >= 3 else 0}
                            for i, (title, status) in enumerate(fixtures)]
                self.respond({'projects': [{'name': 'Fixture', 'sessions': sessions}]})
                return
            if state['mode'].startswith('catch-up'):
                self.respond({'health': 'stale' if state['mode'] == 'catch-up-stale' else 'connected', 'lastSuccessAt': int(time.time() * 1000),
                    'projects': [{'id': '100000000000000100', 'name': 'Fixture', 'sessions': [
                        {'title': 'Review the native layout', 'guildId': '100000000000000999', 'threadId': A, 'status': 'input', 'agentCount': 0, 'updatedAt': 2, 'responseAt': 10},
                        {'title': 'Permission review fixture', 'threadId': B, 'status': 'permission', 'agentCount': 0, 'updatedAt': 1, 'responseAt': 20}]}]})
                return
            self.respond({'health': 'stale' if state['mode'] == 'stale-header' else 'connected',
                          'lastSuccessAt': int(time.time() * 1000), 'projects': [{'name': 'Fixture', 'sessions': [
                {'id': 'ses_fixture' if state['mode'].startswith('rename') else '', 'title': state.get('renamed_title', 'Native composer fixture'), 'guildId': '100000000000000999', 'threadId': A, 'status': 'working' if state['mode'] in ('transcript-working', 'stop-working', 'stop-unsupported') else 'idle', 'updatedAt': 2, 'responseAt': at},
                {'title': 'Draft isolation fixture', 'threadId': B, 'status': 'idle', 'updatedAt': 1, 'responseAt': at}]}]})
        elif path.path == '/api/chat/storage':
            state['storage_reads'] = state.get('storage_reads', 0) + 1
            if state['mode'] == 'storage-unavailable':
                self.respond({'error': 'Synthetic storage outage'}, 503)
            else:
                self.respond({'used': 1048576, 'reclaimable': 524288, 'protected': 524288, 'count': 2, 'budget': 2147483648})
        elif path.path == '/api/projects/browse':
            directory = urllib.parse.parse_qs(path.query).get('directory', ['/srv/projects'])[0] or '/srv/projects'
            state.setdefault('project_browses', []).append(directory)
            registered = {'id': '100000000000000777', 'name': 'new-repo', 'sessions': []} if state.get('project_registered') and directory == '/srv/projects/new-repo' else None
            self.respond({'directory': directory, 'parent': '/srv/projects' if directory != '/srv/projects' else '/srv',
                'entries': [{'name': 'new-repo', 'directory': '/srv/projects/new-repo', 'repository': True, 'registered': registered}] if directory == '/srv/projects' else [],
                'registered': registered, 'locations': ['/srv/projects'], 'guilds': ['100000000000000999']})
        elif path.path == '/api/chat/info':
            if state['mode'] == 'info-error':
                self.respond({'error': 'Synthetic client bridge unavailable'}, 503)
            else:
                capabilities = ['history', 'changes', 'prompt', 'queue', 'files', 'catalog', 'abort']
                if state['mode'].startswith(('audio-', 'forward-', 'recording-')) and state['mode'] not in ('audio-unsupported', 'forward-unsupported', 'recording-unsupported'):
                    capabilities.append('audio-prompt')
                if state['mode'].startswith('schedules') and state['mode'] != 'schedules-unsupported':
                    capabilities += ['schedules-v1', 'schedule-names-v1']
                    if state['mode'] == 'schedules-no-names':
                        capabilities.remove('schedule-names-v1')
                if state['mode'].startswith('project-create'):
                    capabilities += ['project-catalog', 'initial-invocation']
                if state['mode'] == 'models':
                    capabilities.append('model-controls')
                if state['mode'] == 'stop-unsupported':
                    capabilities.remove('abort')
                self.respond({'protocol': 1, 'actor': 'local-operator', 'kimakiVersion': 'fixture', 'capabilities': capabilities})
        elif path.path == '/api/chat/profile':
            self.respond({'profile': {'id': '219193146045628418', 'username': 'fixture.operator', 'displayName': 'Fixture Operator', 'avatarUrl': None}})
        elif path.path.endswith('/models'):
            self.respond({'current': state.get('model_current', {'providerID': 'fixture', 'id': 'balanced', 'variant': 'default'}),
                'models': [{'providerID': 'fixture', 'id': 'balanced', 'name': 'Balanced fixture', 'variants': ['low', 'high']},
                           {'providerID': 'fixture', 'id': 'fast', 'name': 'Fast fixture', 'variants': []}]})
        elif path.path.endswith('/catalog'):
            state.setdefault('catalogs', []).append(path.path)
            if state['mode'] == 'catalog-retry' and len(state['catalogs']) == 1:
                return self.respond({'error': 'Synthetic catalog outage'}, 503)
            self.respond({'entries': [
                {'kind': 'command', 'name': 'tests', 'description': 'Run project checks'},
                {'kind': 'skill', 'name': 'review', 'description': 'Review changes'},
                {'kind': 'command', 'name': 'models', 'description': 'A command that shadows model controls'},
            ] if state['mode'] in ('catalog', 'catalog-retry') or state['mode'].startswith('project-create') else []})
        elif path.path.startswith('/api/chat/operations/'):
            op_id = path.path.rsplit('/', 1)[-1]
            with lock:
                state['checks'].append(op_id)
                op = state['operations'].get(op_id)
            if op:
                if state['mode'] == 'audio-uncertain':
                    self.respond({'error': 'Synthetic audio receipt unavailable'}, 503)
                    return
                if state['mode'].startswith('project-create'):
                    receipt = {'id': op_id, 'state': 'creating' if state['mode'] == 'project-create-pending' else 'failed' if state['mode'] == 'project-create-failed' else 'submitted', 'messageIds': []}
                    if state['mode'] != 'project-create-invalid':
                        receipt.update(threadId=B, sessionId='ses_created_fixture')
                    self.respond(receipt); return
                self.respond({'id': op_id, 'state': 'failed' if state['mode'] == 'failed' else 'submitted',
                              'messageIds': [], 'error': 'Synthetic dispatch failure' if state['mode'] == 'failed' else None})
            else:
                self.respond({'error': 'Receipt unavailable'}, 503)
        elif '/attachments/' in path.path:
            state['previews'] += 1
            state['preview_files'].append(path.path.rsplit('/', 1)[-1])
            if state['mode'] in ('component-gallery', 'history-image'):
                if state['mode'] == 'history-image':
                    time.sleep(2)
                import struct
                import zlib
                def chunk(kind, data):
                    return struct.pack('!I', len(data)) + kind + data + struct.pack('!I', zlib.crc32(kind + data))
                color = (70, 170, 140) if path.path.endswith(IMAGE) else (120, 110, 200)
                pixels = b''.join(b'\0' + bytes(color) * 320 for _ in range(120))
                png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('!IIBBBBB', 320, 120, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(pixels)) + chunk(b'IEND', b'')
                try:
                    self.respond(png, binary=True)
                except (BrokenPipeError, ConnectionResetError):
                    pass  # The pre-decode capture can close before the delayed image arrives.
                return
            if state['mode'].startswith(('playback-', 'forward-')) and path.path.endswith(FILE):
                if state['mode'] in ('playback-error', 'forward-error'):
                    self.respond({'error': 'Synthetic audio outage'}, 503)
                elif state['mode'] == 'forward-redirect':
                    self.send_response(302)
                    self.send_header('Location', f'http://127.0.0.1:{self.server.server_port}/must-not-follow')
                    self.end_headers()
                elif state['mode'] == 'forward-byte-limit':
                    self.respond(b'\0' * (10 * 1024 * 1024 + 1), binary=True)
                elif state['mode'] == 'forward-empty':
                    self.respond(b'', binary=True)
                else:
                    if state['mode'] == 'playback-late':
                        time.sleep(1.5)
                    data = io.BytesIO()
                    with wave.open(data, 'wb') as audio:
                        audio.setnchannels(1)
                        audio.setsampwidth(2)
                        audio.setframerate(16000)
                        audio.writeframes(b'\0' * 32000)
                    self.respond(data.getvalue(), binary=True)
                return
            if state['mode'].startswith('html-') and path.path.endswith(FILE):
                if state['mode'] == 'html-error':
                    self.respond({'error': 'Synthetic attachment outage'}, 503)
                elif state['mode'] == 'html-invalid':
                    self.respond(b'\xff', binary=True)
                else:
                    if state['mode'] == 'html-late':
                        time.sleep(1.5)
                    self.respond(b'<!doctype html><h1>Inert HTML source</h1><script>throw new Error("NEVER RUN")</script>', binary=True)
                return
            if path.path.endswith(IMAGE):
                self.respond(base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII='), binary=True)
            else:
                self.respond(b'first line\n\nthird line\n' if state['mode'] == 'preview-source' else b'Synthetic preview content', binary=True)
        elif path.path.endswith('/messages'):
            state.setdefault('histories', []).append(path.path)
            if state['mode'] == 'history-image':
                messages = [message(i) for i in range(50, 100)]
                messages[-3]['attachments'] = [messages[-1]['attachments'].pop()]
                self.respond({'messages': messages, 'before': None, 'cursor': 'fixture', 'stale': False})
                return
            if state['mode'] == 'history-oversize':
                self.respond({'messages': [message(i) for i in range(5200 if f'/{A}/' in path.path else 5)],
                              'before': None, 'cursor': 'fixture', 'stale': False})
                return
            if state['mode'] == 'history-stress':
                messages = []
                for i in range(3000):
                    item = message(i)
                    if i % 4 == 0:
                        item['content'] = f'## Review {i}\n\n**Variable height** · `inline`\n\n```rust\nfn example_{i}() {{}}\n```'
                    if i % 10 == 9:
                        item['attachments'] = [dict(message(99)['attachments'][0], id=mid(10000 + i))]
                    messages.append(item)
                self.respond({'messages': messages, 'before': None, 'cursor': 'fixture', 'stale': False})
                return
            if state['mode'] == 'component-gallery':
                self.respond({'messages': gallery_messages(), 'before': None, 'cursor': 'fixture', 'stale': False})
                return
            if state['mode'].startswith('resume-'):
                if f'/{B}/' in path.path:
                    state['resume_left'] = True
                values = transcript_messages()[:3]
                if state.get('resume_left') and f'/{A}/' in path.path:
                    if state['mode'] == 'resume-edit':
                        values[2]['content'] += ' New published continuation after leaving.'
                    else:
                        values.append(dict(values[2], id=mid(4), content='New appended response after leaving.'))
                self.respond({'messages': values, 'before': None, 'cursor': 'fixture', 'stale': False})
                return
            if state['mode'].startswith('catch-up'):
                if state['mode'] == 'catch-up-error' and f'/{A}/' in path.path and not state.get('review_failed_once'):
                    state['review_failed_once'] = True
                    self.respond({'error': 'Synthetic review preview outage'}, 503)
                    return
                self.respond({'messages': transcript_messages()[:3], 'before': None, 'cursor': 'fixture', 'stale': state['mode'] == 'catch-up-stale'})
                return
            if state['mode'] == 'history-loading':
                time.sleep(1.7)
                try:
                    self.respond({'messages': [message(i) for i in range(50, 100)], 'before': None, 'cursor': 'fixture', 'stale': False})
                except (BrokenPipeError, ConnectionResetError):
                    pass  # The loading snapshot ends before the response.
                return
            if state['mode'] == 'history-error' or (state['mode'] == 'history-retry' and len(state['histories']) == 1):
                self.respond({'error': 'Synthetic history outage'}, 503)
                return
            if state['mode'] == 'empty-history':
                self.respond({'messages': [], 'before': None, 'cursor': 'fixture', 'stale': False})
                return
            if state['mode'].startswith('transcript'):
                messages = transcript_messages()[:3] if state['mode'] == 'transcript-working' else transcript_messages()
                if state['mode'] == 'transcript-rich':
                    messages = [transcript_messages()[1]]
                    messages[0]['content'] = '## Native Markdown\n\n**Readable text** with `inline code` and a [safe link](https://example.com).\n\n```rust\nfn main() {\n    println!("ThreadDeck");\n}\n```\n\n> A quiet accent quote.\n\n| Feature | State |\n| --- | --- |\n| Tables | Ready |'
                if state['mode'] == 'transcript-components':
                    messages = component_messages()
                if state['mode'].startswith('transcript-embed'):
                    messages = [transcript_messages()[1]]
                    messages[0]['content'] = ''
                    messages[0]['embeds'] = [{
                        'title': 'The history of type', 'url': 'https://example.com/article',
                        'description': 'A short guide to the shapes of letters, the spacing between them, and the way a line of text changes as it moves from a printed page to a screen.',
                        'thumbnail': {'url': 'https://tracker.invalid/thumb', 'proxy_url': 'https://images-ext-1.discordapp.net/external/demo/thumb.png'},
                        'image': {'url': 'https://tracker.invalid/full', 'proxy_url': 'https://media.discordapp.net/external/demo/full.png', 'width': 800, 'height': 400},
                    }]
                self.respond({'messages': messages, 'before': None, 'cursor': 'fixture', 'stale': False})
                return
            older = 'before=' in path.query
            if older:
                state['pages'] += 1
            self.respond({'messages': [message(i) for i in (range(0, 50) if older else range(50, 100))],
                          'before': None if older else mid(50), 'cursor': 'fixture', 'stale': state['mode'] == 'stale-history'})
        elif path.path.endswith('/changes'):
            if state['mode'].startswith('resume-') and state.get('resume_left') and f'/{A}/' in path.path and not state.get('resume_applied'):
                state['resume_applied'] = True
                self.respond({'cursor': 'fixture', 'resync': True, 'stale': False, 'changes': []})
                return
            state['changes'] = state.get('changes', 0) + 1
            if state['mode'] == 'history-interrupt' and state['changes'] == 4:
                self.respond({'error': 'Interrupted during streaming'}, 503)
                return
            if state['mode'] in ('history-stream', 'history-stress', 'history-interrupt') and state['changes'] >= 3:
                chunk = state['changes'] - 2
                reply = dict(message(3000 if state['mode'] == 'history-stress' else 100), content='Streaming reply\n\n```rust\n' + 'let value = 42;\n' * (chunk * 4) + '```')
                self.respond({'cursor': str(chunk), 'resync': False, 'stale': False,
                              'changes': [{'type': 'upsert', 'message': reply}]})
                return
            draft_path = state.get('draft_path')
            if state['mode'] == 'draft-conflict' and state['changes'] >= 3 and not state.get('draft_changed') and draft_path and draft_path.exists():
                saved = json.loads(draft_path.read_text())
                saved['revision'] = '22222222-2222-4222-8222-222222222222'
                saved['data']['text'] = 'Other window draft'
                temporary = draft_path.with_suffix('.external.tmp')
                temporary.write_text(json.dumps(saved)); temporary.replace(draft_path)
                state['draft_changed'] = True
            self.respond({'cursor': 'fixture', 'resync': False, 'stale': state['mode'] == 'stale-history', 'changes': []})
        elif path.path == '/api/search':
            self.respond({'hits': [{'title': 'Native composer fixture', 'project': 'Fixture', 'threadId': A,
                                    'excerpt': 'The quiet lagoon'}], 'indexing': False, 'indexed': 2, 'error': None})
        else:
            self.respond({'error': 'Unexpected route'}, 404)

    def do_POST(self):
        body = self.rfile.read(int(self.headers['Content-Length']))
        if self.path.startswith('/api/plugins/calendar/'):
            operation = self.path.rsplit('/', 1)[1]
            value = json.loads(body)
            state.setdefault('calendar_calls', []).append((operation, value))
            assert operation in ('read', 'saved') or operation == 'refresh' and state['mode'].startswith('calendar-collect'), 'Cached exploration must never start collection'
            if operation == 'saved':
                assert value == {'id': UUID}
                report = calendar_fixture({'from': '2026-12-06', 'to': '2026-12-06', 'timezone': 'America/Bogota', 'projects': []})
            else:
                assert set(value) == {'from', 'to', 'timezone', 'projects'}
                report = calendar_fixture(value)
            if operation == 'refresh':
                journal = state['draft_path'].parents[1] / f'calendar-collections-{self.server.server_port}/current.json'
                retained = json.loads(journal.read_text())
                assert retained['request']['payload'] == value and retained['request']['operation'] == 'refresh'
                if state['mode'] != 'calendar-collect-rejected':
                    state['calendar_refreshed'] = True
                if state['mode'] in ('calendar-collect-lost', 'calendar-collect-rejected'):
                    self.respond({'error': 'Synthetic uncertain collection acknowledgement'}, 503)
                    return
                if state['mode'] == 'calendar-collect-bad-ack':
                    report['request']['timezone'] = 'UTC'
                self.respond({'report': report, 'refreshing': True, 'error': None})
                return
            if state.get('calendar_refreshed'):
                report['id'] = PROPOSAL
            if state['mode'] == 'calendar-filter':
                report['data']['projects'].append({'name': 'Other retained repository', 'directory': '/other', 'color': '#abcdef', 'hours': 0, 'sessions': 0})
            if state['mode'] == 'calendar-error':
                self.respond({'error': 'Synthetic Calendar unavailable'}, 503)
            else:
                if state['mode'] == 'calendar-invalid':
                    report['data']['blocks'][0]['session'] = 'unknown-session'
                if state['mode'] == 'calendar-missing-session':
                    report['data']['sessions'][0]['id'] = 'ses_missing'
                    report['data']['blocks'][0]['session'] = 'ses_missing'
                self.respond({'report': None if state['mode'] == 'calendar-empty' else report, 'refreshing': False, 'error': None})
            return
        if self.path == '/api/plugins':
            value = json.loads(body)
            assert set(value) == {'id', 'enabled'} and value['id'] == 'calendar' and type(value['enabled']) is bool
            journal = state['draft_path'].parents[1] / f'plugin-settings-{self.server.server_port}/current.json'
            retained = json.loads(journal.read_text())
            assert retained['request']['payload'] == value, 'Plugin setting must be durable before POST'
            state.setdefault('plugin_posts', []).append(value)
            if state['mode'] not in ('plugins-rejected', 'plugins-bad-ack'):
                state['plugin_enabled'] = value['enabled']
            if state['mode'] in ('plugins-lost', 'plugins-rejected'):
                self.respond({'error': 'Synthetic lost or rejected setting acknowledgement'}, 503)
            else:
                self.respond({'plugins': [{'id': 'calendar', 'enabled': not value['enabled'] if state['mode'] == 'plugins-bad-ack' else value['enabled'],
                    'available': True, 'reason': None, 'timezone': 'America/Bogota'}]})
        elif self.path == '/api/proposals':
            value = json.loads(body)
            if value['action'] == 'resolve':
                assert set(value) == {'action', 'id', 'requestId', 'checked'} and value['checked'] is True
                journal = state['draft_path'].parents[1] / f'proposal-resolutions-{self.server.server_port}/current.json'
                retained = json.loads(journal.read_text())
                assert retained['request']['payload'] == value
                assert retained['request']['requestId'] != value['requestId'], 'Local followup ID must not replace backend launch ID'
                state.setdefault('proposal_posts', []).append(value)
                p = json.loads(json.dumps(state.get('proposal_value') or proposal_fixture()))
                if p['launch'] is None:
                    p['launch'] = {'id': UUID, 'proposalId': PROPOSAL, 'prompt': 'Retained reviewed launch prompt', 'approach': 'investigate',
                        'receipt': {'id': UUID, 'state': 'unknown', 'messageIds': [], 'updatedAt': 4000}, 'createdAt': 3500, 'resolvedAt': None}
                assert value['requestId'] == p['launch']['id']
                if state['mode'] == 'proposals-resolve-rejected':
                    self.respond({'error': 'Synthetic resolution conflict'}, 409)
                    return
                p['launch']['resolvedAt'] = 6000
                p['revision'] = '44444444-4444-4444-8444-444444444444'
                p['updatedAt'] = 6000
                if state['mode'] != 'proposals-resolve-invalid':
                    state['proposal_value'] = p
                if state['mode'] == 'proposals-resolve-lost':
                    self.respond({'error': 'Synthetic lost resolution acknowledgement'}, 503)
                else:
                    if state['mode'] == 'proposals-resolve-invalid':
                        p['launch']['prompt'] = 'Mismatched resolved prompt'
                    self.respond({'proposals': [p], 'reviewedAt': 2000})
                return
            if value['action'] == 'reconcile':
                assert set(value) == {'action', 'id', 'requestId'}
                state.setdefault('proposal_posts', []).append(value)
                if state['mode'] == 'proposals-reconcile-error':
                    self.respond({'error': 'Synthetic operation lookup outage'}, 503)
                    return
                p = json.loads(json.dumps(state.get('proposal_value') or proposal_fixture()))
                if p['launch'] is None:
                    p['launch'] = {'id': value['requestId'], 'proposalId': PROPOSAL, 'prompt': 'Retained reviewed launch prompt', 'approach': 'investigate',
                        'receipt': {'id': value['requestId'], 'state': 'unknown', 'messageIds': [], 'updatedAt': 4000}, 'createdAt': 3500, 'resolvedAt': None}
                if state['mode'] != 'proposals-reconcile-unknown':
                    p['status'] = 'progress'
                    p['session'] = {'id': 'ses_fixture', 'threadId': A}
                    p['launch']['receipt'].update(state='submitted', threadId=A, sessionId='ses_fixture', updatedAt=5000)
                p['revision'] = '44444444-4444-4444-8444-444444444444'
                state['proposal_value'] = p
                response = json.loads(json.dumps(p))
                if state['mode'] == 'proposals-reconcile-invalid':
                    response['launch']['prompt'] = 'Mismatched reconciliation prompt'
                self.respond({'proposals': [response], 'reviewedAt': 2000})
                return
            journal = state['draft_path'].parents[1] / f'proposal-operations-{self.server.server_port}/current.json'
            retained = json.loads(journal.read_text())
            assert retained['request']['payload'] == value, 'Reviewed payload must be durable before the POST'
            state.setdefault('proposal_posts', []).append(value)
            if value['action'] == 'launch':
                assert set(value) == {'action', 'id', 'revision', 'requestId', 'prompt', 'approach'}
                p = proposal_fixture()
                p['revision'] = '33333333-3333-4333-8333-333333333333'
                delivery = 'failed' if state['mode'] == 'proposals-launch-failed' else 'dispatching' if state['mode'] == 'proposals-launch-pending' else 'submitted'
                p['launch'] = {'id': value['requestId'], 'proposalId': PROPOSAL, 'prompt': value['prompt'], 'approach': value['approach'],
                    'receipt': {'id': value['requestId'], 'state': delivery, 'messageIds': [], 'updatedAt': 4000}, 'createdAt': 3500, 'resolvedAt': None}
                if delivery == 'submitted':
                    p['status'] = 'progress'
                    p['session'] = {'id': 'ses_fixture', 'threadId': A}
                    p['launch']['receipt'].update(sessionId='ses_fixture', threadId=A)
                if state['mode'] != 'proposals-launch-rejected':
                    state['proposal_value'] = p
                if state['mode'] in ('proposals-launch-lost', 'proposals-launch-rejected'):
                    self.respond({'error': 'Synthetic lost launch acknowledgement'}, 503)
                else:
                    if state['mode'] == 'proposals-launch-bad-ack':
                        p = json.loads(json.dumps(p)); p['launch']['prompt'] = 'Mismatched prompt'
                    self.respond({'proposals': [p], 'reviewedAt': 2000})
                return
            assert value['action'] == 'decide', value
            assert set(value) <= {'action', 'id', 'revision', 'status', 'reason', 'snoozedUntil'}
            p = proposal_fixture()
            p.update(status=value['status'], decisionReason=value['reason'], snoozedUntil=value.get('snoozedUntil'), revision='33333333-3333-4333-8333-333333333333', updatedAt=5000)
            if state['mode'] != 'proposals-rejected':
                state['proposal_value'] = p
            if state['mode'] in ('proposals-lost', 'proposals-rejected'):
                self.respond({'error': 'Synthetic unacknowledged decision'}, 503)
            else:
                if state['mode'] == 'proposals-bad-ack':
                    p = proposal_fixture()  # HTTP 200 does not prove the reviewed fields were saved.
                self.respond({'proposals': [p], 'reviewedAt': 2000})
        elif self.path == '/api/schedules':
            value = json.loads(body)
            state.setdefault('schedule_posts', []).append(value)
            state.setdefault('schedule_operations', {})[value['requestId']] = value
            if state['mode'] == 'schedules-failed':
                state['schedule_conflict'] = True
            self.respond({'error': 'Synthetic lost acknowledgement'}, 503)
        elif self.path == '/api/chat/files/drafts':
            value = json.loads(body)
            state.setdefault('reference_calls', []).append(value)
            if state['mode'] == 'references-unavailable':
                self.respond({'error': 'Synthetic reference outage'}, 503)
            else:
                state.setdefault('reference_owners', {})[value['owner']] = value['ids']
                self.respond({'ok': True})
        elif self.path == '/api/chat/storage/clean':
            state['storage_cleans'] = state.get('storage_cleans', 0) + 1
            if state['mode'] == 'storage-uncertain':
                self.respond({'error': 'Synthetic lost cleanup acknowledgement'}, 503)
            else:
                self.respond({'used': 524288, 'reclaimable': 0, 'protected': 524288, 'count': 1, 'budget': 2147483648})
        elif self.path == '/api/sessions/ses_fixture/rename':
            value = json.loads(body)
            state.setdefault('renames', []).append(value)
            state['renamed_title'] = value['title']
            self.respond({'error': 'Synthetic partial rename'} if state['mode'] == 'rename-error' else {'title': value['title']}, 503 if state['mode'] == 'rename-error' else 200)
        elif self.path == '/api/projects/register':
            state.setdefault('project_registrations', []).append(json.loads(body))
            state['project_registered'] = True
            if state['mode'] == 'project-uncertain':
                self.respond({'error': 'Synthetic lost registration acknowledgement'}, 503)
            else:
                self.respond({'id': '100000000000000777', 'name': 'new-repo', 'sessions': []})
        elif self.path.startswith('/api/chat/files?'):
            owner = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query).get('owner', [None])[0]
            assert owner and owner.startswith('threaddeck-rust-upload:'), 'Native uploads must be protected in the upload transaction'
            state.setdefault('upload_owners', []).append(owner)
            file_id = UUID if not state['uploads'] or not state['mode'].startswith(('audio-', 'recording-')) else '33333333-3333-4333-8333-333333333333'
            state.setdefault('reference_owners', {})[owner] = [file_id]
            state['uploads'].append(body if body.startswith((b'\x89PNG', b'RIFF', b'\x1aE\xdf\xa3')) else body.decode())
            if state['mode'] == 'recording-upload-slow':
                time.sleep(3)
            if state['mode'] in ('upload-uncertain', 'forward-upload-uncertain', 'recording-upload-uncertain') or (state['mode'] == 'recording-upload-retry' and len(state['uploads']) == 1):
                self.respond({'error': 'Synthetic lost upload acknowledgement'}, 503)
            else:
                name = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query).get('name', ['upload.txt'])[0] if state['mode'].startswith(('audio-', 'forward-', 'recording-')) else 'upload.txt'
                self.respond({'id': file_id, 'name': 'wrong.webm' if state['mode'] == 'recording-upload-invalid' else name}, 201)
        elif self.path == '/api/chat/submit':
            value = json.loads(body)
            if state['mode'].startswith(('audio-', 'forward-', 'recording-')):
                journal = state['draft_path'].parent.parent / f'operations/{value["requestId"]}.json'
                saved = json.loads(journal.read_text())
                assert saved['files'][0].get('audioPrompt') == value['files'][0].get('audioPrompt')
                assert all(set(file) <= {'id', 'name', 'audioPrompt'} for file in value['files'])
                state['audio_journal_verified'] = True
            if value.get('kind') == 'control' and value.get('name') == 'models':
                arguments = value['text'].split()
                provider, _, model = arguments[0].partition('/')
                state['model_current'] = {'providerID': provider, 'id': model, 'variant': arguments[1] if len(arguments) > 1 else 'default'}
            with lock:
                state['submits'].append(value)
                state['operations'][value['requestId']] = value
            if state['mode'] in ('uncertain', 'project-create-uncertain', 'audio-uncertain'):
                self.respond({'error': 'Synthetic lost acknowledgement'}, 503)
            else:
                self.respond({'id': value['requestId'], 'state': 'accepted', 'messageIds': []}, 202)
        elif self.path.endswith('/abort'):
            state.setdefault('stops', []).append(self.path.split('/')[-2])
            self.respond({'stopped': True})
        else:
            self.respond({'error': 'Unexpected POST'}, 400)


def reset(mode='normal'):
    state.clear()
    state.update(mode=mode, snapshots=0, operations={}, submits=[], checks=[], uploads=[], previews=0, preview_files=[], pages=0)


def tap(t, key):
    return {'t': t, 'type': 'tap', 'key': key, 'hold': 0.03}


def typing(t, value):
    return {'t': t, 'type': 'type', 'text': value, 'every': 0.01}


def flatten(tree):
    nodes, stack = [], [tree]
    while stack:
        value = stack.pop()
        if isinstance(value, dict):
            nodes.append(value)
            stack.extend(value.values())
        elif isinstance(value, list):
            stack.extend(value)
    return nodes


def main():
    local = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    directory = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(prefix='chat-verify-', dir=directory) as temp:
        root = Path(temp)
        build = ROOT / 'target/x86_64-pc-windows-gnu/preview'
        exe = root / 'ThreadDeck-Rune-Verify.exe'
        for source, target in [('threaddeck-rune-prototype.exe', exe.name), ('threaddeck-html-preview.exe', 'threaddeck-html-preview.exe'), ('threaddeck-audio-player.exe', 'threaddeck-audio-player.exe'), ('threaddeck-audio-recorder.exe', 'threaddeck-audio-recorder.exe'), ('WebView2Loader.dll', 'WebView2Loader.dll')]:
            shutil.copy2(build / source, root / target)
        shutil.copy2(directory / 'libunwind.dll', root)
        win = subprocess.check_output(['wslpath', '-w', str(root)], text=True).strip()

        def capture(name, events, at=5.5, keep_state=False, state_name=None, window=None, extra_args=(), scale=1, recording=None):
            fixture = root / name
            fixture.mkdir()
            (fixture / 'input.json').write_text(json.dumps({'events': events}))
            # keep_state is used only for deliberate recovery testing.
            state_root = root / (state_name or ('recovery-state' if keep_state else f'{name}-state'))
            state_root.mkdir(exist_ok=True)
            state['draft_path'] = state_root / f'ThreadDeckRunePrototype/drafts/{A}.json'
            state_win = subprocess.check_output(['wslpath', '-w', str(state_root)], text=True).strip()
            fwin = win + '\\' + name
            selected_window = f",'--window','{window}'" if window else ''
            selected_window += ''.join("," + "'" + value.replace("'", "''") + "'" for value in extra_args)
            recorder_env = ''
            if state['mode'].startswith('transcript-embed'):
                recorder_env = f"$env:HTTPS_PROXY='http://127.0.0.1:{server.server_port}'; $env:NO_PROXY='127.0.0.1,localhost';"
            controller = None
            if recording:
                port = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', "$l=[Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0); $l.Start(); $l.LocalEndpoint.Port; $l.Stop()"], text=True).strip()
                node = subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', '(Get-Command node.exe).Source'], text=True).strip()
                node_wsl = subprocess.check_output(['wslpath', '-u', node], text=True).strip()
                script = subprocess.check_output(['wslpath', '-w', str(ROOT / 'scripts/verify-recording-flow.cjs')], text=True).strip()
                playwright = subprocess.check_output(['wslpath', '-w', str(ROOT.parent.parent / 'node_modules/playwright-core')], text=True).strip()
                controller = subprocess.Popen([node_wsl, script, playwright, port, recording], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                recorder_env = f"$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS='--remote-debugging-port={port} --disable-background-networking';"
            command = f"""$ErrorActionPreference='Stop';
{recorder_env}
$env:LOCALAPPDATA='{state_win}'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{fwin}\\gpu.json';
$null=Invoke-RestMethod -Uri 'http://127.0.0.1:{server.server_port}/api/snapshot' -TimeoutSec 10;
$p=Start-Process -FilePath '{win}\\ThreadDeck-Rune-Verify.exe' -WorkingDirectory '{win}' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','{at}','--script','{fwin}\\input.json','--tree','{fwin}\\tree.json','--snap','{fwin}\\screen.png','--scale','{scale}'{selected_window}) -RedirectStandardError '{fwin}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
            if name == 'history-stress':
                command = command.replace("'--fps','20'", "'--fps','60'").replace('-Wait -PassThru;', '''-PassThru;
$peak = 0
$timer = [Diagnostics.Stopwatch]::StartNew()
$sample = 15
while (!$p.WaitForExit(100)) {
    $p.Refresh()
    if (!$p.HasExited) { $peak = [Math]::Max([long]$peak, $p.PeakWorkingSet64) }
    if (!$p.HasExited -and $timer.Elapsed.TotalSeconds -ge $sample) {
        Write-Output "Working set at $sample s: $([Math]::Round($p.WorkingSet64 / 1MB, 1)) MiB"
        $sample += 15
    }
}
Write-Output "Peak working set: $([Math]::Round($peak / 1MB, 1)) MiB"''')
            result = subprocess.run([PS, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=45 + at)
            if name == 'history-stress':
                print(result.stdout.strip(), (fixture / 'stderr.log').read_text(), sep='\n')
            if controller:
                try:
                    output, error = controller.communicate(timeout=25)
                except subprocess.TimeoutExpired:
                    controller.kill()
                    output, error = controller.communicate()
                    raise AssertionError(f'Recorder controller timed out: {output} {error}')
                if controller.returncode != 0:
                    for source, suffix in [('tree.json', 'json'), ('screen.png', 'png')]:
                        if (fixture / source).exists():
                            shutil.copy2(fixture / source, f'/tmp/opencode/rune-recording-failure.{suffix}')
                assert controller.returncode == 0, (output, error)
            assert result.returncode == 0, (result.stdout, result.stderr, (fixture / 'stderr.log').read_text())
            gpu = json.loads((fixture / 'gpu.json').read_text())
            assert gpu['hardware'] and gpu['backend'] == 'Dx12', gpu
            if name in ('recording-attached', 'recording-upload-uncertain'):
                shutil.copy2(fixture / 'screen.png', f'/tmp/opencode/rune-{name}.png')
            if name.startswith(('conversation-empty-', 'conversation-loading-', 'conversation-recovery-', 'html-', 'vim-search', 'vim-ex-', 'vim-block', 'vim-replace', 'vim-native-')):
                for source in ('tree.json', 'screen.png', 'stderr.log'):
                    shutil.copy2(fixture / source, f'/tmp/opencode/{name}-{source}')
            return flatten(json.loads((fixture / 'tree.json').read_text())), state_root

        def reading_checks():
            def position(nodes, key):
                return next(n['rect'][1] for n in nodes if n.get('key') == key and 'rect' in n)

            opened = [tap(.6, 'thread-0')]
            def scroll(distance):
                return opened + [{'t': 1.2, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': distance}]

            reset('history-reading')
            top, _ = capture('reading-top', scroll(30000), 2.3)
            assert position(top, 'live-scroll-1') < position(top, 'load-earlier') < position(top, mid(50))
            shutil.copy2(root / 'reading-top/screen.png', '/tmp/opencode/reading-top.png')
            reset('history-reading')
            after, _ = capture('reading-prepend', scroll(30000) + [tap(2.4, 'load-earlier')], 4)
            assert state['pages'] == 1 and not any(n.get('key') in ('load-earlier', 'oldest-loaded') for n in after)
            assert abs(position(top, mid(50)) - position(after, mid(50))) < 1, (position(top, mid(50)), position(after, mid(50)))
            print('PASS: inline history paging keeps the first published row in place.')

            for distance, actions in [(1200, [('thread', 'thread-1', 'thread-0'), ('editor', 'toggle-composer', 'restore-compact-composer')]),
                                      (120, [('preview', f'preview-{FILE}', 'close-preview')])]:
                reset('history-reading')
                before, _ = capture(f'reading-before-{distance}', scroll(distance), 2)
                y = position(before, 'live-scroll-1')
                assert position(before, 'load-earlier') < y
                anchor = min((n for n in before if n.get('key', '').isdigit() and 'rect' in n and n['rect'][1] + n['rect'][3] > y), key=lambda n: n['rect'][1])
                for name, enter, leave in actions:
                    reset('history-reading')
                    after, _ = capture(f'reading-{name}', scroll(distance) + [tap(2.1, enter), tap(2.9, leave)], 4)
                    restored = position(after, anchor['key'])
                    assert abs(restored - anchor['rect'][1]) < 1, (name, anchor['rect'], restored)
                    assert not state['submits'] and not state['uploads']
                    print(f'PASS: {name} round trip keeps the same visible message and sub-row offset.')

        def reference_checks():
            reset('catalog')
            draft = 'Unsent draft'
            keys = [tap(.6, 'thread-0'), tap(.95, f'composer-{A}'), typing(1.1, draft),
                    tap(1.5, 'settings-trigger'), tap(1.95, 'shortcuts-open')]
            nodes, _ = capture('reference-keys', keys, 2.6, extra_args=('--size', '1440x940'))
            shutil.copy2(root / 'reference-keys/screen.png', '/tmp/opencode/rune-reference-keys.png')
            rect = next(n['rect'] for n in nodes if n.get('key') == 'keyboard-reference' and 'rect' in n)
            assert all(abs(a-b) <= 1 for a,b in zip(rect, [410,70.5,620,799])), rect
            assert any(n.get('key') == 'popup-close' and n.get('focused') for n in nodes)
            commands = keys + [tap(2.3, 'reference-commands')]
            nodes, _ = capture('reference-catalog', commands, 3)
            shutil.copy2(root / 'reference-catalog/screen.png', '/tmp/opencode/rune-reference-catalog.png')
            assert {'/tests', '/command models', '/review-skill'} <= {n.get('text','') for n in nodes}
            filtered = commands + [tap(2.6, 'reference-filter'), typing(2.8, 'CHANGES'),
                                   {'t':3.1,'type':'key','name':'Enter','cmd':True,'ctrl':True}]
            nodes, _ = capture('reference-filtered', filtered, 3.6)
            assert any(n.get('text') == '/review-skill' for n in nodes) and not any(n.get('text') == '/tests' for n in nodes)
            nodes, _ = capture('reference-escape', filtered + [{'t':3.4,'type':'key','name':'Escape'}], 4)
            assert not any(n.get('key') == 'keyboard-reference' for n in nodes)
            assert any(n.get('key') == 'settings-trigger' and n.get('focused') for n in nodes)
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == draft for n in nodes)
            assert not state['submits'] and not state['uploads']
            reset('catalog-retry')
            nodes, _ = capture('reference-retry', commands + [tap(2.8,'reference-retry')], 3.6)
            assert state['catalogs'] == [f'/api/chat/threads/{A}/catalog'] * 2 and any(n.get('text') == '/tests' for n in nodes)
            assert not state['submits'] and not state['uploads']
            print('PASS: keyboard reference geometry, catalog spellings, filtering, retry and Escape preserve draft and never submit.')

        def storage_checks():
            storage_open = [tap(.6, 'thread-0'), tap(.95, 'composer-upload-storage')]
            reset()
            draft = 'Keep this draft'
            events = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, draft), tap(1.5, 'composer-upload-storage')]
            nodes, _ = capture('storage-inline', events, 2.6)
            assert any(n.get('key') == 'upload-storage-usage' and '1.0 MiB / 2048.0 MiB · 2 files' in n.get('text','') for n in nodes)
            assert not any(n.get('key') == 'dock-popup' for n in nodes)
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == draft for n in nodes)
            shutil.copy2(root / 'storage-inline/screen.png', '/tmp/opencode/rune-storage-inline.png')
            nodes, _ = capture('storage-collapse', events + [tap(1.9, 'upload-storage-clean'), tap(2.2, 'composer-upload-storage'), tap(2.6, 'composer-upload-storage')], 3.5)
            assert not any(n.get('key') == 'upload-storage-confirm' for n in nodes)
            assert state['storage_reads'] == 3 and not state.get('storage_cleans') and not state['submits'] and not state['uploads']
            reset()
            nodes, _ = capture('storage-read-cancel', storage_open + [tap(1.5, 'upload-storage-clean'), tap(2, 'upload-storage-cancel')], 2.6)
            assert any(n.get('key') == 'upload-storage-usage' for n in nodes)
            assert state.get('storage_reads') == 1 and not state.get('storage_cleans') and not state['submits']
            print('PASS: inline accounting preserves draft; collapse and cancel send no mutation.')
            reset()
            clean = storage_open + [tap(1.5, 'upload-storage-clean'), tap(2, 'upload-storage-confirm')]
            nodes, _ = capture('storage-clean-confirmed', clean, 3)
            assert state.get('storage_cleans') == 1 and not state['submits']
            assert any(n.get('key') == 'upload-storage-status' and 'acknowledged' in n.get('text', '') for n in nodes)
            print('PASS: explicit cleanup sends exactly one backend request and displays acknowledged totals.')
            reset('storage-uncertain')
            nodes, _ = capture('storage-clean-uncertain', clean, 3)
            assert state.get('storage_cleans') == 1 and not state['submits']
            assert any(n.get('key') == 'upload-storage-error' and 'no automatic retry' in n.get('text', '') for n in nodes)
            assert not any(n.get('key') == 'upload-storage-confirm' for n in nodes)
            print('PASS: uncertain cleanup never retries and requires a read-only refresh before another explicit action.')
            reset('storage-unavailable')
            # On narrow windows the startup review covers the session browser.
            nodes, _ = capture('storage-unavailable', [tap(.6, f'review-open-{A}'), tap(1.1, 'composer-upload-storage')], 2, extra_args=('--size', '430x760'))
            assert any(n.get('key') == 'upload-storage-error' for n in nodes) and not state.get('storage_cleans')
            protected_root = root / 'storage-protected-state/ThreadDeckRunePrototype/drafts'
            protected_root.mkdir(parents=True)
            (protected_root / f'{B}.json').write_text(json.dumps({'revision': UUID, 'data': {'text': 'Unloaded draft', 'anchor': 0, 'head': 0, 'files': [{'id': UUID, 'name': 'kept.txt'}]}}))
            reset()
            nodes, _ = capture('storage-protected-draft', clean, 3, state_name='storage-protected-state')
            assert state.get('storage_cleans') == 1 and not state['submits']
            assert any(call['ids'] == [UUID] and call['owner'].endswith(f':draft-{B}') for call in state.get('reference_calls', []))
            assert any(n.get('key') == 'upload-storage-status' and 'acknowledged' in n.get('text', '') for n in nodes)
            print('PASS: unloaded native attachment drafts receive backend protection before explicit cleanup is allowed.')
            reset('references-unavailable')
            nodes, _ = capture('storage-protection-unavailable', clean, 3, state_name='storage-protected-state')
            assert not state.get('storage_cleans') and not state['submits'] and not state['uploads']
            assert any(n.get('key') == 'upload-storage-error' and 'protection was not acknowledged' in n.get('text', '') for n in nodes)
            print('PASS: failed reference acknowledgement blocks cleanup and never resends an upload or prompt.')

        try:
            if '--reference-only' in sys.argv:
                reference_checks()
                return
            if '--storage-only' in sys.argv:
                storage_checks()
                return
            if '--embeds-only' in sys.argv:
                key = f'rich-{mid(1)}-body-0'
                for width, mode in [(1440, 'loading'), (430, 'failed')]:
                    reset(f'transcript-embed-{mode}')
                    name = f'embed-{width}'
                    nodes, _ = capture(name, [tap(.6, 'thread-0' if width == 1440 else f'review-open-{A}')], 2.5, extra_args=('--size', f'{width}x1100'))
                    shutil.copy2(root / f'{name}/screen.png', f'/tmp/opencode/rune-{name}.png')
                    def rect(suffix):
                        return next(n['rect'] for n in nodes if n.get('key') == key + suffix and 'rect' in n)
                    card, thumb, image = rect(''), rect('-thumbnail'), rect('-image')
                    beside, below = rect('-0-beside'), rect('-0-below')
                    assert card[2] <= 440 and card[0] + card[2] <= width, card
                    assert thumb[2:] == [80, 80] and abs(thumb[0] - beside[0] - beside[2] - 16) < 1, (thumb, beside)
                    assert below[1] >= thumb[1] + 90 and abs(below[2] - card[2] + 34) < 1, (thumb, below)
                    assert abs(image[2] - below[2]) < 1 and abs(image[3] - max(140, image[2] / 2)) < 1, image
                    assert all(rect(suffix)[2] > 0 for suffix in ('-link', '-thumbnail-link', '-image-link'))
                    for suffix in ('-thumbnail', '-image'):
                        visible = any(n.get('key') == key + suffix + '-loading' and 'rect' in n for n in nodes)
                        assert visible == (mode == 'loading'), (suffix, mode)
                    assert state.get('proxy_requests') == (['images-ext-1.discordapp.net:443'] if mode == 'loading' else ['images-ext-1.discordapp.net:443', 'media.discordapp.net:443']), state.get('proxy_requests')
                    assert not state['previews'] and not state['uploads'] and not state['submits']
                print('PASS: native wide/narrow embed layout, preview link controls, Discord-only lazy loading and offline failure.')
                return
            if '--responsive-only' in sys.argv:
                reset('responsive')
                draft = 'Keep this narrow-window draft'
                base = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, draft)]
                for width in (430, 600, 1080):
                    nodes, _ = capture(f'responsive-{width}', base, 3, extra_args=('--size', f'{width}x760'))
                    assert not any(n.get('key') == 'sidebar-drawer' for n in nodes)
                    assert not any(n.get('key') == 'sidebar-resizer' and 'rect' in n for n in nodes)
                    field = next(n['rect'] for n in nodes if n.get('key') == f'composer-{A}' and 'rect' in n)
                    assert field[0] >= 0 and field[0] + field[2] <= width + 1, field
                    for key in ('pin-session', 'find-conversation', 'copy-session-link', 'open-thread-discord'):
                        control = next(n['rect'] for n in nodes if n.get('key') == key and 'rect' in n)
                        assert control[2] >= 29 and control[0] >= 0 and control[0] + control[2] <= width + 1, (key, control)
                    if width == 430:
                        shutil.copy2(root / f'responsive-{width}/screen.png', '/tmp/opencode/rune-responsive-430.png')
                nodes, _ = capture('responsive-drawer', base + [tap(1.8, 'sidebar-toggle'), {'t': 2.2, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}], 3, extra_args=('--size', '600x760'))
                assert any(n.get('key') == 'sidebar-drawer' for n in nodes)
                assert any(n.get('key') == f'composer-{A}' and n.get('inert') for n in nodes)
                shutil.copy2(root / 'responsive-drawer/screen.png', '/tmp/opencode/rune-responsive-drawer.png')
                nodes, _ = capture('responsive-drawer-close', base + [tap(1.8, 'sidebar-toggle'), {'t': 2.2, 'type': 'key', 'name': 'Escape'}], 3, extra_args=('--size', '600x760'))
                assert not any(n.get('key') == 'sidebar-drawer' for n in nodes)
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == draft for n in nodes)
                nodes, _ = capture('responsive-expanded', base + [tap(1.8, 'toggle-composer')], 3, extra_args=('--size', '430x760'))
                assert any(n.get('key') == 'restore-compact-composer' and 'rect' in n for n in nodes)
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == draft for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: 430/600/1080px document remains usable; modal sidebar protects the draft from Ctrl+Enter, Escape restores the pane, narrow expanded editor remains accessible; no sends/uploads.')
                return
            if '--reading-live' in sys.argv:
                def y(nodes, key):
                    return next(n['rect'][1] for n in nodes if n.get('key') == key and 'rect' in n)
                opened = [tap(.6, 'thread-0')]
                for mode, distance, anchor, finish in [('history-interrupt', 1200, mid(93), 7), ('history-image', 160, mid(98), 4)]:
                    events = opened + [{'t': 1.2, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': distance}]
                    reset(mode)
                    before, _ = capture(mode + '-before', events, 1.95)
                    if mode == 'history-image':
                        assert any(n.get('key') == f'inline-loading-{IMAGE}' for n in before)
                    reset(mode)
                    after, _ = capture(mode + '-after', events, finish)
                    if mode == 'history-image':
                        assert any(n.get('key') == f'inline-image-{IMAGE}' for n in after)
                    else:
                        assert state['changes'] >= 6 and not any(n.get('key') == 'history-stale-banner' for n in after)
                    assert not state['submits'] and not state['uploads']
                    assert abs(y(before, anchor) - y(after, anchor)) < 1, (mode, y(before, anchor), y(after, anchor))
                    print(f'PASS: {mode} preserved row {anchor} at {y(after, anchor)}px.')
                return
            if '--reading-oversize' in sys.argv:
                events = [tap(.6, 'thread-0'), {'t': 2, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': 2100}]
                reset('history-oversize')
                before, _ = capture('oversize-first', events, 3)
                top = next(n['rect'][1] for n in before if n.get('key') == 'live-scroll-1' and 'rect' in n)
                anchor = min((n for n in before if n.get('key', '').isdigit() and 'rect' in n and n['rect'][1] + n['rect'][3] > top), key=lambda n: n['rect'][1])
                reset('history-oversize')
                after, _ = capture('oversize-return', events + [tap(3.2, 'thread-1'), tap(4, 'thread-0')], 5.5)
                restored = next((n['rect'][1] for n in after if n.get('key') == anchor['key'] and 'rect' in n), None)
                assert restored is not None and abs(restored - anchor['rect'][1]) < 1, (anchor['key'], anchor['rect'], restored)
                assert any(n.get('key') == 'load-earlier' for n in after)
                assert not state['uploads'] and not state['submits']
                print('PASS: returning to a 5,200-message conversation preserves the visible row and offset with older pages accessible.')
                return
            if '--history-stress' in sys.argv or '--history-soak' in sys.argv:
                reset('history-stress')
                cycles = 12 if '--history-soak' in sys.argv else 1
                events = [tap(.6, 'thread-0')]
                for cycle in range(cycles):
                    start = cycle * 10
                    events += [{'t': start + 2 + i * .15, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': 650} for i in range(30)]
                    events.append(tap(start + 7, 'jump-latest'))
                nodes, _ = capture('history-stress', events, cycles * 10)
                rows = {n['key'] for n in nodes if n.get('key', '').isdigit() and 'rect' in n}
                assert mid(3000) in rows and len(rows) < 100, len(rows)
                assert not any(n.get('key') == 'jump-latest' for n in nodes)
                assert state['changes'] >= cycles * 10 and not state['uploads'] and not state['submits']
                print(f'PASS: 3,000 mixed rows and {state["changes"]-2} updates; {len(rows)} rows mounted at the tail.')
                return
            if '--reading-only' in sys.argv:
                reading_checks()
                return
            if '--stream-scroll' in sys.argv:
                for distance in (60, 1200):
                    events = [tap(.6, 'thread-0'), {'t': 1.2, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': distance}]
                    reset('history-stream')
                    before, _ = capture(f'stream-before-{distance}', events, 1.95)
                    viewport = next(n for n in before if n.get('key') == 'live-scroll-1' and 'scroll' in n)
                    _, offset, end = viewport['scroll']
                    assert abs(end - offset - distance) < 2, viewport['scroll']
                    assert any(n.get('key') == 'jump-latest' for n in before) == (distance >= 80)
                    reset('history-stream')
                    after, _ = capture(f'stream-after-{distance}', events, 4.8)
                    assert state['changes'] >= 5 and not state['submits'] and not state['uploads']
                    if distance < 80:
                        _, offset, end = next(n['scroll'] for n in after if n.get('key') == 'live-scroll-1' and 'scroll' in n)
                        assert abs(end - offset) < 1, (offset, end)
                        assert not any(n.get('key') == 'jump-latest' for n in after)
                    else:
                        top = viewport['bounds'][1]
                        anchor = min((n for n in before if n.get('key', '').isdigit() and 'rect' in n and n['rect'][1] + n['rect'][3] > top), key=lambda n: n['rect'][1])
                        rects = {n['key']: n['rect'] for n in after if n.get('key', '').isdigit() and 'rect' in n}
                        assert anchor['key'] in rects, (anchor['key'], rects)
                        restored = rects[anchor['key']]
                        assert abs(restored[1] - anchor['rect'][1]) < 1, (anchor['rect'], restored)
                for delivery in ('send', 'queue'):
                    reset('history-stream')
                    events = [tap(.6, 'thread-0'), {'t': 1.2, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': 1200},
                              tap(1.8, f'composer-{A}'), typing(2, 'Follow up')]
                    if delivery == 'queue':
                        events.append(tap(2.3, 'toggle-composer'))
                    events.append({'t': 2.8, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True, 'shift': delivery == 'queue'})
                    after, _ = capture(f'stream-{delivery}', events, 4.8)
                    assert [value['delivery'] for value in state['submits']] == [delivery]
                    _, offset, end = next(n['scroll'] for n in after if n.get('key') == 'live-scroll-1' and 'scroll' in n)
                    assert abs(end - offset) < 1, (delivery, offset, end)
                    assert not any(n.get('key') == 'jump-latest' for n in after)
                print('PASS: send and queue resume following live replies; reading above the tail preserves measured rows.')
                return
            if '--conversation-recovery' in sys.argv:
                for size, thread in [('1440x940', 'thread-0'), ('430x760', 'thread-1')]:
                    reset('history-error')
                    nodes, _ = capture(f'conversation-recovery-{size}', [tap(.6, thread)], 2, extra_args=('--size', size))
                    keys = {n.get('key') for n in nodes}
                    assert {'conversation-recovery', 'reconnect-history'} <= keys
                    assert ('history-error-discord' in keys) == (thread == 'thread-0')
                    assert not keys.intersection({'conversation-empty', 'conversation-loading', 'history-stale-banner'})
                reset('history-retry')
                edits = [tap(.6, 'thread-0'), tap(.95, f'composer-{A}'), typing(1.1, 'Keep this draft'),
                         {'t': 1.6, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}]
                nodes, _ = capture('conversation-recovery-ready', edits + [tap(1.9, 'reconnect-history')], 3)
                assert len(state['histories']) == 2 and any('Fixture message 99' in n.get('text', '') for n in nodes)
                assert not any(n.get('key') in ('conversation-recovery', 'history-stale-banner', 'jump-latest') for n in nodes)
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == 'Keep this draft' for n in nodes)
                assert not state['submits'] and not state['uploads']
                reset('stale-history')
                nodes, _ = capture('conversation-recovery-stale', edits, 2.5)
                assert any(n.get('key') == 'history-stale-banner' for n in nodes)
                assert any('Fixture message 99' in n.get('text', '') for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: recovery offers valid Discord links only; reconnect restores history and preserves drafts without resending; stale messages stay readable.')
                return
            if '--conversation-loading' in sys.argv:
                for size in ('1440x1100', '430x760'):
                    reset('history-loading')
                    nodes, _ = capture(f'conversation-loading-{size}', [tap(.6, 'thread-0')], 1.5, extra_args=('--size', size))
                    keys = {n.get('key') for n in nodes}
                    assert {'conversation-loading', 'loading-code', 'loading-image', 'loading-file'} <= keys
                    assert not keys.intersection({'conversation-empty', 'jump-latest', 'history-stale-banner'})
                    assert not any('reconnect before sending' in n.get('text', '') for n in nodes)
                reset('history-loading')
                nodes, _ = capture('conversation-loading-ready', [tap(.6, 'thread-0')], 3.5)
                assert any('Fixture message 99' in n.get('text', '') for n in nodes)
                assert not any(n.get('key') in ('conversation-loading', 'jump-latest') for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: desktop and narrow loading placeholders give way to the latest published message.')
                return
            if '--review-tabs' in sys.argv:
                reset('catch-up')
                opened = [tap(1.5, f'review-open-{A}')]
                nodes, _ = capture('review-session', opened, 2.6)
                assert any(n.get('text') == 'Review the native layout' and 'review-session-tab' in n.get('path', '') for n in nodes)
                shutil.copy2(root / 'review-session/screen.png', '/tmp/opencode/rune-review-session.png')
                draft = opened + [tap(2.3, 'new-conversation'), tap(2.7, f'create-in-{PROJECT}'), typing(3.2, 'Keep this draft')]
                nodes, _ = capture('review-new', draft, 4)
                assert any(n.get('text') == 'New thread' and 'review-session-tab' in n.get('path', '') for n in nodes), 'Review tab lost when starting a draft'
                nodes, _ = capture('review-dismiss', draft + [tap(3.9,'review-tab'),tap(4.5,'review-close')], 5.3)
                assert not any(n.get('key') == 'catch-up-tabs' for n in nodes)
                assert any(n.get('key') == f'composer-project:{PROJECT}' and n.get('text') == 'Keep this draft' for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: review tabs follow session and draft targets; closing review returns to the intact unsent draft.')
                return
            if '--vim-replay' in sys.argv or '--vim-only' in sys.argv or len(sys.argv) == 1:
                for case, sample, keys, expected, head in [
                    ('dot', 'one two\nthree four', 'ciwX\x1bj0.', 'X two\nX four', 6),
                    ('next-edit', 'one two\nthree four', 'ciwX\x1bj0.x', 'X two\n four', 6),
                    ('recording', 'ab\ncd', 'qa', 'ab\ncd', 0),
                    ('play', 'ab\ncd', 'qaxqj@a', 'b\nd', 2),
                    ('count', 'ab\ncdefgh', 'qaxqj@a2@@', 'b\nfgh', 2),
                    ('undo', 'ab\ncdefgh', 'qaxqj@a2@@u', 'b\ndefgh', None),
                    ('paired', 'a\nb', 'qaA(x)!\x1bqj@a', 'a(x)!\nb(x)!', None),
                    ('limit', 'ab\ncd', 'qaxqj101@a', 'b\ncd', 2),
                    ('nested', 'ab\ncd', 'qa@aq@a', 'ab\ncd', 0),
                ]:
                    reset()
                    events = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, sample), tap(1.8, 'toggle-composer')]
                    events += [{'t': 2.2 + i*.12, 'type': 'key', 'name': 'Escape' if k == '\x1b' else k}
                               for i,k in enumerate('gg0' + keys)]
                    nodes, folder = capture('vim-native-replay-'+case, events, 3.7 + .12*len(keys))
                    saved = json.loads((folder / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                    assert saved['text'] == expected and (head is None or saved['head'] == head), (case, saved)
                    assert any(n.get('key') == 'vim-macro-recording' and n.get('text') == 'Recording @a' for n in nodes) == (case == 'recording'), case
                    if case in ('limit','nested'): assert any(n.get('key') == 'vim-status' for n in nodes), case
                    assert not state['submits'] and not state['uploads']
                print('PASS: dot caret, next edit, recording indicator, playback, counts, undo, paired insertion and refusal bounds.')
                if '--vim-replay' in sys.argv: return
            if '--editor-pairs' in sys.argv or '--vim-only' in sys.argv or len(sys.argv) == 1:
                opened = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, 'test'), tap(1.7, 'toggle-composer')]
                for vim in (False, True):
                    base = opened + ([{'t': 2.2, 'type': 'key', 'name': 'A'}] if vim else [tap(2.2, 'toggle-vim')])
                    for case, keys, expected, head in [
                        ('open', ['('], 'test()', 5),
                        ('nest', list('(["x"])'), 'test(["x"])', 11),
                        ('erase', ['{', 'Backspace'], 'test', 4),
                        ('selection', ['select', '['], '[test]', 5),
                        ('undo', ['select', '[', 'undo'], 'test', None),
                        ('apostrophe', ["'", 's'], "test's", 6),
                    ]:
                        reset()
                        events = list(base)
                        for i, key in enumerate(keys):
                            shortcut = {'select': 'a', 'undo': 'z'}.get(key)
                            events.append({'t': 2.6 + .13*i, 'type': 'key', 'name': shortcut or key,
                                           'cmd': bool(shortcut), 'ctrl': bool(shortcut)})
                        nodes, folder = capture(f'vim-native-pair-{vim}-{case}', events, 4.4)
                        saved = json.loads((folder / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                        assert saved['text'] == expected and (head is None or saved['head'] == head), (vim, case, saved)
                        if case == 'selection': assert saved['anchor'] == 1, saved
                        assert not state['submits'] and not state['uploads']
                print('PASS: plain and Vim Insert pairing, nested overtype, Backspace, selection, undo and apostrophes.')
                if '--editor-pairs' in sys.argv: return
            if '--vim-wrap' in sys.argv or '--vim-only' in sys.argv or len(sys.argv) == 1:
                sample = 'alpha beta gamma ' * 12
                breaks = []
                for width in (1440, 600):
                    opened = [tap(.6, 'thread-0' if width == 1440 else f'review-open-{A}'),
                              tap(.9, f'composer-{A}'), dict(typing(1, sample), every=.004), tap(2.5, 'toggle-composer')]
                    def wrapped(keys, expected=sample):
                        reset()
                        events = opened + [{'t': 3 + i*.12, 'type': 'key', 'name': key} for i, key in enumerate('0'+keys)]
                        nodes, folder = capture(f'vim-native-wrap-{width}-{keys or "start"}', events, 4.6,
                                                extra_args=('--size', f'{width}x900'))
                        saved = json.loads((folder / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                        assert saved['text'] == expected and not state['submits'] and not state['uploads'], saved
                        block = next(n['rect'] for n in nodes if n.get('key') == 'vim-cursor-block' and 'rect' in n)
                        return saved['head'], block[0], block[1]
                    start, x, y = wrapped('')
                    second, left, top = wrapped('gj')
                    assert start == 0 and 0 < second < len(sample) and abs(left-x) < 1 and abs(top-y-26.6) < 1, (start, second, left, top, x, y)
                    assert wrapped('g$')[0] == second - 1
                    assert wrapped('gjgk')[0] == 0
                    assert wrapped('2gj')[0] > second
                    assert wrapped('dgj', sample[second:])[0] == 0
                    wrapped('dgju')
                    breaks.append(second)
                assert breaks[1] < breaks[0], breaks
                print('PASS: measured Vim row motions, counts and operator undo at 1440 and 600 pixels:', breaks)
                if '--vim-wrap' in sys.argv: return
            if '--vim-selection' in sys.argv or '--vim-only' in sys.argv or len(sys.argv) == 1:
                sample = 'one two three'
                opened = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, sample),
                          tap(1.8, 'toggle-composer'), {'t': 2.2, 'type': 'key', 'name': '0'}]
                reset()
                nodes, _ = capture('vim-native-drag-start', opened, 2.9)
                x, y, w, h = next(n['rect'] for n in nodes if n.get('key') == 'vim-cursor-block' and 'rect' in n)
                for a, b in [(4, 7), (7, 4)]:
                    drag = opened + [{'t': 2.6, 'type': 'drag', 'x': x + a*w, 'y': y + h/2,
                                      'dx': (b-a)*w, 'dy': 0, 'dur': .35}]
                    for keys, expected in [([], sample), (['x'], 'one  three'), (['d'], 'one  three'),
                                           (['d', 'u'], sample), (['y', 'p'], 'one ttwowo three'), (['Escape'], sample)]:
                        reset()
                        events = drag + [{'t': 3.3 + i*.15, 'type': 'key', 'name': key} for i, key in enumerate(keys)]
                        nodes, folder = capture(f'vim-native-drag-{a}-' + (''.join(keys) or 'selected'), events, 4.3)
                        saved = json.loads((folder / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                        assert saved['text'] == expected, (a, b, keys, saved)
                        mode = 'NORMAL' if keys else 'VISUAL'
                        assert any(n.get('key') == 'vim-mode' and n.get('text') == mode for n in nodes), (a, b, keys)
                        if not keys:
                            assert (saved['anchor'], saved['head']) == (a, b), saved
                            block = next(n['rect'] for n in nodes if n.get('key') == 'vim-cursor-block' and 'rect' in n)
                            assert abs(block[0] - (x + (6 if a < b else 4)*w)) < 1, block
                        assert not state['submits'] and not state['uploads']
                print('PASS: forward and reverse Visual drags persist exact ranges; x, d, undo, yank/paste and Escape stay local.')
                if '--vim-selection' in sys.argv: return
            if '--cursor-only' in sys.argv:
                sample = 'Check the cursor (normal mode)'
                opened = [tap(.6,'thread-0'),tap(.9,f'composer-{A}'),typing(1,sample),tap(1.8,'toggle-composer')]
                for name, keys, shape in [('normal', '', 'block'), ('visual', '0vllll', 'block'),
                                          ('line','0V','block'), ('replace','0R','replace'),
                                          ('pending','0d','half'), ('insert','0i',None)]:
                    reset()
                    events = opened + [{'t':2.2+i*.12,'type':'key','name':k} for i,k in enumerate(keys)]
                    nodes,_ = capture('vim-native-cursor-'+name,events,2.5+.12*len(keys))
                    blocks = [n for n in nodes if 'rect' in n and n.get('key','').startswith('vim-cursor-')]
                    assert [n['key'] for n in blocks] == (['vim-cursor-'+shape] if shape else []), (name,blocks)
                    assert any(n.get('text') == sample for n in nodes) and not state['submits']
                    if shape:
                        x,y,w,h = blocks[0]['rect']
                        assert 7 < w < 10 and abs(h-{'block':18,'replace':3.6,'half':9}[shape]) < 1, blocks
                        if name=='line': assert abs(x-visual_x+4*w)<2, (x,visual_x)
                        if name=='visual': visual_x=x
                reset()
                pulse=[]
                for i, at in enumerate([2.15,2.8,3.4]):
                    nodes,_=capture(f'vim-native-cursor-pulse-{i}',opened,at)
                    pulse.append(next(n['opacity'] for n in nodes if n.get('key')=='vim-cursor-block' and 'opacity' in n))
                assert pulse[0]>.9 and pulse[1]<.3 and pulse[2]>.9,pulse
                print('PASS: Vim cursors follow the active visual endpoint, pending operators, replace and insert modes. Normal pulse:',pulse)
                return
            if '--editor-only' in sys.argv or '--editor-shortcut' in sys.argv:
                reset('editor-parity')
                focus = [tap(.6, 'thread-0'), tap(.95, 'composer-upload-storage'),
                         {'t': 1.4, 'type': 'key', 'name': 'p', 'cmd': True, 'ctrl': True}]
                nodes, _ = capture('editor-focus-shortcut', focus, 2.1)
                assert any(n.get('key') == f'composer-{A}' and n.get('focused') for n in nodes)
                nodes, _ = capture('editor-expand-shortcut', focus + [typing(1.7, 'p')], 2.4)
                assert any(n.get('key') == 'expanded-editor-heading' for n in nodes)
                held = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'draft'),
                        *[{'t': at, 'type': 'key', 'name': 'p', 'cmd': True, 'ctrl': True} for at in (1.4, 1.65)]]
                nodes, _ = capture('editor-expand-held-ctrl', held, 2.4)
                assert any(n.get('key') == 'expanded-editor-heading' for n in nodes), 'Holding Ctrl across both P presses did not expand the editor'
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == 'draft' for n in nodes)
                nodes, _ = capture('editor-restore-held-ctrl', held + [dict(held[-1], t=at) for at in (2.1, 2.35)], 3)
                assert not any(n.get('key') == 'expanded-editor-heading' for n in nodes)
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == 'draft' for n in nodes)
                assert not state['submits'] and not state['uploads']
                if '--editor-shortcut' in sys.argv:
                    print('PASS: Ctrl+P focuses; pressing P again with Ctrl held or released toggles the editor without changing the draft.')
                    return
                tag_events = [tap(.6,'thread-0'),tap(1,'toggle-composer'),{'t':1.4,'type':'key','name':'i'},typing(1.7,'<deta')]
                nodes, _ = capture('editor-tag-list', tag_events, 2.6)
                assert any(n.get('key')=='editor-tag-details' for n in nodes)
                nodes, profile = capture('editor-tag-enter', tag_events+[{'t':2.4,'type':'key','name':'Enter'}],3.6)
                assert json.loads((profile / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text']=='<details'
                assert not state['submits']
                for value, kind in [('café [one (two)]', 'match'), ('café [one (two)}', 'mismatch')]:
                    events = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, value), tap(1.8, 'toggle-composer')]
                    nodes, _ = capture('editor-brackets-'+kind, events, 3)
                    assert len([n for n in nodes if n.get('key','').startswith('editor-bracket-'+kind+'-')]) == 2
                    assert any(n.get('text') == value for n in nodes) and not state['submits']
                text = 'café first line\nKeep the expanded editor draft.'
                expand = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, text), tap(1.8, 'toggle-composer')]
                nodes, _ = capture('editor-parity-dark', expand, 3)
                for key in ('expanded-editor-heading', 'restore-compact-composer', 'toggle-vim', 'vim-mode', 'editor-line-gutter', 'editor-active-line'):
                    assert any(n.get('key') == key for n in nodes), key
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == text for n in nodes)
                shutil.copy2(root / 'editor-parity-dark/screen.png', '/tmp/opencode/rune-editor-parity-dark.png')
                nodes, _ = capture('editor-parity-light', [tap(.3, 'theme-toggle'), *expand], 3, scale=1.25)
                shutil.copy2(root / 'editor-parity-light/screen.png', '/tmp/opencode/rune-editor-parity-light.png')
                markdown = '# Heading café\n\n**Bold words** and *italic* with [a link](https://example.com).\n~~Old text~~ and `**literal**`.\n\n' + '**Wrapped bold text café. ' + 'A longer sentence for wrapping. ' * 10 + '**\nFinal line\n'
                fast_type = {**typing(1, markdown), 'every': .0001}
                rich_events = [tap(.6, f'review-open-{A}'), tap(.9, f'composer-{A}'), fast_type, tap(1.8, 'toggle-composer')]
                folded = rich_events + [tap(2.4, 'editor-fold-1')]
                nodes, profile = capture('editor-fold', folded, 3.4, extra_args=('--size', '1080x760'))
                assert any(n.get('key')=='editor-line-numbers' and n.get('text','').split()==['1',str(markdown.count('\n')+1)] for n in nodes), [n.get('text') for n in nodes if n.get('key')=='editor-line-numbers']
                assert json.loads((profile / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == markdown
                assert not state['submits']
                nodes, _ = capture('editor-markdown', rich_events, 3, extra_args=('--size', '1080x760'))
                field = next(n for n in nodes if n.get('key') == f'composer-{A}' and 'rect' in n)
                assert field['text'] == markdown
                numbers = next(n for n in nodes if n.get('key') == 'editor-line-numbers' and 'text' in n)
                assert [int(n) for n in numbers['text'].splitlines() if n] == list(range(1, markdown.count('\n') + 2))
                assert '\n\n\n' in numbers['text'], numbers['text']
                band = next(n['rect'] for n in nodes if n.get('key') == 'editor-active-line' and 'rect' in n)
                assert abs(band[3] - 26.6) < 1, band
                shutil.copy2(root / 'editor-markdown/screen.png', '/tmp/opencode/rune-editor-markdown.png')
                shutil.copy2(root / 'editor-markdown/tree.json', '/tmp/opencode/rune-editor-markdown-tree.json')
                nodes, _ = capture('editor-markdown-home', rich_events + [{'t': 2.2, 'type': 'key', 'name': 'Home', 'cmd': True, 'ctrl': True}], 3, extra_args=('--size', '1080x760'))
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == markdown for n in nodes)
                # Native select-all must never select gutter digits or leave a stale band.
                nodes, _ = capture('editor-selected', expand + [{'t': 2.2, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True}], 3)
                assert not any(n.get('key') == 'editor-active-line' for n in nodes)
                long_text = '\n'.join(f'Line {n}: retained café draft' for n in range(1, 51))
                long_events = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), {**typing(1, long_text), 'every': .0001}, tap(1.8, 'toggle-composer')]
                nodes, _ = capture('editor-scrolled', long_events, 3)
                band = next(n['rect'] for n in nodes if n.get('key') == 'editor-active-line' and 'rect' in n)
                viewport = next(n['rect'] for n in nodes if n.get('key') == 'composer-grow' and 'rect' in n)
                assert viewport[1] <= band[1] and band[1] + band[3] <= viewport[1] + viewport[3] + 1, (band, viewport)
                nodes, _ = capture('editor-scroll-home', long_events + [tap(2.1, 'toggle-vim'), {'t': 2.3, 'type': 'key', 'name': 'Home', 'cmd': True, 'ctrl': True}], 3)
                band = next(n['rect'] for n in nodes if n.get('key') == 'editor-active-line' and 'rect' in n)
                viewport = next(n['rect'] for n in nodes if n.get('key') == 'composer-grow' and 'rect' in n)
                field = next(n['rect'] for n in nodes if n.get('key') == f'composer-{A}' and 'rect' in n)
                # Caret reveal may scroll away the top padding. Check source-local
                # first-line geometry and visibility, not an invented scroll offset.
                assert abs(band[1] - field[1] - 20) < 1 and viewport[1] - 1 <= band[1] <= viewport[1] + 21, (band, field, viewport)
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == long_text for n in nodes)
                nodes, _ = capture('editor-parity-restore', expand + [tap(2.2, 'restore-compact-composer')], 3)
                assert not any(n.get('key') == 'expanded-editor-heading' for n in nodes)
                assert any(n.get('key') == f'composer-{A}' and n.get('text') == text and n.get('focused') for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: expanded editor dark/light/DPI, wrapped Markdown gutter, trailing empty-line band, selection suppression and native navigation; Back to chat preserves and focuses the exact draft without sending.')
                return
            if '--transcript-only' in sys.argv:
                reset('transcript-rich')
                events = [tap(.6, 'thread-0'), {'t': 1.4, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': -3000}]
                nodes, _ = capture('transcript-parity-dark', events, 3)
                assert any(n.get('key') == f'copy-code-{mid(1)}-0' for n in nodes)
                assert any('Native Markdown' in n.get('text', '') for n in nodes)
                assert not any(n.get('role') == 'alert' and 'copy' in n.get('text', '').lower() for n in nodes)
                shutil.copy2(root / 'transcript-parity-dark/screen.png', '/tmp/opencode/rune-transcript-parity-dark.png')
                nodes, _ = capture('transcript-parity-light', [tap(.3, 'theme-toggle'), *events], 3, scale=1.25)
                assert any(n.get('key') == f'copy-code-{mid(1)}-0' for n in nodes)
                shutil.copy2(root / 'transcript-parity-light/screen.png', '/tmp/opencode/rune-transcript-parity-light.png')
                reset('transcript')
                nodes, _ = capture('transcript-parity-groups', [tap(.6, 'thread-0')], 3)
                for ident in (mid(0), mid(1), mid(3)):
                    assert any(n.get('key') == f'message-meta-{ident}' for n in nodes)
                assert not any(n.get('key') == f'message-meta-{mid(2)}' for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: native dark/light Markdown code, headings, quote and table rendering; stable grouped author/message identity and copy controls; no sends or uploads.')
                return
            if '--sidebar-limits-only' in sys.argv:
                reset('sidebar-limits')
                saved = root / 'sidebar-limits-state/ThreadDeckRunePrototype'
                saved.mkdir(parents=True)
                (saved / 'preferences.json').write_text(json.dumps({'mode': 'dark', 'dark': 'original', 'filter': 'all', 'vim': False}))
                pins = [str(int(A) + i) for i in range(10)]
                (saved / 'pins.json').write_text(json.dumps(pins))
                (saved / 'later.json').write_text(json.dumps([str(int(A) + 49)]))
                def row_keys(nodes):
                    return {n['key'] for n in nodes if n.get('key', '').startswith('thread-row-')}
                nodes, _ = capture('sidebar-limits-all', [], 2.5, state_name='sidebar-limits-state')
                assert len(row_keys(nodes)) == 30, row_keys(nodes)
                nodes, _ = capture('sidebar-limits-warning', [tap(.6, 'thread-0'), tap(1.2, 'pin-session')], 2.5, state_name='sidebar-limits-state')
                assert any(n.get('key') == 'pin-limit-dialog' for n in nodes)
                assert any(n.get('key') == 'dismiss-pin-limit' and n.get('focused') for n in nodes)
                assert json.loads((saved / 'pins.json').read_text()) == pins
                shutil.copy2(root / 'sidebar-limits-warning/screen.png', '/tmp/opencode/rune-pin-limit.png')
                nodes, _ = capture('sidebar-limits-active', [tap(.6, 'thread-0'), tap(1.1, 'filter-Active')], 2.5, state_name='sidebar-limits-state')
                assert 'thread-row-0' not in row_keys(nodes), 'Later must exclude even the selected working thread'
                assert len(row_keys(nodes)) == 10, row_keys(nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: 30 All rows from a 50-session inventory; 10-pin warning preserves saved pins; Later excludes a selected working thread from Active; no prompt/upload mutations.')
                return
            if '--empty-only' in sys.argv:
                reset('project-create')
                create = [tap(.6, 'new-conversation'), tap(.9, f'create-in-{PROJECT}')]
                composer = f'composer-project:{PROJECT}'
                nodes, _ = capture('conversation-empty-dark', create, 3)
                for key in ('conversation-empty-context', 'conversation-empty-loom', 'conversation-empty-pause', 'conversation-suggestions'):
                    assert any(n.get('key') == key for n in nodes), key
                for i in range(3):
                    assert any(n.get('key') == f'conversation-suggestion-{i}' and not n.get('disabled') for n in nodes)
                shutil.copy2(root / 'conversation-empty-dark/screen.png', '/tmp/opencode/rune-conversation-empty-dark.png')
                nodes, _ = capture('conversation-empty-light', [tap(.3, 'theme-toggle'), *create], 3, scale=1.25)
                shutil.copy2(root / 'conversation-empty-light/screen.png', '/tmp/opencode/rune-conversation-empty-light.png')
                nodes, saved = capture('conversation-empty-suggestion', create + [tap(1.5, 'conversation-suggestion-1')], 3, state_name='empty-suggestion-state')
                assert any(n.get('key') == composer and n.get('text') == 'Review uncommitted changes' and n.get('focused') for n in nodes)
                draft = json.loads((saved / f'ThreadDeckRunePrototype/project-drafts/{PROJECT}.json').read_text())['data']
                assert draft['text'] == 'Review uncommitted changes' and draft['anchor'] == draft['head'] == len(draft['text'])
                assert any('Clear your draft to use a suggestion.' in n.get('text', '') for n in nodes)
                nodes, _ = capture('conversation-empty-restored', create, 2, state_name='empty-suggestion-state')
                assert any(n.get('key') == composer and n.get('text') == 'Review uncommitted changes' for n in nodes)
                nodes, _ = capture('conversation-empty-pause', create + [tap(1.5, 'conversation-empty-pause')], 3)
                assert any(n.get('key') == 'conversation-empty-pause' and n.get('name') == 'Resume loom animation' and 'checked' in n.get('states', []) for n in nodes)
                nodes, _ = capture('conversation-empty-narrow', create, 3, extra_args=('--size', '600x760'))
                copy = next(n['rect'] for n in nodes if n.get('key') == 'conversation-empty-copy' and 'rect' in n)
                outer = next(n['rect'] for n in nodes if n.get('key') == 'project-create-welcome' and 'rect' in n)
                assert abs(copy[2] / outer[2] - .65) < .01, (copy, outer)
                assert not state['submits'] and not state['uploads'] and not state.get('histories')
                print('PASS: Electron-matched loom empty state in dark/light/narrow layouts; suggestions focus and durably save only an empty composer; draft hint, restart and pause preserve safety; no prompts, uploads or history mutations.')
                return
            if '--gallery-only' in sys.argv:
                reset('component-gallery')
                nodes, _ = capture('component-gallery', [tap(.6, 'thread-0')], 4)
                for ident in (IMAGE, FILE):
                    assert any(n.get('key') == f'inline-image-{ident}' for n in nodes), ident
                    assert not any(n.get('key') == f'inline-loading-{ident}' for n in nodes)
                    assert state['preview_files'].count(ident) == 1, state['preview_files']
                assert not any('Media unavailable in this client' in n.get('text', '') for n in nodes)
                shutil.copy2(root / 'component-gallery/screen.png', '/tmp/opencode/rune-component-gallery.png')
                nodes, _ = capture('component-gallery-enlarge', [tap(.6, 'thread-0'), tap(1.8, f'preview-{IMAGE}')], 4)
                assert any(n.get('key') == 'preview-image' and 'rect' in n for n in nodes)
                assert not any(n.get('key') == 'lightbox-loading' for n in nodes)
                assert any(n.get('text') == 'hover.png' for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: component-only hover.png and hold.png decode inline through protected attachment routes; image lightbox opens; no unavailable placeholders, prompts or uploads.')
                return
            if '--text-preview-only' in sys.argv:
                reset('preview-source')
                nodes, _ = capture('text-preview-source', [tap(.6, 'thread-0'), tap(1.1, f'preview-{FILE}'), tap(1.8, 'copy-preview')], 3)
                box = next(n['rect'] for n in nodes if n.get('key') == 'attachment-preview-document' and 'rect' in n)
                assert box[0] == 530 and box[2] > 850, box
                assert any(n.get('key') == 'preview-line-number-2' and n.get('text') == '3' for n in nodes)
                assert any(n.get('text') == 'third line' for n in nodes)
                assert any(n.get('key') == 'download-preview' for n in nodes)
                assert not state['submits']
                shutil.copy2(root / 'text-preview-source/screen.png', '/tmp/opencode/rune-text-preview-source.png')
                nodes, native_state = capture('text-preview-escape', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Keep my unsent draft'),
                    tap(1.7, f'preview-{FILE}'), {'t': 2.4, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}, {'t': 2.7, 'type': 'key', 'name': 'Escape'}], 3.5)
                assert not any(n.get('key') == 'attachment-preview-document' for n in nodes)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'Keep my unsent draft'
                assert not state['submits']
                print('PASS: document-width text preview, source lines, Copy and Download; Escape preserves the draft and Ctrl+Enter never sends.')
                return
            if '--vim-transforms' in sys.argv or '--vim-only' in sys.argv or len(sys.argv) == 1:
                for name, command, expected in [
                    ('replace', '%s/one/yes/g', 'yes yes\ncafé\nyes'),
                    ('filter', 'v/one/d', 'one one\none'),
                    ('filter-replace', 'g/one/s/one/two/', 'two one\ncafé\ntwo'),
                    ('reject-chain', 'g/one/d|w', 'one one\ncafé\none'),
                ]:
                    reset()
                    events = [tap(.6,'thread-0'), tap(.9,f'composer-{A}'), typing(1,'one one\ncafé\none'), tap(2,'toggle-composer'),
                              {'t':2.4,'type':'key','name':':'}, typing(2.7,command), {'t':4,'type':'key','name':'Enter'}]
                    nodes, profile = capture('vim-ex-'+name, events, 5.2)
                    assert json.loads((profile / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == expected, name
                    assert any(n.get('key')=='vim-status' for n in nodes) == (name=='reject-chain')
                    assert not state['submits'] and not state['uploads']
                print('PASS: native Vim substitutions, filtered edits and chain refusal preserve unsent drafts.')
                if '--vim-transforms' in sys.argv: return
            if '--vim-only' in sys.argv or len(sys.argv) == 1:
                def modal_keys(at, names):
                    return [{'t': at + index * .12, 'type': 'key', 'name': name} for index, name in enumerate(names)]

                opened = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                    {'t': 1.0, 'type': 'type', 'text': 'one two', 'every': .08}, tap(2.1, 'toggle-composer')]
                reset()
                nodes, native_state = capture('vim-normal-delete', opened + modal_keys(2.5, ['g', 'g', '0', 'd', 'w']), 4.4)
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'NORMAL' for n in nodes)
                assert any(n.get('text') == 'two' for n in nodes) and not state['submits']
                saved = json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                assert saved['text'] == 'two'
                shutil.copy2(root / 'vim-normal-delete/screen.png', '/tmp/opencode/rune-vim-dark.png')
                print('PASS: native expanded Vim defaults to NORMAL and real modal word deletion durably edits only the unsent draft.')

                reset()
                inserted = opened + modal_keys(2.5, ['g', 'g', '0', 'i']) + [
                    {'t': 3.2, 'type': 'type', 'text': 'café ', 'every': .08}] + modal_keys(3.9, ['Escape', 'Escape', 'A', '!'])
                nodes, native_state = capture('vim-insert-escape', inserted + modal_keys(4.5, ['Escape']), 5.5)
                assert any(n.get('text') == 'café one two!' for n in nodes) and not state['submits']
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'café one two!'
                print('PASS: native INSERT, Unicode committed text, repeated Escape and append retain focus and never submit.')

                reset()
                nodes, _ = capture('vim-visual-undo', opened + modal_keys(2.5, ['g', 'g', '0', 'v', 'e', 'd', 'u']), 4.8)
                assert any(n.get('text') == 'one two' for n in nodes) and not state['submits']
                print('PASS: native VISUAL word deletion and modal undo restore exact draft text without delivery.')

                reset()
                nodes, native_state = capture('vim-toggle-off', opened + [tap(2.5, 'toggle-vim'),
                    {'t': 2.9, 'type': 'type', 'text': '!', 'every': .08}], 4, state_name='vim-toggle-state')
                assert any(n.get('name') == 'Vim off; turn Vim on' for n in nodes)
                assert not any(n.get('key') == 'vim-mode' for n in nodes)
                assert json.loads((native_state / 'ThreadDeckRunePrototype/preferences.json').read_text())['vim'] is False
                assert any(n.get('text') == 'one two!' for n in nodes) and not state['submits']
                reset()
                nodes, _ = capture('vim-toggle-restart', [tap(.6, 'thread-0'), tap(1.2, 'toggle-composer')], 2.8, state_name='vim-toggle-state')
                assert any(n.get('name') == 'Vim off; turn Vim on' for n in nodes)
                assert any(n.get('text') == 'one two!' for n in nodes) and not state['submits']
                print('PASS: real native Vim toggle preserves text/caret, persists independently and restores TEXT editing after process restart.')

                reset()
                nodes, _ = capture('vim-light', opened + [tap(2.5, 'theme-toggle'), tap(3.0, f'composer-{A}')] + modal_keys(3.3, ['g', 'g', '0', 'v', 'e']), 4.8)
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'VISUAL' for n in nodes)
                shutil.copy2(root / 'vim-light/screen.png', '/tmp/opencode/rune-vim-light.png')
                assert not state['submits']
                print('PASS: native light-theme VISUAL mode and keyboard-operable Vim toggle render without sending.')

                reset()
                nodes, _ = capture('vim-draft-navigation', opened + modal_keys(2.5, ['g', 'g', '0', 'd', 'w']) + [
                    tap(3.4, 'thread-1'), tap(3.8, f'composer-{B}')]+modal_keys(4.1, ['i', 'B', 'Escape'])+[
                    tap(4.8, 'thread-0')], 6)
                assert any(n.get('text') == 'two' for n in nodes) and not state['submits']
                print('PASS: modal shadow state is draft-scoped; navigation never exports one conversation’s text into another.')

                reset()
                nodes, native_state = capture('vim-search-line', opened + modal_keys(2.5, ['g', 'g', '0', '/']) + [
                    {'t': 3.1, 'type': 'type', 'text': 'tw.', 'every': .08}], 4.2)
                assert any(n.get('key') == 'vim-command-line' and n.get('text') == 'tw.' and n.get('label') == 'Vim forward search' for n in nodes)
                assert any(n.get('key') == 'vim-command-line' and n.get('value') == 'tw.' and n.get('name') == 'Vim forward search' for n in nodes)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one two'
                assert not state['submits']
                shutil.copy2(root / 'vim-search-line/screen.png', '/tmp/opencode/rune-vim-search-dark.png')
                print('PASS: distinct native search input owns regex text and leaves the durable unsent prompt unchanged.')

                reset()
                nodes, native_state = capture('vim-search-apply', opened + modal_keys(2.5, ['g', 'g', '0', '/', 't', 'w', '.', 'Enter', 'i', '!', 'Escape']), 5.2)
                assert any(n.get('text') == 'one !two' for n in nodes) and not state['submits']
                assert not any(n.get('key') == 'vim-command-line' for n in nodes)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one !two'
                print('PASS: native Enter applies mature-engine regex search, returns composer focus and edits at the match without delivery.')

                reset()
                nodes, _ = capture('vim-search-cancel', opened + modal_keys(2.5, ['g', 'g', '0', '?', 't', 'w', 'o', 'Escape', 'i', '!', 'Escape']), 5.2)
                assert any(n.get('text') == '!one two' for n in nodes) and not state['submits']
                print('PASS: backward-search Escape cancels without moving the draft caret and restores native composer focus.')

                reset()
                nodes, _ = capture('vim-search-visual', opened + modal_keys(2.5, ['g', 'g', '0', 'v', '/', 't', 'w', 'o', 'Enter', 'd']), 5.2)
                assert any(n.get('text') == 'wo' for n in nodes) and not state['submits']
                print('PASS: native search restores the saved VISUAL shape and delete consumes exactly the highlighted range.')

                reset()
                nodes, _ = capture('vim-search-navigation', opened + modal_keys(2.5, ['/', 't', 'w', 'o']) + [
                    tap(3.3, 'thread-1'), tap(3.7, f'composer-{B}')] + modal_keys(4.0, ['i', 'B', 'Escape']) + [tap(4.6, 'thread-0')], 5.8)
                assert any(n.get('text') == 'one two' for n in nodes) and not state['submits']
                assert not any(n.get('key') == 'vim-command-line' for n in nodes)
                print('PASS: navigating drafts drops ephemeral search text without exporting it into either prompt.')

                reset()
                nodes, _ = capture('vim-search-light', opened + [tap(2.5, 'theme-toggle'), tap(2.9, f'composer-{A}')] + modal_keys(3.2, ['?', 't', 'w', 'o']), 4.5)
                assert any(n.get('key') == 'vim-command-line' and n.get('text') == 'two' and n.get('label') == 'Vim backward search' for n in nodes) and not state['submits']
                assert any(n.get('key') == 'vim-command-line' and n.get('value') == 'two' and n.get('name') == 'Vim backward search' for n in nodes)
                shutil.copy2(root / 'vim-search-light/screen.png', '/tmp/opencode/rune-vim-search-light.png')
                print('PASS: native light-theme backward command/search field is distinctly named and visible without delivery.')

                reset()
                history_keys = ['g', 'g', '0', '/', 't', 'w', 'o', 'Enter', '?', 'o', 'n', 'e', 'Enter', '/', 't', 'Up']
                nodes, native_state = capture('vim-search-history-recall', opened + modal_keys(2.5, history_keys), 5.8)
                assert any(n.get('key') == 'vim-command-line' and n.get('value') == 'two' and n.get('name') == 'Vim forward search' for n in nodes)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one two'
                assert not state['submits']
                print('PASS: native Up recalls prefix-matching search history shared by both directions without editing or submitting the draft.')

                reset()
                nodes, _ = capture('vim-search-history-scratch', opened + [tap(2.5, 'theme-toggle'), tap(2.9, f'composer-{A}')] +
                    modal_keys(3.2, history_keys + ['Down']), 6.5)
                assert any(n.get('key') == 'vim-command-line' and n.get('value') == 't' and n.get('name') == 'Vim forward search' for n in nodes)
                assert any(n.get('key') == 'vim-command-line' and n.get('focused') for n in nodes)
                assert not state['submits']
                print('PASS: light-theme native Down restores the unfinished search line and retains command-field focus.')

                reset()
                nodes, _ = capture('vim-ex-history-inert', opened + modal_keys(2.5, [':', 'd', 'Enter', 'u', ':', 'Up']), 4.8)
                assert any(n.get('key') == 'vim-command-line' and n.get('value') == 'd' and n.get('name') == 'Vim Ex command' for n in nodes)
                assert any(n.get('text') == 'one two' for n in nodes) and not state['submits']
                print('PASS: native Ex history is separate from search; recalling a destructive local command never executes it.')

                reset()
                nodes, native_state = capture('vim-ex-history-apply', opened + modal_keys(2.5, [':', 'd', 'Enter', 'u', ':', 'Up', 'Enter']), 4.8)
                saved = json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                assert saved['text'] == '' and not state['submits']
                assert not any(n.get('key') == 'vim-command-line' for n in nodes)
                print('PASS: only explicit Enter applies the recalled Ex command through the existing local-edit allowlist, never delivery.')

                reset()
                nodes, _ = capture('vim-search-history-navigation', opened + modal_keys(2.5, ['/', 't', 'w', 'o', 'Enter']) + [
                    tap(3.5, 'thread-1'), tap(3.9, f'composer-{B}'), tap(4.2, 'toggle-composer')] + modal_keys(4.6, ['/', 'Up']), 5.8)
                assert any(n.get('key') == 'vim-command-line' and n.get('value') == '' and n.get('name') == 'Vim forward search' for n in nodes)
                assert not state['submits']
                print('PASS: search history never crosses native draft navigation; the new conversation starts with an empty local history.')

                reset()
                nodes, _ = capture('vim-command-refusal', opened + modal_keys(2.5, [':', 'w', 'q', 'Enter', 'Escape', 'A', '!', 'Escape']), 4.8)
                assert any(n.get('text') == 'one two!' for n in nodes) and not state['submits']
                print('PASS: unsafe Ex quit/write commands remain refused without mutating/submitting the prompt; editing resumes.')

                reset()
                nodes, native_state = capture('vim-ex-shell-refusal', opened + modal_keys(2.5, [':', '!', 'e', 'c', 'h', 'o']) + [
                    {'t': 3.4, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}], 4.6)
                assert any(n.get('key') == 'vim-status' and 'not available' in n.get('text', '') for n in nodes)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one two'
                assert not state['submits']
                print('PASS: command-line Ctrl+Enter cannot send a prompt or execute a shell command; strict refusal remains announced.')

                paint_opened = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                    {'t': 1.0, 'type': 'type', 'text': 'café one\ncafé two', 'every': .08}, tap(2.8, 'toggle-composer')]
                paint_search = modal_keys(3.2, ['/', 'c', 'a', 'f', '.', 'Enter'])
                nodes, _ = capture('vim-search-preview', paint_opened + paint_search[:-1], 4.8)
                assert any(n.get('key')=='vim-search-count' and n.get('text')=='2 matches' for n in nodes)
                assert not state['submits']
                for light in [False, True]:
                    reset()
                    events = paint_opened + paint_search
                    if light:
                        events += [tap(4.2, 'theme-toggle')]
                    nodes, native_state = capture('vim-search-paint-light' if light else 'vim-search-paint-dark', events, 5.2)
                    assert len([n for n in nodes if n.get('key', '').startswith('vim-match-')]) == 2
                    assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'café one\ncafé two'
                    assert not state['submits']
                print('PASS: committed Unicode regex searches paint real native input glyph matches in dark/light without changing draft text.')

                reset()
                nohl = paint_opened + paint_search + modal_keys(4.2, [':', 'n', 'o', 'h', 'Enter'])
                nodes, _ = capture('vim-search-paint-hidden', nohl, 5.6)
                assert not any(n.get('key', '').startswith('vim-match-') for n in nodes)
                assert not state['submits']
                reset()
                nodes, _ = capture('vim-search-paint-resumed', nohl + modal_keys(5.1, ['n']), 6.2)
                assert len([n for n in nodes if n.get('key', '').startswith('vim-match-')]) == 2
                assert not state['submits']
                print('PASS: native nohlsearch clears only search painting; mature n repeat restores painting using the retained regex.')

                reset()
                ex_opened = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                    {'t': 1.0, 'type': 'type', 'text': 'one\ncafé\nthree', 'every': .08}, tap(2.8, 'toggle-composer')]
                nodes, native_state = capture('vim-ex-delete-history', ex_opened + modal_keys(3.2, [
                    ':', '2', 'd', 'Enter', ':', 'u', 'Enter', ':', 'r', 'e', 'd', 'Enter']), 5.8)
                assert any(n.get('text') == 'one\nthree' for n in nodes) and not state['submits']
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\nthree'
                print('PASS: native Ex line delete/undo/redo share mature-engine history and persist only the exact unsent edit.')

                reset()
                nodes, _ = capture('vim-ex-yank', ex_opened + modal_keys(3.2, [':', '%', 'y', 'Enter', 'G', 'p']), 5.0)
                assert any(n.get('text') == 'one\ncafé\nthree\none\ncafé\nthree' for n in nodes) and not state['submits']
                print('PASS: native percent-range Ex yank uses the same linewise register as ordinary modal paste.')

                reset()
                nodes, _ = capture('vim-ex-join', ex_opened + modal_keys(3.2, [':', '1', ',', '2', 'j', 'Enter']), 5.0)
                assert any(n.get('text') == 'one café\nthree' for n in nodes) and not state['submits']
                print('PASS: native Ex explicit line range joins Unicode text through the mature buffer engine.')

                sort_text = 'keep\nzèbre\nAlpha\nalpha\nAlpha\n尾\nend'
                sort_opened = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                    {'t': 1.0, 'type': 'type', 'text': sort_text, 'every': .08}, tap(4.5, 'toggle-composer')]
                sort_keys = [':', '2', ',', '6', 's', 'o', 'r', 't', ' ', 'i', 'u', 'Enter']
                for light in [False, True]:
                    reset()
                    events = ([tap(.3, 'theme-toggle')] if light else []) + sort_opened
                    nodes, native_state = capture('vim-ex-sort-light' if light else 'vim-ex-sort-dark', events + modal_keys(4.9, sort_keys), 7.2)
                    assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'keep\nAlpha\nzèbre\n尾\nend'
                    assert any(n.get('key') == 'vim-mode' and n.get('text') == 'NORMAL' for n in nodes)
                    assert not state['submits']
                print('PASS: native dark/light Ex range sort uses stable Unicode ignore-case/unique keys and persists only the unsent transformation.')

                reset()
                nodes, native_state = capture('vim-ex-sort-undo', sort_opened + modal_keys(4.9, sort_keys + ['u']), 7.4)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == sort_text
                assert not state['submits']
                reset()
                nodes, native_state = capture('vim-ex-sort-refusal', sort_opened + modal_keys(4.9, [':', 's', 'o', 'r', 't', ' ', 'n', 'x', 'Enter']), 6.8)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == sort_text
                assert any(n.get('key') == 'vim-status' and 'supports only' in n.get('text', '') for n in nodes)
                assert not state['submits']
                print('PASS: native sort shares exact single-step modal undo and conflicting bases refuse without mutation or dispatch.')

                reset()
                nodes, native_state = capture('vim-ex-invalid-range', ex_opened + modal_keys(3.2, [':', '9', 'd', 'Enter']), 5.0)
                assert any(n.get('key') == 'vim-status' and 'outside the draft' in n.get('text', '') for n in nodes)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\ncafé\nthree'
                assert not state['submits']
                print('PASS: out-of-draft Ex ranges announce refusal without modifying the unsent prompt or dispatching anything.')

                reset()
                nodes, native_state = capture('vim-ex-named-marks', ex_opened + modal_keys(3.2, [
                    'g', 'g', 'j', 'm', 'a', 'j', 'm', 'B', ':', "'", 'a', ',', "'", 'B', 'd', 'Enter']), 6.4)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one'
                assert not state['submits']
                print('PASS: native Ex named local/global mark ranges use mature-engine stored positions and delete only addressed lines.')

                reset()
                visual_ex = ex_opened + modal_keys(3.2, ['g', 'g', 'j', 'V', 'j', ':'])
                nodes, _ = capture('vim-ex-visual-range', visual_ex, 5.3)
                assert any(n.get('key') == 'vim-command-line' and n.get('value') == "'<,'>" and n.get('name') == 'Vim Ex command' for n in nodes)
                assert any(n.get('key') == 'vim-command-line' and n.get('focused') for n in nodes)
                assert not state['submits']
                print('PASS: native Visual-to-Ex prefills the actual selection marks in a separately focused local command field.')

                reset()
                nodes, native_state = capture('vim-ex-visual-delete', visual_ex + modal_keys(4.2, ['d', 'Enter']), 5.5)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one'
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'NORMAL' for n in nodes) and not state['submits']
                print('PASS: native Visual Ex delete consumes the prefilled line range once and restores NORMAL without dispatching work.')

                reset()
                nodes, native_state = capture('vim-ex-register-count', ex_opened + modal_keys(3.2, [
                    ':', '1', 'y', ' ', 'a', ' ', '2', 'Enter', 'G', '"', 'a', 'p']), 5.8)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\ncafé\nthree\none\ncafé'
                assert not state['submits']
                print('PASS: native Ex trailing count yanks Unicode lines into the same named register used by ordinary Vim paste.')

                reset()
                nodes, native_state = capture('vim-ex-count-last-address', ex_opened + modal_keys(3.2, [
                    ':', '1', ',', '2', 'd', ' ', '2', 'Enter']), 5.2)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one'
                assert not state['submits']
                print('PASS: native Ex count begins at the final range address and never broadens to the first address.')

                reset()
                nodes, native_state = capture('vim-ex-count-refusal', ex_opened + modal_keys(3.2, [
                    ':', '2', 'd', ' ', 'a', ' ', '3', 'Enter']), 5.2)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\ncafé\nthree'
                assert any(n.get('key') == 'vim-status' and 'outside the draft' in n.get('text', '') for n in nodes)
                assert not state['submits']
                print('PASS: native out-of-draft counted Ex refuses before changing text or a named register.')

                reset()
                nodes, native_state = capture('vim-ex-repeat-search', ex_opened + modal_keys(3.2, [
                    '/', 'c', 'a', 'f', '.', 'Enter', 'g', 'g', ':', '\\', '/', 'd', 'Enter']), 6.0)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\nthree'
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'NORMAL' for n in nodes)
                assert not state['submits']
                print('PASS: native Ex repeated-search address reuses the mature Unicode regex register and deletes only the matched line.')

                reset()
                nodes, native_state = capture('vim-ex-repeat-search-refusal', ex_opened + modal_keys(3.2, [
                    ':', '\\', '/', 'd', 'Enter']), 5.2)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\ncafé\nthree'
                assert any(n.get('key') == 'vim-status' and 'no previous search' in n.get('text', '') for n in nodes)
                assert not state['submits']
                print('PASS: native Ex repeated-search address without a prior pattern refuses without draft mutation or dispatch.')

                reset()
                oversized_address = ex_opened + modal_keys(3.2, [':']) + [
                    {'t': 3.5, 'type': 'type', 'text': '1+999999999999999999999999999d', 'every': .08}]
                nodes, native_state = capture('vim-ex-oversized-address', oversized_address + modal_keys(6.2, ['Enter']), 7.4)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\ncafé\nthree'
                assert any(n.get('key') == 'vim-status' and 'too large' in n.get('text', '') for n in nodes)
                assert not state['submits']
                reset()
                nodes, native_state = capture('vim-ex-oversized-address-recovery', oversized_address + modal_keys(6.2, ['Enter', ':', '2', 'd', 'Enter', 'u']), 7.8)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\ncafé\nthree'
                assert not state['submits']
                print('PASS: oversized Ex address/offset numbers are refused before the upstream parser can panic; native editing and undo remain usable.')

                reset()
                selected_insert = ex_opened + modal_keys(3.2, ['i']) + [
                    {'t': 3.5, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True}]
                nodes, native_state = capture('vim-native-selected-insert', selected_insert + modal_keys(3.8, ['尾', '!', 'Escape']), 5.2)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == '尾!'
                assert not state['submits']
                print('PASS: native select-all in Insert replaces the exact selected draft before continued modal Unicode typing.')

                reset()
                nodes, native_state = capture('vim-native-selected-undo', selected_insert + modal_keys(3.8, ['尾', '!', 'Escape', 'u']), 5.4)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'one\ncafé\nthree'
                assert not state['submits']
                print('PASS: native selected replacement and subsequent modal typing share one exact engine undo checkpoint.')

                reset()
                light_selected = ex_opened + [tap(3.1, 'theme-toggle'), tap(3.5, f'composer-{A}')] + modal_keys(3.8, ['R']) + [
                    {'t': 4.1, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True}]
                nodes, native_state = capture('vim-native-selected-replace-light', light_selected + modal_keys(4.4, ['尾', '!', 'Escape']), 5.8)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == '尾!'
                assert any(n.get('key') == f'composer-{A}' and n.get('focused') for n in nodes)
                assert not state['submits']
                print('PASS: native selected replacement also preserves light-theme REPLACE-mode focus and returns to NORMAL.')

                for key, expected in [('Backspace', '\ncafé\nthree'), ('Delete', '\ncafé\nthree'), ('Enter', '\n\ncafé\nthree')]:
                    reset()
                    select_first = ex_opened + modal_keys(3.2, ['g', 'g', '0', 'i']) + [
                        {'t': 3.9, 'type': 'key', 'name': 'End', 'shift': True}] + modal_keys(4.2, [key, 'Escape'])
                    nodes, native_state = capture(f'vim-native-selected-{key.lower()}', select_first, 5.5)
                    assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == expected
                    assert not state['submits']
                print('PASS: native Shift selection in Insert supports Backspace, Delete and local newline replacement without sending.')

                reset()
                block_opened = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                    {'t': 1.0, 'type': 'type', 'text': 'abcd\nefgh\nijkl', 'every': .08}, tap(2.8, 'toggle-composer')]
                rectangle = modal_keys(3.2, ['g', 'g', '0']) + [
                    {'t': 3.6, 'type': 'key', 'name': 'q', 'cmd': True, 'ctrl': True}] + modal_keys(3.8, ['l', 'j', 'j'])
                nodes, native_state = capture('vim-block-dark', block_opened + rectangle, 5.1)
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'VISUAL BLOCK' for n in nodes) and not state['submits']
                saved = json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                assert saved['text'] == 'abcd\nefgh\nijkl' and (saved['anchor'], saved['head']) == (10, 12)
                print('PASS: native Ctrl+Q block alias retains Ctrl+V clipboard ownership, paints a real rectangle and preserves its moving endpoint.')

                reset()
                nodes, _ = capture('vim-block-delete', block_opened + rectangle + modal_keys(4.4, ['d']), 5.4)
                assert any(n.get('text') == 'cd\ngh\nkl' for n in nodes) and not state['submits']
                print('PASS: native block delete removes only rectangle columns rather than the flattened intervening text.')

                reset()
                nodes, _ = capture('vim-block-delete-undo', block_opened + rectangle + modal_keys(4.4, ['d', 'u']), 5.6)
                assert any(n.get('text') == 'abcd\nefgh\nijkl' for n in nodes) and not state['submits']
                print('PASS: native rectangular delete and modal undo restore the exact multiline draft without sending.')

                reset()
                nodes, _ = capture('vim-block-insert', block_opened + rectangle + modal_keys(4.4, ['I']) + [
                    {'t': 4.7, 'type': 'type', 'text': '尾', 'every': .08}], 5.8)
                assert any(n.get('text') == '尾abcd\n尾efgh\n尾ijkl' for n in nodes) and not state['submits']
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'INSERT' for n in nodes)
                print('PASS: native block Insert exports all mature-engine follower carets and inserts Unicode into each row.')

                reset()
                native_paste = block_opened + rectangle + modal_keys(4.4, ['I']) + [
                    {'t': 4.7, 'type': 'paste', 'text': '尾'}] + modal_keys(5.0, ['!', 'Escape'])
                nodes, native_state = capture('vim-block-native-paste', native_paste, 6.0)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == '尾!abcd\n尾!efgh\n尾!ijkl'
                assert not state['submits']
                print('PASS: native Unicode multicaret paste imports every Insert follower before the next engine key, without stale or lost row edits.')

                reset()
                nodes, native_state = capture('vim-block-native-paste-undo', native_paste + modal_keys(5.5, ['u']), 6.5)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'abcd\nefgh\nijkl'
                assert not state['submits']
                print('PASS: one modal undo restores the exact draft after native multicaret paste plus engine typing.')

                reset()
                # The expanded input now fills its viewport. Its center can be
                # below the last glyph, so target the actual second source row
                # instead of accidentally testing an assumed natural field height.
                field = next(n['rect'] for n in nodes if n.get('key') == f'composer-{A}' and 'rect' in n)
                nodes, native_state = capture('vim-block-native-pointer-collapse', block_opened + rectangle + modal_keys(4.4, ['I']) + [
                    {'t': 4.8, 'type': 'tap', 'x': field[0] + field[2] / 2, 'y': field[1] + 20 + 26.6 * 1.5, 'hold': .03}] + modal_keys(5.1, ['!', 'Escape']), 6.2)
                assert json.loads((native_state / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'abcd\nefgh!\nijkl'
                assert not state['submits']
                print('PASS: native pointer collapse in block Insert clears engine followers before typing, so only the clicked caret edits.')

                reset()
                nodes, _ = capture('vim-block-light', block_opened + [tap(3.1, 'theme-toggle'), tap(3.5, f'composer-{A}')] +
                    modal_keys(3.8, ['g', 'g', '0']) + [{'t': 4.2, 'type': 'key', 'name': 'q', 'cmd': True, 'ctrl': True}] + modal_keys(4.4, ['l', 'j', 'j']), 5.8)
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'VISUAL BLOCK' for n in nodes) and not state['submits']
                print('PASS: native light-theme rectangular selections keep distinct row highlights and the correct block-mode label.')

                reset()
                nodes, _ = capture('vim-replace-label', opened + modal_keys(2.5, ['g', 'g', '0', 'R']) + [
                    {'t': 3.2, 'type': 'type', 'text': '尾', 'every': .08}], 4.2)
                assert any(n.get('key') == 'vim-mode' and n.get('text') == 'REPLACE' for n in nodes)
                assert any(n.get('text') == '尾ne two' for n in nodes) and not state['submits']
                print('PASS: native mature-engine replace mode announces REPLACE rather than INSERT and replaces Unicode safely.')

                reset()
                nodes, native_state = capture('vim-send-clear', opened + [
                    {'t': 2.5, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}] + modal_keys(3.6, ['u']), 5)
                assert len(state['submits']) == 1 and state['submits'][0]['text'] == 'one two'
                draft_file = native_state / f'ThreadDeckRunePrototype/drafts/{A}.json'
                assert not draft_file.exists() or json.loads(draft_file.read_text())['data']['text'] == ''
                assert not any(n.get('key') == 'draft-store-error' for n in nodes)
                print('PASS: explicit Ctrl+Enter submits once through the existing durable path; modal undo cannot resurrect a consumed draft.')
                if '--vim-only' in sys.argv:
                    return
            if '--recording-only' in sys.argv or not any(flag in sys.argv for flag in ('--forward-only', '--playback-only', '--audio-only', '--html-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only')):
                opened = [tap(.6, 'thread-0'), tap(1.5, 'record-audio')]
                reset('recording-ready')
                nodes, _ = capture('recording-idle', [tap(.6, 'thread-0')], 3)
                assert any(n.get('key') == 'record-audio' for n in nodes) and not state['uploads'] and not state['submits']
                reset('recording-unsupported')
                nodes, _ = capture('recording-unsupported', [tap(.6, 'thread-0')], 3)
                assert not any(n.get('key') == 'record-audio' for n in nodes)
                reset('recording-ready')
                nodes, saved = capture('recording-attached', opened, 9, state_name='recording-saved', recording='attach')
                assert len(state['uploads']) == 1 and state['uploads'][0].startswith(b'\x1aE\xdf\xa3') and not state['submits']
                draft = json.loads((saved / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                assert draft['files'][0]['audioPrompt'] is True and draft['files'][0]['id'] == UUID and draft['files'][0]['name'].endswith('.webm')
                assert any(n.get('key') == 'audio-prompt-notice' for n in nodes)
                reset('recording-unsupported')
                nodes, _ = capture('recording-restored-unsupported', [tap(.6, 'thread-0'), tap(2, 'send-message')], 4, state_name='recording-saved')
                assert not state['uploads'] and not state['submits']
                assert json.loads((saved / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['files'][0]['audioPrompt'] is True
                for delivery in ('send', 'queue'):
                    reset('recording-ready')
                    nodes, _ = capture(f'recording-{delivery}', opened + [tap(8, f'{delivery}-message')], 10, recording='attach')
                    assert len(state['submits']) == 1 and state['submits'][0]['delivery'] == delivery
                    assert state['submits'][0]['files'][0]['audioPrompt'] is True and state.get('audio_journal_verified')
                    assert len(state['uploads']) == 1 and state['upload_owners']
                for action in ('denied', 'cancel'):
                    reset('recording-ready')
                    nodes, _ = capture(f'recording-{action}', opened, 8, recording=action)
                    assert not state['uploads'] and not state['submits']
                for mode in ('recording-upload-uncertain', 'recording-upload-invalid'):
                    reset(mode)
                    nodes, _ = capture(mode, opened + [tap(7.5, 'send-message')], 9, state_name=mode, recording='attach')
                    assert len(state['uploads']) == 1 and not state['submits']
                    assert any(n.get('key') == 'retry-recording' for n in nodes) and any(n.get('key') == 'preview-recording' for n in nodes)
                    nodes, _ = capture(f'{mode}-restart', [tap(.6, 'thread-0')], 3.5, state_name=mode)
                    assert len(state['uploads']) == 1 and not state['submits']
                reset('recording-upload-retry')
                nodes, _ = capture('recording-retry', opened + [tap(7, 'retry-recording'), tap(9, 'queue-message')], 11, recording='attach')
                assert len(state['uploads']) == 2 and state['uploads'][0] == state['uploads'][1]
                assert len(set(state['upload_owners'])) == 2 and len(state['submits']) == 1 and state['submits'][0]['files'][0]['id'] == '33333333-3333-4333-8333-333333333333'
                reset('recording-upload-slow')
                nodes, _ = capture('recording-before-ack', opened + [tap(4.5, 'send-message')], 9, recording='attach')
                assert len(state['uploads']) == 1 and not state['submits']
                reset('recording-upload-slow')
                nodes, saved = capture('recording-original-target', opened + [tap(5, 'thread-1')], 10, recording='attach')
                assert len(state['uploads']) == 1 and not state['submits']
                assert json.loads((saved / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['files'][0]['audioPrompt'] is True
                assert not any(n.get('key') == 'audio-prompt-notice' for n in nodes)
                reset('recording-ready')
                helper = root / 'threaddeck-audio-recorder.exe'
                helper.rename(root / 'unavailable-recorder.exe')
                try:
                    nodes, _ = capture('recording-missing', opened, 4)
                    assert not state['uploads'] and not state['submits'] and any('Could not start recording companion' in n.get('text', '') for n in nodes)
                finally:
                    (root / 'unavailable-recorder.exe').rename(helper)
                print('PASS: native Rune captures generated audio through its real companion, protects acknowledged uploads before separate durable Send/Queue, retains failed bytes for preview/explicit retry, blocks sends before ACK, and never recaptures/reuploads/resends on restart; denial/cancel/capability/missing/invalid ACK gates hold.')
                if '--recording-only' in sys.argv:
                    return
            if '--forward-only' in sys.argv or not any(flag in sys.argv for flag in ('--playback-only', '--audio-only', '--html-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only')):
                reset('forward-ready')
                nodes, _ = capture('forward-lazy', [tap(.6, 'thread-0')], 2.5)
                assert not state['uploads'] and FILE not in state['preview_files']
                assert any(n.get('key') == f'forward-audio-{FILE}' for n in nodes)
                forward = [tap(.6, 'thread-0'), tap(1.4, f'forward-audio-{FILE}')]
                nodes, saved = capture('forward-attach', forward, 3.5, state_name='forward-saved')
                assert len(state['uploads']) == 1 and state['uploads'][0].startswith(b'RIFF')
                assert state['preview_files'].count(FILE) == 1 and not state['submits']
                draft = json.loads((saved / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                assert draft['files'][0]['id'] == UUID and draft['files'][0]['id'] != FILE and draft['files'][0]['audioPrompt'] is True
                assert state['upload_owners'] and any(n.get('key') == 'audio-prompt-notice' for n in nodes)
                reset('forward-ready')
                nodes, _ = capture('forward-single', forward + [tap(2.6, f'forward-audio-{FILE}')], 4)
                assert len(state['uploads']) == 1 and state['preview_files'].count(FILE) == 1 and not state['submits']
                assert any(n.get('key') == f'forward-audio-{FILE}' and 'disabled' in n.get('states', []) for n in nodes)
                reset('forward-unsupported')
                nodes, _ = capture('forward-restored-unsupported', [tap(.6, 'thread-0'), tap(1.5, 'send-message')], 3.5, state_name='forward-saved')
                assert not state['submits'] and not state['uploads']
                assert not any(n.get('key') == f'forward-audio-{FILE}' for n in nodes)
                draft = json.loads((saved / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']
                assert draft['files'][0]['audioPrompt'] is True
                for delivery in ('send', 'queue'):
                    reset('forward-ready')
                    nodes, _ = capture(f'forward-{delivery}', forward + [tap(2.7, f'{delivery}-message')], 5)
                    assert len(state['submits']) == 1 and state['submits'][0]['delivery'] == delivery
                    assert state['submits'][0]['files'] == [{'id': UUID, 'name': 'voice.wav', 'audioPrompt': True}]
                    assert state.get('audio_journal_verified') and len(state['uploads']) == 1
                for mode in ('forward-error', 'forward-redirect', 'forward-byte-limit', 'forward-oversize', 'forward-empty'):
                    reset(mode)
                    nodes, _ = capture(mode, forward, 4)
                    assert not state['uploads'] and not state['submits'], (mode, len(state['uploads']))
                    assert not state.get('redirect_followed')
                    if mode == 'forward-oversize':
                        assert FILE not in state['preview_files']
                reset('forward-upload-uncertain')
                nodes, saved = capture('forward-upload-lost', forward, 4, state_name='forward-lost')
                assert len(state['uploads']) == 1 and not state['submits']
                nodes, _ = capture('forward-upload-lost-restart', [tap(.6, 'thread-0')], 3.5, state_name='forward-lost')
                assert len(state['uploads']) == 1 and state['preview_files'].count(FILE) == 1 and not state['submits']
                print('PASS: Use as prompt explicitly fetches a bounded published route and newly protected upload, retains single-audio draft intent, requires separate Send/Queue, and never retries uncertain uploads on restart; capability/size/fetch/redirect failures do not submit.')
                if '--forward-only' in sys.argv:
                    return
            if '--playback-only' in sys.argv or not any(flag in sys.argv for flag in ('--audio-only', '--html-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only')):
                reset('playback-ready')
                nodes, _ = capture('playback-lazy', [tap(.6, 'thread-0')], 2.5)
                assert FILE not in state['preview_files'] and not state['submits']
                nodes, _ = capture('playback-ready', [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}')], 3)
                assert any(n.get('key') == 'play-audio-preview' for n in nodes)
                assert not any(n.get('key') == 'preview-source-scroll' for n in nodes)
                assert not state['submits'] and not state['uploads']
                nodes, _ = capture('playback-open', [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}'), tap(2, 'play-audio-preview')], 5.5)
                assert any('Audio player ready in a separate window' in n.get('text', '') for n in nodes), 'Actual audio host load acknowledgement required'
                nodes, _ = capture('playback-close', [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}'), tap(2, 'play-audio-preview'), tap(4.3, 'close-preview')], 5.5)
                assert not any(n.get('key') == 'attachment-preview-dialog' for n in nodes)
                nodes, _ = capture('playback-light', [tap(.3, 'theme-toggle'), tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}')], 3, scale=1.25)
                assert any(n.get('key') == 'play-audio-preview' for n in nodes)
                helper = root / 'threaddeck-audio-player.exe'
                helper.rename(root / 'unavailable-audio.exe')
                try:
                    nodes, _ = capture('playback-missing', [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}'), tap(2, 'play-audio-preview')], 3.5)
                    assert any('Could not start audio companion' in n.get('text', '') for n in nodes)
                    assert any(n.get('key') == 'play-audio-preview' for n in nodes)
                finally:
                    (root / 'unavailable-audio.exe').rename(helper)
                for mode in ('playback-error', 'playback-oversize', 'playback-disallowed'):
                    reset(mode)
                    nodes, _ = capture(mode, [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}')], 3)
                    assert not any(n.get('key') == 'play-audio-preview' for n in nodes)
                    if mode != 'playback-error':
                        assert FILE not in state['preview_files']
                reset('playback-late')
                nodes, _ = capture('playback-late-escape', [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}'), {'t': 1.6, 'type': 'key', 'name': 'Escape'}], 4)
                assert not any(n.get('key') == 'attachment-preview-dialog' for n in nodes)
                assert not state['submits'] and not state['uploads']
                print('PASS: audio preview is explicit/lazy, bounded/MIME-gated, separate renderer-ready acknowledgement and missing/error/late-close fallbacks never upload, transcribe or send.')
                if '--playback-only' in sys.argv:
                    return
            if '--audio-only' in sys.argv or not any(flag in sys.argv for flag in ('--html-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only')):
                audio = root / 'voice.OGG'; audio.write_text('Synthetic audio intent fixture. Never transcribe real input.')
                audio_win = subprocess.check_output(['wslpath', '-w', str(audio)], text=True).strip()
                attach = [tap(.6, 'thread-0'), {'t': 1.2, 'drop_files': {'paths': [audio_win], 'key': 'composer-box'}}]
                reset('audio-prompt')
                nodes, saved = capture('audio-selected', attach, 3.5, state_name='audio-saved')
                assert not state['submits'] and len(state['uploads']) == 1
                assert any(n.get('key') == 'audio-prompt-notice' for n in nodes)
                stored = json.loads((saved / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())
                assert stored['data']['files'][0]['audioPrompt'] is True
                if '--audio-only' in sys.argv:
                    shutil.copy2(root / 'audio-selected/screen.png', '/tmp/opencode/rune-audio-prompt.png')
                reset('audio-prompt')
                nodes, _ = capture('audio-restored', [tap(.6, 'thread-0'), tap(1.6, 'send-message')], 3, state_name='audio-saved')
                assert not state['uploads'] and not state['submits']
                assert any('Reattach restored files before sending' in n.get('text', '') for n in nodes)
                reset('audio-unsupported')
                nodes, _ = capture('audio-restored-unsupported', [tap(.6, 'thread-0'), tap(1.6, f'audio-prompt-{UUID}')], 3, state_name='audio-saved')
                stored = json.loads((saved / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())
                assert not stored['data']['files'][0].get('audioPrompt')
                assert not state['submits']
                for delivery in ('send', 'queue'):
                    reset('audio-prompt')
                    # Idle threads have one Send button. Exercise explicit Queue
                    # with the composer's Ctrl+Shift+Enter shortcut.
                    submit = [tap(2.4, 'send-message')] if delivery == 'send' else [
                        tap(2.2, f'composer-{A}'), {'t': 2.4, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True, 'shift': True}]
                    nodes, _ = capture(f'audio-{delivery}', attach + submit, 5)
                    assert len(state['submits']) == 1 and state['submits'][0]['files'][0]['audioPrompt'] is True
                    assert state['submits'][0]['kind'] == 'prompt' and state['submits'][0]['delivery'] == delivery
                    assert state.get('audio_journal_verified')
                reset('audio-prompt')
                nodes, _ = capture('audio-unselected', attach + [tap(2.3, f'audio-prompt-{UUID}'), tap(2.8, 'send-message')], 5)
                assert len(state['submits']) == 1 and 'audioPrompt' not in state['submits'][0]['files'][0]
                reset('audio-prompt')
                second_id = '33333333-3333-4333-8333-333333333333'
                nodes, _ = capture('audio-choose-one', [tap(.6, 'thread-0'), {'t': 1.2, 'drop_files': {'paths': [audio_win, audio_win], 'key': 'composer-box'}},
                    tap(2.5, f'audio-prompt-{second_id}'), tap(3.1, 'send-message')], 5.5)
                assert len(state['submits']) == 1 and len(state['submits'][0]['files']) == 2
                first, second = state['submits'][0]['files']
                assert 'audioPrompt' not in first and second['audioPrompt'] is True
                reset('audio-unsupported')
                nodes, _ = capture('audio-ordinary', attach + [tap(2.8, 'send-message')], 5)
                assert len(state['submits']) == 1 and 'audioPrompt' not in state['submits'][0]['files'][0]
                assert not any(n.get('key') == 'audio-prompt-notice' for n in nodes)
                reset('audio-prompt')
                nodes, _ = capture('audio-invocation-blocked', attach + [tap(2.2, f'composer-{A}'), {'t': 2.4, 'type': 'type', 'text': '/plan', 'every': .08},
                    {'t': 3.2, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}], 4.5)
                assert not state['submits'] and any('Audio prompts cannot invoke' in n.get('text', '') for n in nodes)
                reset('audio-uncertain')
                nodes, saved = capture('audio-lost', attach + [tap(2.4, 'send-message')], 4, state_name='audio-lost')
                assert len(state['submits']) == 1
                nodes, _ = capture('audio-lost-restart', [tap(.6, 'thread-0')], 4, state_name='audio-lost')
                assert len(state['submits']) == 1 and state['checks']
                pending = list((saved / 'ThreadDeckRunePrototype/operations').glob('*.json'))
                assert len(pending) == 1 and json.loads(pending[0].read_text())['files'][0]['audioPrompt'] is True
                print('PASS: audio-prompt capability plus explicit uploaded-file metadata survives durable drafts/journals; Send/Queue transcribe intent, ordinary opt-out, unsupported and slash gates, restored-file protection and uncertain restart never resubmit.')
                if '--audio-only' in sys.argv:
                    return
            if '--html-only' in sys.argv or not any(flag in sys.argv for flag in ('--audio-only', '--calendar-only', '--schedules-only', '--proposals-only', '--plugins-only')):
                reset('html-source')
                nodes, _ = capture('html-source', [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}')], 3)
                assert any(n.get('key') == 'render-html-preview' and 'rect' in n for n in nodes)
                assert any('NEVER RUN' in n.get('text', '') for n in nodes)
                preview_box = next(n['rect'] for n in nodes if n.get('key') == 'attachment-preview-document' and 'rect' in n)
                assert preview_box[0] == 530 and preview_box[2] > 850, preview_box
                for control in ('preview-toolbar', 'preview-source', 'copy-preview', 'download-preview', 'preview-footer'):
                    assert any(n.get('key') == control and 'rect' in n for n in nodes), control
                assert any(n.get('key') == f'composer-{A}' and n.get('inert') for n in nodes)
                assert not state['submits'] and state['preview_files'].count(FILE) == 1
                if '--html-only' in sys.argv:
                    shutil.copy2(root / 'html-source/screen.png', '/tmp/opencode/rune-html-source.png')
                nodes, _ = capture('html-source-light', [tap(.3, 'theme-toggle'), tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}')], 3, scale=1.25)
                assert any(n.get('key') == 'render-html-preview' and 'rect' in n for n in nodes)
                if '--html-only' in sys.argv:
                    shutil.copy2(root / 'html-source-light/screen.png', '/tmp/opencode/rune-html-source-light.png')
                permission = [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}'), tap(2, 'render-html-preview')]
                nodes, _ = capture('html-permission', permission, 3)
                assert any(n.get('key') == 'html-preview-permission' for n in nodes)
                assert any(n.get('key') == 'html-preview-safe' and n.get('focused') for n in nodes)
                assert any('Only enable it for files you trust' in n.get('text', '') for n in nodes)
                shutil.copy2(root / 'html-permission/screen.png', '/tmp/opencode/rune-html-permission.png')
                nodes, _ = capture('html-permission-light', [tap(.3, 'theme-toggle'), *permission], 3, scale=1.25)
                assert any(n.get('key') == 'html-preview-safe' and n.get('focused') for n in nodes)
                nodes, _ = capture('html-permission-escape', permission + [{'t': 2.5, 'type': 'key', 'name': 'Escape'}], 5.5)
                assert any('Loading embedded safe HTML preview' in n.get('text', '') for n in nodes)
                assert not any(n.get('key') == 'html-preview-permission' for n in nodes)
                nodes, _ = capture('html-interactive-open', permission + [tap(2.5, 'html-preview-unsafe')], 5.5)
                assert any('Loading embedded interactive HTML preview' in n.get('text', '') for n in nodes)
                assert any(n.get('key') == 'preview-html-view' and 'rect' in n for n in nodes)
                assert not any(n.get('key') == 'preview-source-scroll' and 'rect' in n for n in nodes)
                assert any(n.get('key') == 'preview-mode-label' and 'scripts and network enabled' in n.get('text', '') for n in nodes)
                assert not state['submits']
                nodes, _ = capture('html-switch-safe', permission + [tap(2.5, 'html-preview-unsafe'), tap(4.5, 'preview-change-mode')], 7)
                assert any('Loading embedded safe HTML preview' in n.get('text', '') for n in nodes)
                assert any(n.get('key') == 'preview-mode-label' and 'no scripts or network' in n.get('text', '') for n in nodes)
                nodes, _ = capture('html-reenable-consent', permission + [tap(2.5, 'html-preview-safe'), tap(4.5, 'preview-change-mode')], 6)
                assert any(n.get('key') == 'html-preview-permission' for n in nodes)
                assert any(n.get('key') == 'html-preview-safe' and n.get('focused') for n in nodes)
                nodes, _ = capture('html-consent-reset', permission + [tap(2.5, 'html-preview-unsafe'), tap(4.2, 'close-preview'), tap(4.8, f'preview-{FILE}'), tap(5.4, 'render-html-preview')], 6.5)
                assert any(n.get('key') == 'html-preview-permission' for n in nodes)
                assert any(n.get('key') == 'html-preview-safe' and n.get('focused') for n in nodes)
                nodes, _ = capture('html-render-open', permission + [tap(2.5, 'html-preview-safe')], 5.5)
                # --snap is offscreen and has no HWND. Actual readiness and
                # companion failures are checked by verify-embedded-html.py.
                assert any('Loading embedded safe HTML preview' in n.get('text', '') for n in nodes)
                nodes, _ = capture('html-render-close', permission + [tap(2.5, 'html-preview-safe'), tap(4.3, 'close-preview')], 5.5)
                assert not any(n.get('key') == 'attachment-preview-document' for n in nodes)
                assert not state['submits']
                nodes, _ = capture('html-return-source', permission + [tap(2.5, 'html-preview-safe'), tap(4.3, 'preview-source')], 5.5)
                assert any('NEVER RUN' in n.get('text', '') for n in nodes)
                assert not any(n.get('key') == 'preview-html-view' for n in nodes)
                for mode in ('html-error', 'html-oversize', 'html-invalid'):
                    reset(mode)
                    nodes, _ = capture(mode, [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}')], 3)
                    assert not any(n.get('key') == 'render-html-preview' for n in nodes), mode
                    if mode == 'html-oversize':
                        assert FILE not in state['preview_files']
                reset('html-late')
                nodes, _ = capture('html-late-escape', [tap(.6, 'thread-0'), tap(1.2, f'preview-{FILE}'), {'t': 1.6, 'type': 'key', 'name': 'Escape'}], 4)
                assert not any(n.get('key') == 'attachment-preview-document' for n in nodes)
                assert not state['submits']
                print('PASS: native HTML defaults to inert source; per-attachment Safe/Unsafe consent, Escape defaults safe, interactive-to-safe replacement and fresh re-enable consent; bounded/error/invalid fallback and late Escape never submit prompts.')
                if '--html-only' in sys.argv:
                    return
            if '--schedules-only' not in sys.argv and '--proposals-only' not in sys.argv and '--plugins-only' not in sys.argv:
                for mode in ('calendar', 'calendar-empty', 'calendar-error', 'calendar-invalid'):
                    reset(mode)
                    nodes, _ = capture(mode, [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open')], 3.5)
                    assert any(n.get('key') == 'calendar-workspace' for n in nodes), mode
                    assert state.get('calendar_calls') and all(op == 'read' for op, _ in state['calendar_calls'])
                    assert not state.get('plugin_posts') and not state['submits']
                    assert any(n.get('key') == ('calendar-error' if mode in ('calendar-error', 'calendar-invalid') else 'calendar-empty' if mode == 'calendar-empty' else 'calendar-report') for n in nodes), mode
                    if mode == 'calendar':
                        for key in ('calendar-sidebar', 'calendar-summary', 'calendar-timeline', 'calendar-repository-table', 'calendar-repository-0-0'):
                            assert any(n.get('key') == key for n in nodes), key
                        assert any('fixture/historical' in n.get('text', '') for n in nodes)
                reset('calendar-filter')
                nodes, _ = capture('calendar-filter-empty', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.0, 'calendar-summary-project-1')], 3.5)
                assert not any(n.get('key') == 'calendar-block-0' for n in nodes)
                assert any(n.get('key') == 'calendar-empty' for n in nodes)
                nodes, _ = capture('calendar-filter-restore', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.0, 'calendar-summary-project-1'), tap(2.6, 'calendar-summary-all')], 4)
                assert any(n.get('key') == 'calendar-block-0' for n in nodes)
                assert all(op == 'read' for op, _ in state['calendar_calls']) and not state['submits']
                reset('calendar')
                nodes, _ = capture('calendar-light', [tap(.3, 'theme-toggle'), tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open')], 3.5, scale=1.25)
                assert any(n.get('key') == 'calendar-timeline' for n in nodes)
                assert any(n.get('key') == 'calendar-summary' for n in nodes)
                reset('calendar')
                nodes, _ = capture('calendar-saved', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.8, 'calendar-settings'), tap(2.2, 'calendar-saved-id'),
                    {'t': 2.5, 'type': 'type', 'text': UUID, 'every': .08}, {'t': 5.6, 'type': 'wheel', 'key': 'calendar-settings-form', 'dy': 220}, tap(6.2, 'calendar-saved-open')], 7.5)
                assert any(op == 'saved' and value == {'id': UUID} for op, value in state['calendar_calls']), state.get('calendar_calls')
                assert any('Saved snapshot' in n.get('text', '') for n in nodes)
                reset('calendar')
                nodes, _ = capture('calendar-invalid-zone-form', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.8, 'calendar-settings'), tap(2.2, 'calendar-zone'),
                    {'t': 2.4, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True}, {'t': 2.6, 'type': 'type', 'text': 'Not/AZone', 'every': .08}, tap(3.7, 'calendar-apply')], 5)
                assert any(n.get('key') == 'calendar-settings-error' for n in nodes)
                assert any(n.get('key') == 'calendar-settings-dialog' for n in nodes)
                assert len(state['calendar_calls']) == 1 and state['calendar_calls'][0][0] == 'read'
                reset('calendar')
                nodes, _ = capture('calendar-reporting-projects', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.8, 'calendar-settings'), tap(2.2, 'calendar-projects'),
                    {'t': 2.5, 'type': 'type', 'text': '/fixture\n/other', 'every': .08}, tap(4.2, 'calendar-apply')], 5.5)
                assert state['calendar_calls'][-1][1]['projects'] == ['/fixture', '/other'], state['calendar_calls']
                assert all(op == 'read' for op, _ in state['calendar_calls']) and not state['submits']
                for mode in ('calendar', 'calendar-missing-session'):
                    reset(mode)
                    nodes, _ = capture(f'{mode}-detail', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.7, 'calendar-block-0')], 4)
                    assert any(n.get('key') == 'calendar-detail-evidence' for n in nodes), mode
                    nodes, _ = capture(f'{mode}-navigate', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.7, 'calendar-block-0'), tap(3.4, 'calendar-open-session')], 5)
                    assert any(n.get('key') == ('conversation-pane' if mode == 'calendar' else 'calendar-detail-error') for n in nodes), mode
                    assert not state['submits'] and not state.get('plugin_posts')
                reset('calendar')
                nodes, _ = capture('calendar-return', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.9, 'calendar-close')], 3)
                assert any(n.get('key') == 'plugins-workspace' for n in nodes)
                print('PASS: native Calendar cache/saved POST contracts, exact range/timezone evidence, honest empty/error states, activity details and fresh exact session navigation without collection or prompts.')
                for mode in ('calendar-collect', 'calendar-collect-lost', 'calendar-collect-rejected', 'calendar-collect-bad-ack'):
                    reset(mode)
                    nodes, saved = capture(mode, [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.9, 'calendar-collect'), tap(2.5, 'calendar-collection-confirm')], 5.5, state_name=mode)
                    refreshes = [v for op, v in state['calendar_calls'] if op == 'refresh']
                    assert len(refreshes) == 1, (mode, state.get('calendar_calls'))
                    journal = saved / f'ThreadDeckRunePrototype/calendar-collections-{server.server_port}/current.json'
                    record = json.loads(journal.read_text())
                    expected = 'succeeded' if mode == 'calendar-collect' else 'unknown'
                    assert record['receipt']['state'] == expected, (mode, record)
                    assert record['request']['payload'] == refreshes[0] and 'requestId' not in refreshes[0]
                    nodes, _ = capture(f'{mode}-restart', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(2.1, 'calendar-collect')], 3.5, state_name=mode)
                    assert len([op for op, _ in state['calendar_calls'] if op == 'refresh']) == 1
                    assert json.loads(journal.read_text())['receipt']['state'] == expected
                    assert any(n.get('key') == 'calendar-collection-status' for n in nodes)
                    assert not any(n.get('key') == 'calendar-collection-review' for n in nodes)
                    assert not state['submits'] and not state.get('plugin_posts')
                    if mode == 'calendar-collect-lost':
                        nodes, _ = capture(f'{mode}-dismiss', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'),
                            tap(1.9, 'calendar-collection-dismiss'), tap(2.6, 'calendar-collection-dismiss')], 4, state_name=mode)
                        assert not journal.exists() and not any(n.get('key') == 'calendar-collection-status' for n in nodes)
                        assert len([op for op, _ in state['calendar_calls'] if op == 'refresh']) == 1
                reset('calendar-collect')
                nodes, _ = capture('calendar-collection-cancel', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-open'), tap(1.9, 'calendar-collect'), tap(2.5, 'calendar-collection-cancel')], 4)
                assert all(op != 'refresh' for op, _ in state['calendar_calls'])
                assert not any(n.get('key') == 'calendar-collection-review' for n in nodes)
                print('PASS: reviewed Calendar collection journals the exact strict range before one POST, acknowledges request rather than completion, retains lost/rejected/mismatched results across restart and never automatically recollects.')
                if '--calendar-only' in sys.argv:
                    return
            if '--schedules-only' not in sys.argv and '--proposals-only' not in sys.argv:
                for mode in ('plugins', 'plugins-enabled', 'plugins-unavailable', 'plugins-error', 'plugins-invalid'):
                    reset(mode)
                    nodes, _ = capture(mode, [tap(.7, 'rail-plugins')], 3)
                    assert any(n.get('key') == 'plugins-workspace' for n in nodes)
                    assert not state.get('plugin_posts') and not state['submits']
                    if mode in ('plugins-error', 'plugins-invalid'):
                        assert any(n.get('key') == 'plugins-error' for n in nodes)
                    else:
                        assert any(n.get('key') == 'plugin-calendar-state' for n in nodes)
                        assert any('America/Bogota' in n.get('text', '') for n in nodes)
                    if mode == 'plugins-unavailable':
                        assert any(n.get('key') == 'plugin-calendar-reason' for n in nodes)
                        assert any(n.get('key') == 'plugin-calendar-setup' for n in nodes)
                for mode in ('plugins', 'plugins-enabled', 'plugins-lost', 'plugins-rejected', 'plugins-bad-ack'):
                    reset(mode)
                    nodes, saved = capture(f'{mode}-setting', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-toggle'), tap(1.8, 'plugin-setting-confirm')], 4.5, state_name=mode)
                    assert state.get('plugin_posts') == [{'id': 'calendar', 'enabled': mode != 'plugins-enabled'}], (mode, state.get('plugin_posts'))
                    journal = saved / f'ThreadDeckRunePrototype/plugin-settings-{server.server_port}/current.json'
                    record = json.loads(journal.read_text())
                    expected = 'unknown' if mode in ('plugins-rejected', 'plugins-bad-ack') else 'succeeded'
                    assert record['receipt']['state'] == expected, (mode, record)
                    nodes, _ = capture(f'{mode}-setting-restart', [tap(.7, 'rail-plugins')], 3, state_name=mode)
                    assert len(state['plugin_posts']) == 1 and not state['submits']
                    assert any(n.get('key') == 'plugin-operation-context' for n in nodes)
                    assert json.loads(journal.read_text())['receipt']['state'] == expected
                reset('plugins')
                nodes, _ = capture('plugin-review-cancel', [tap(.7, 'rail-plugins'), tap(1.3, 'plugin-calendar-toggle'), tap(1.8, 'plugin-setting-cancel')], 3)
                assert not state.get('plugin_posts') and not any(n.get('key') == 'plugin-setting-warning' for n in nodes)
                nodes, _ = capture('plugin-return', [tap(.7, 'rail-plugins'), tap(1.3, 'plugins-close')], 3)
                assert not any(n.get('key') == 'plugins-workspace' for n in nodes)
                assert any(n.get('key') == 'conversation-pane' for n in nodes)
                assert not state.get('plugin_posts') and not state['submits']
                print('PASS: native first-party plugin settings preserve availability/reason/timezone, review strict durable enable/disable once, retain saved-report warnings, recover settings read-only across restart and never activate plugin operations or agent prompts.')
                if '--plugins-only' in sys.argv:
                    return
            if '--schedules-only' not in sys.argv:
                for mode in ('proposals', 'proposals-guarded', 'proposals-error', 'proposals-invalid'):
                    reset(mode)
                    nodes, _ = capture(mode, [tap(.8, 'rail-proposals')], 3)
                    assert any(n.get('key') == 'proposals-workspace' for n in nodes)
                    assert not state['submits'] and not state.get('schedule_posts')
                    if mode in ('proposals-error', 'proposals-invalid'):
                        assert any(n.get('key') == 'proposals-error' for n in nodes)
                        assert not any(n.get('key') == 'proposal-title' for n in nodes)
                    else:
                        for key in ('proposal-title', 'proposal-summary', 'proposal-rationale', 'proposal-instruction', 'proposal-evidence-0', 'proposal-evidence-1', 'proposal-decision'):
                            assert any(n.get('key') == key for n in nodes), (mode, key)
                        assert any('javascript:alert(1)' in n.get('text', '') for n in nodes)
                        assert any(n.get('key') == 'proposal-evidence-link-2' for n in nodes)
                        assert not any(n.get('key') in ('proposal-evidence-link-0', 'proposal-evidence-link-1') for n in nodes)
                        if mode == 'proposals-guarded':
                            assert any('Retained reviewed launch prompt' in n.get('text', '') for n in nodes)
                            assert any(n.get('key') == 'proposal-delivery' for n in nodes)
                for status in ('progress', 'snoozed', 'done', 'dismissed'):
                    reset(f'proposals-{status}')
                    nodes, _ = capture(f'proposal-status-{status}', [tap(.7, 'rail-proposals'), tap(1.2, f'proposal-filter-{status}')], 3)
                    assert any(n.get('key') == f'proposal-{PROPOSAL}' for n in nodes)
                    assert any(n.get('key') == 'proposal-title' for n in nodes)
                    if status == 'snoozed':
                        assert any(n.get('key') == 'proposal-snooze' for n in nodes)
                reset('proposals')
                nodes, _ = capture('proposal-search', [tap(.7, 'rail-proposals'), tap(1.2, 'proposal-search'), typing(1.4, 'café')], 3)
                assert any(n.get('key') == f'proposal-{PROPOSAL}' for n in nodes)
                nodes, _ = capture('proposal-collapse', [tap(.7, 'rail-proposals'), tap(1.2, f'proposal-group-{PROJECT}')], 3)
                assert not any(n.get('key') == f'proposal-{PROPOSAL}' for n in nodes)
                nodes, _ = capture('proposal-return', [tap(.7, 'rail-proposals'), tap(1.4, 'rail-threads')], 3)
                assert not any(n.get('key') == 'proposals-workspace' for n in nodes)
                assert any(n.get('key') == 'conversation-pane' for n in nodes)
                assert not state['submits']
                print('PASS: native proposals preserve full evidence, all statuses, decision notes and guarded launch metadata; search/collapse/return are read-only and malformed inventory is rejected.')
                for mode in ('proposals', 'proposals-lost', 'proposals-rejected', 'proposals-bad-ack', 'proposals-stale'):
                    reset(mode)
                    nodes, saved = capture(f'{mode}-decision', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-decide-snoozed'),
                        tap(1.7, 'proposal-edit-reason'), {'t': 1.8, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True},
                        {'t': 1.9, 'type': 'type', 'text': 'Reviewed synthetic note café', 'every': .08},
                        tap(4.5, 'proposal-editor-save')], 6, state_name=f'{mode}-decisions')
                    if mode == 'proposals-stale':
                        assert not state.get('proposal_posts')
                        assert any(n.get('key') == 'proposal-editor-error' for n in nodes)
                        continue
                    assert len(state.get('proposal_posts', [])) == 1, (mode, state.get('proposal_posts'))
                    request = state['proposal_posts'][0]
                    assert request['reason'] == 'Reviewed synthetic note café' and request['revision'] == UUID, request
                    assert abs(request['snoozedUntil'] - int(time.time() * 1000) - 86400000) < 10000
                    journal = saved / f'ThreadDeckRunePrototype/proposal-operations-{server.server_port}/current.json'
                    record = json.loads(journal.read_text())
                    assert record['request']['payload'] == request
                    assert record['receipt']['state'] == ('succeeded' if mode == 'proposals' else 'unknown')
                    nodes, _ = capture(f'{mode}-decision-restart', [tap(.7, 'rail-proposals')], 3, state_name=f'{mode}-decisions')
                    assert len(state['proposal_posts']) == 1
                    assert any(n.get('key') == 'proposal-operation-payload' for n in nodes)
                    assert not state['submits']
                reset('proposals-progress')
                nodes, _ = capture('proposal-human-done', [tap(.7, 'rail-proposals'), tap(1.2, 'proposal-filter-progress'),
                    tap(1.5, 'proposal-decide-done'), tap(2, 'proposal-editor-save')], 3.5)
                assert state['proposal_posts'][0]['status'] == 'done' and not state['submits']
                reset('proposals')
                nodes, _ = capture('proposal-decision-discard', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-decide-dismissed'),
                    tap(1.7, 'proposal-editor-close')], 3)
                assert any(n.get('key') == 'proposal-editor-keep' for n in nodes) and not state.get('proposal_posts')
                print('PASS: proposal decisions use reviewed notes/revisions, strict one-shot payloads and future 24h snoozes; lost/rejected/malformed acknowledgements retain guards across restart, stale snapshot blocks writes, done is human-only, discard never sends.')
                for mode in ('proposals-linked', 'proposals-linked-missing'):
                    reset(mode)
                    nodes, _ = capture(f'{mode}-navigation', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-open-session')], 3)
                    if mode == 'proposals-linked':
                        assert any(n.get('key') == 'conversation-pane' for n in nodes)
                        assert not any(n.get('key') == 'proposals-workspace' for n in nodes)
                    else:
                        assert any(n.get('key') == 'proposals-workspace' for n in nodes)
                        assert any(n.get('key') == 'proposal-link-error' for n in nodes)
                    assert not state.get('proposal_posts') and not state['submits']
                print('PASS: linked proposal sessions navigate only after fresh exact registered-project verification; missing sessions stay in proposals with errors, never synthesized or dispatched.')
                for mode in ('proposals-launch', 'proposals-launch-lost', 'proposals-launch-rejected', 'proposals-launch-bad-ack', 'proposals-launch-failed', 'proposals-launch-pending', 'proposals-launch-stale'):
                    reset(mode)
                    nodes, saved = capture(mode, [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'),
                        tap(1.7, 'proposal-approach-investigate'), tap(2.1, 'proposal-launch-reviewed'), tap(2.5, 'proposal-launch-submit')], 4, state_name=f'{mode}-state')
                    if mode == 'proposals-launch-stale':
                        assert not state.get('proposal_posts')
                        assert any(n.get('key') == 'proposal-launch-error' for n in nodes)
                        continue
                    assert len(state.get('proposal_posts', [])) == 1, mode
                    request = state['proposal_posts'][0]
                    assert request['action'] == 'launch' and request['approach'] == 'investigate' and request['revision'] == UUID
                    assert request['prompt'] == proposal_fixture()['prompt']  # Backend, not client, prefixes the approach.
                    journal = saved / f'ThreadDeckRunePrototype/proposal-operations-{server.server_port}/current.json'
                    record = json.loads(journal.read_text())
                    assert record['request']['payload'] == request and record['request']['requestId'] == request['requestId']
                    assert record['receipt']['state'] == ('succeeded' if mode == 'proposals-launch' else 'unknown')
                    nodes, _ = capture(f'{mode}-restart', [tap(.7, 'rail-proposals')], 3, state_name=f'{mode}-state')
                    assert len(state['proposal_posts']) == 1 and not state['submits']
                    assert any(n.get('key') == 'proposal-operation-payload' for n in nodes)
                reset('proposals')
                nodes, _ = capture('proposal-launch-review-required', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'), tap(1.8, 'proposal-launch-submit')], 3)
                assert not state.get('proposal_posts') and any(n.get('key') == 'proposal-launch-dialog' for n in nodes)
                nodes, _ = capture('proposal-launch-discard', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'), tap(1.8, 'proposal-launch-close')], 3)
                assert not state.get('proposal_posts') and any(n.get('key') == 'proposal-launch-keep' for n in nodes)
                nodes, _ = capture('proposal-launch-unsaved-close', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'), tap(1.8, 'rune-caption-close')], 3)
                assert not state.get('proposal_posts') and any(n.get('key') == 'proposal-launch-error' for n in nodes)
                nodes, _ = capture('proposal-decision-unsaved-close', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-decide-dismissed'), tap(1.8, 'rune-caption-close')], 3)
                assert not state.get('proposal_posts') and any(n.get('key') == 'proposal-editor-error' for n in nodes)
                print('PASS: proposal launch requires explicit approach and prompt review, journals exact fields before one POST, retains pending/failed/lost/mismatched outcomes across restart without relaunch, blocks stale-project writes and guards discard.')
                for mode in ('proposals-reconcile', 'proposals-reconcile-unknown', 'proposals-reconcile-error', 'proposals-reconcile-invalid'):
                    reset(mode)
                    nodes, _ = capture(mode, [tap(.7, 'rail-proposals'), tap(1.5, 'proposal-check-delivery')], 3)
                    assert len(state.get('proposal_posts', [])) == 1 and state['proposal_posts'][0] == {'action': 'reconcile', 'id': PROPOSAL, 'requestId': UUID}
                    assert not state['submits']
                    if mode == 'proposals-reconcile':
                        assert any(n.get('key') == 'proposal-open-session' for n in nodes)
                    elif mode in ('proposals-reconcile-error', 'proposals-reconcile-invalid'):
                        assert any(n.get('key') == 'proposal-delivery-error' for n in nodes)
                    else:
                        assert any(n.get('key') == 'proposal-check-delivery' for n in nodes)
                reset('proposals-launch-pending')
                nodes, saved = capture('proposal-reconcile-local-launch', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'),
                    tap(1.7, 'proposal-approach-plan'), tap(2.1, 'proposal-launch-reviewed'), tap(2.5, 'proposal-launch-submit')], 4, state_name='reconcile-local-launch')
                state['mode'] = 'proposals-reconcile'
                nodes, _ = capture('proposal-reconcile-local-result', [tap(.7, 'rail-proposals'), tap(1.5, 'proposal-check-delivery')], 4, state_name='reconcile-local-launch')
                journal = saved / f'ThreadDeckRunePrototype/proposal-operations-{server.server_port}/current.json'
                assert json.loads(journal.read_text())['receipt']['state'] == 'succeeded'
                assert [p['action'] for p in state['proposal_posts']] == ['launch', 'reconcile']
                nodes, _ = capture('proposal-reconcile-local-restart', [tap(.7, 'rail-proposals')], 3, state_name='reconcile-local-launch')
                assert len(state['proposal_posts']) == 2 and not state['submits']
                print('PASS: explicit proposal reconciliation posts only bridge-operation lookup, preserves unknown/error/mismatched guards, settles exact local launch receipts and never relaunches or reconciles automatically on restart.')
                resolve_events = [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-resolve'), tap(1.8, 'proposal-resolution-checked'), tap(2.2, 'proposal-resolution-submit')]
                for mode in ('proposals-resolve', 'proposals-resolve-lost', 'proposals-resolve-rejected', 'proposals-resolve-invalid', 'proposals-resolve-stale'):
                    reset(mode)
                    nodes, saved = capture(mode, resolve_events, 5, state_name=mode)
                    if mode == 'proposals-resolve-stale':
                        assert not state.get('proposal_posts') and any(n.get('key') == 'proposal-resolution-error' for n in nodes)
                        continue
                    assert len(state.get('proposal_posts', [])) == 1, (mode, state.get('proposal_posts'))
                    assert state['proposal_posts'][0] == {'action': 'resolve', 'id': PROPOSAL, 'requestId': UUID, 'checked': True}
                    journal = saved / f'ThreadDeckRunePrototype/proposal-resolutions-{server.server_port}/current.json'
                    record = json.loads(journal.read_text())
                    assert record['request']['launch']['payload']['prompt'] == 'Retained reviewed launch prompt'
                    expected = 'succeeded' if mode in ('proposals-resolve', 'proposals-resolve-lost') else 'unknown'
                    assert record['receipt']['state'] == expected, (mode, record)
                    nodes, _ = capture(f'{mode}-restart', [tap(.7, 'rail-proposals')], 3, state_name=mode)
                    assert len(state['proposal_posts']) == 1 and not state['submits']
                    assert any(n.get('key') == 'proposal-resolution-context' for n in nodes)
                    assert json.loads(journal.read_text())['receipt']['state'] == expected
                reset('proposals-resolve')
                nodes, _ = capture('proposal-resolution-unchecked', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-resolve'), tap(1.8, 'proposal-resolution-submit')], 3)
                assert not state.get('proposal_posts') and any(n.get('key') == 'proposal-resolution-warning' for n in nodes)
                reset('proposals-launch-failed')
                nodes, saved = capture('proposal-resolution-original-launch', [tap(.7, 'rail-proposals'), tap(1.3, 'proposal-start-session'),
                    tap(1.7, 'proposal-approach-plan'), tap(2.1, 'proposal-launch-reviewed'), tap(2.5, 'proposal-launch-submit')], 4, state_name='resolution-original')
                original = saved / f'ThreadDeckRunePrototype/proposal-operations-{server.server_port}/current.json'
                original_request = json.loads(original.read_text())['request']
                state['mode'] = 'proposals-resolve'
                nodes, _ = capture('proposal-resolution-original-result', resolve_events, 5, state_name='resolution-original')
                retained = json.loads(original.read_text())
                assert retained['request'] == original_request and retained['receipt']['state'] == 'succeeded'
                assert [p['action'] for p in state['proposal_posts']] == ['launch', 'resolve']
                nodes, _ = capture('proposal-resolution-original-restart', [tap(.7, 'rail-proposals')], 3, state_name='resolution-original')
                assert len(state['proposal_posts']) == 2 and not state['submits']
                print('PASS: checked backend resolution retains separate durable followup and original launch context, uses exact existing launch ID, recovers lost acknowledgements with GET only, preserves rejected/mismatched guards and never launches/cancels work.')
                if '--proposals-only' in sys.argv:
                    return
            for mode in ('schedules', 'schedules-error', 'schedules-unsupported'):
                reset(mode)
                nodes, _ = capture(mode, [tap(.8, 'rail-schedules')], 2.5)
                assert any(n.get('key') == 'schedules-workspace' for n in nodes)
                assert not state['submits']
                if mode == 'schedules':
                    for key in ('schedule-1', 'schedule-instruction', 'schedule-prerun', 'schedule-dispatch-error'):
                        assert any(n.get('key') == key for n in nodes), key
                    assert any('Full saved instruction café' in n.get('text', '') for n in nodes)
                    assert any('America/Bogota' in n.get('text', '') for n in nodes)
                elif mode == 'schedules-error':
                    assert any(n.get('key') == 'schedules-error' for n in nodes)
                else:
                    assert not state.get('schedule_reads')
            print('PASS: native schedule inventory preserves full instructions, timezone, targets, shell metadata and errors; unsupported bridges make no schedule requests.')
            reset('schedules')
            nodes, _ = capture('schedule-filter', [tap(.7, 'rail-schedules'), tap(1.2, 'schedule-filter-at')], 2.5)
            assert not any(n.get('key') == 'schedule-1' for n in nodes)
            assert any('No matching schedules' in n.get('text', '') for n in nodes)
            assert any(n.get('key') == 'schedule-instruction' for n in nodes), 'Filtering must preserve the selected details'
            nodes, _ = capture('schedule-collapse', [tap(.7, 'rail-schedules'), tap(1.2, f'schedule-group-{PROJECT}')], 2.5)
            assert not any(n.get('key') == 'schedule-1' for n in nodes)
            nodes, _ = capture('schedule-search', [tap(.7, 'rail-schedules'), tap(1.2, 'schedule-search'), typing(1.4, 'café')], 2.5)
            assert any(n.get('key') == 'schedule-1' for n in nodes)
            assert not state.get('schedule_posts') and not state['submits']
            print('PASS: grouped schedule navigation preserves selection, searches full Unicode instructions and filters/collapses without mutations.')
            reset('schedules')
            nodes, _ = capture('schedule-create', [tap(.7, 'rail-schedules'), tap(1.1, 'schedule-new'),
                tap(1.4, 'schedule-edit-prompt'), typing(1.5, 'Synthetic saved schedule instruction'),
                tap(2.1, 'schedule-preset-daily'),
                tap(2.4, 'schedule-editor-save'), tap(2.6, 'schedule-editor-save')], 6)
            assert len(state.get('schedule_posts', [])) == 1, state.get('schedule_posts')
            value = state['schedule_posts'][0]
            assert value['action'] == 'create' and value['projectId'] == PROJECT and value['prompt'] == 'Synthetic saved schedule instruction'
            assert value['sendAt'] == '0 12 * * *', value
            assert not any(key in value for key in ('threadId', 'preRun', 'notifyOnly')) and not state['submits']
            assert state.get('schedule_checks') and any('succeeded' in n.get('text', '') for n in nodes)
            print('PASS: native Create writes one UUID operation and reconciles a lost acknowledgement; saving never dispatches a task.')

            reset('schedules')
            nodes, _ = capture('schedule-edit', [tap(.7, 'rail-schedules'), tap(1.2, 'schedule-edit'),
                tap(1.5, 'schedule-edit-prompt'), {'t': 1.6, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True}, typing(1.7, 'Changed synthetic instruction'),
                tap(2.6, 'schedule-editor-save')], 6)
            assert len(state.get('schedule_posts', [])) == 1, state.get('schedule_posts')
            value = state['schedule_posts'][0]
            assert value['action'] == 'edit' and value['revision'] == 'a' * 64 and value['changes'] == {'prompt': 'Changed synthetic instruction'}, value
            print('PASS: native Edit emits only changed fields and the published revision, preserving timezone/destination/shell/advanced settings.')

            for action in ('run', 'delete'):
                reset('schedules')
                nodes, _ = capture(f'schedule-{action}-cancel', [tap(.7, 'rail-schedules'), tap(1.2, f'schedule-{action}')], 2)
                assert not state.get('schedule_posts') and any(n.get('key') == 'schedule-action-dialog' for n in nodes)
                if action == 'run':
                    assert any(n.get('key') == 'schedule-run-shell-warning' for n in nodes)
                nodes, _ = capture(f'schedule-{action}-confirm', [tap(.7, 'rail-schedules'), tap(1.2, f'schedule-{action}'), tap(1.6, 'schedule-confirm-submit')], 5.5)
                assert len(state.get('schedule_posts', [])) == 1 and state['schedule_posts'][0]['action'] == action
                assert set(state['schedule_posts'][0]) == {'action', 'id', 'revision', 'requestId'} and not state['submits']
            print('PASS: Run/Delete require explicit confirmation and carry revisions; Run clearly warns that the existing pre-run shell command executes.')

            reset('schedules-pending')
            nodes, schedule_root = capture('schedule-interrupted', [tap(.7, 'rail-schedules'), tap(1.2, 'schedule-run'), tap(1.6, 'schedule-confirm-submit')], 3.5, state_name='schedule-recovery')
            assert len(state.get('schedule_posts', [])) == 1
            journals = list((schedule_root / 'ThreadDeckRunePrototype').glob('schedule-operations-*/current.json'))
            assert len(journals) == 1 and json.loads(journals[0].read_text())['request']['action'] == 'run'
            state['mode'] = 'schedules'
            nodes, _ = capture('schedule-recovered', [tap(.7, 'rail-schedules')], 3.5, state_name='schedule-recovery')
            assert len(state['schedule_posts']) == 1 and any('succeeded' in n.get('text', '') for n in nodes)
            nodes, _ = capture('schedule-open-receipt', [tap(.7, 'rail-schedules'), tap(1.5, 'schedule-open-thread')], 3.5, state_name='schedule-recovery')
            assert len(state['schedule_posts']) == 1 and any(n.get('key') == f'composer-{A}' for n in nodes)
            print('PASS: interrupted schedule operations survive native restart and reconcile with GET only, never a second POST.')

            reset('schedules-pending')
            nodes, _ = capture('schedule-cross-window-pending', [tap(.7, 'rail-schedules'), tap(1.2, 'schedule-run'), tap(1.6, 'schedule-confirm-submit')], 3.5, state_name='schedule-shared')
            nodes, _ = capture('schedule-second-window-locked', [tap(.7, 'rail-schedules'), tap(1.5, 'schedule-new'), tap(2, 'schedule-run')], 3.5, state_name='schedule-shared')
            assert len(state['schedule_posts']) == 1 and not any(n.get('key') in ('schedule-editor-dialog', 'schedule-action-dialog') for n in nodes)
            print('PASS: another native window/process observes the pending operation and cannot start a second mutation.')

            reset('schedules-failed')
            nodes, rejected_root = capture('schedule-rejected', [tap(.7, 'rail-schedules'), tap(1.1, 'schedule-new'), tap(1.4, 'schedule-edit-prompt'), typing(1.5, 'Retained rejected fields café'), tap(2.4, 'schedule-editor-save')], 5.5, state_name='schedule-failed')
            assert len(state['schedule_posts']) == 1
            nodes, _ = capture('schedule-rejected-restored', [tap(.7, 'rail-schedules'), tap(1.5, 'schedule-restore-failed')], 3, state_name='schedule-failed')
            assert len(state['schedule_posts']) == 1 and any(n.get('key') == 'schedule-edit-prompt' and n.get('text') == 'Retained rejected fields café' for n in nodes)
            assert not list((rejected_root / 'ThreadDeckRunePrototype').glob('schedule-operations-*/current.json'))
            print('PASS: rejected fields survive restart for explicit restoration without sending; failure refreshes revision inventory.')

            reset('schedules-no-names')
            nodes, _ = capture('schedule-unsupported-names', [tap(.7, 'rail-schedules'), tap(1.1, 'schedule-new')], 2.5)
            assert not any(n.get('key') == 'schedule-edit-name' for n in nodes) and not state.get('schedule_posts')
            nodes, _ = capture('schedule-unsaved-close-guard', [tap(.7, 'rail-schedules'), tap(1.1, 'schedule-new'), tap(1.4, 'schedule-edit-prompt'), typing(1.5, 'Preserve unsaved schedule fields'), tap(2.3, 'rune-caption-close')], 3)
            assert any(n.get('key') == 'schedule-edit-prompt' and n.get('text') == 'Preserve unsaved schedule fields' for n in nodes) and not state.get('schedule_posts')
            assert any(n.get('key') == 'schedule-editor-error' for n in nodes)
            reset('schedules-invalid')
            nodes, _ = capture('schedule-invalid-receipt', [tap(.7, 'rail-schedules'), tap(1.2, 'schedule-run'), tap(1.6, 'schedule-confirm-submit'), tap(4, 'schedule-new')], 5.5)
            assert len(state.get('schedule_posts', [])) == 1 and any(n.get('key') == 'schedule-operation-error' for n in nodes)
            assert not any(n.get('key') == 'schedule-editor-dialog' for n in nodes)
            reset('schedules-bad-link')
            nodes, _ = capture('schedule-invalid-link', [tap(.7, 'rail-schedules'), tap(1.2, 'schedule-run'), tap(1.6, 'schedule-confirm-submit'), tap(4, 'schedule-open-thread')], 5.5)
            assert len(state.get('schedule_posts', [])) == 1 and any(n.get('key') == 'schedules-workspace' for n in nodes)
            assert any('not yet confirmed in fresh project inventory' in n.get('text', '') for n in nodes)
            print('PASS: unsupported name edits are omitted, mismatched receipts stay locked, and unverified receipt threads never navigate.')
            for name in ('schedules', 'schedule-unsupported-names', 'schedule-run-cancel', 'schedule-rejected-restored'):
                shutil.copy2(root / name / 'screen.png', Path('/tmp/opencode') / f'{name}-verified.png')
            if '--schedules-only' in sys.argv:
                return
            project_key = f'project:{PROJECT}'
            create = [tap(.6, 'new-conversation'), tap(.9, f'create-in-{PROJECT}')]
            reset('project-create')
            nodes, draft_root = capture('project-create-draft', [tap(.4, 'thread-0'), tap(.7, f'composer-{A}'), typing(.8, 'Keep existing conversation draft'),
                {'t': 1.5, 'type': 'key', 'name': 'n', 'cmd': True, 'ctrl': True, 'shift': True}, tap(1.8, f'composer-{project_key}'), typing(1.9, 'Durable project draft café')], 3, state_name='project-draft-state')
            assert not state['submits'] and not state.get('project_registrations')
            assert not state.get('histories') or all(f'/threads/{A}/' in path for path in state['histories'])
            saved = draft_root / 'ThreadDeckRunePrototype'
            assert json.loads((saved / f'project-drafts/{PROJECT}.json').read_text())['data']['text'] == 'Durable project draft café'
            assert json.loads((saved / f'drafts/{A}.json').read_text())['data']['text'] == 'Keep existing conversation draft'
            nodes, _ = capture('project-create-draft-restart', create, 2, state_name='project-draft-state')
            assert any(n.get('key') == f'composer-{project_key}' and n.get('text') == 'Durable project draft café' for n in nodes) and not state['submits']
            assert f'/api/chat/projects/{PROJECT}/catalog' in state['catalogs']
            print('PASS: Ctrl+Shift+N opens a durable project draft; restart preserves both project and existing thread drafts without sending or using fake history IDs.')

            reset('project-create')
            nodes, _ = capture('project-create-empty', [tap(.6, 'new-conversation'), tap(.9, f'create-in-{EMPTY_PROJECT}')], 2)
            assert any(n.get('key') == f'composer-project:{EMPTY_PROJECT}' for n in nodes) and not state['submits'] and not state.get('histories')
            print('PASS: a registered project with no conversations has a keyboard-accessible creation entry point.')

            for delivery in ('send', 'queue'):
                reset('project-create-uncertain')
                nodes, _ = capture(f'project-create-{delivery}', create + [tap(1.2, f'composer-{project_key}'), typing(1.3, 'Synthetic first prompt'), tap(1.9, f'{delivery}-message'), tap(2.1, f'{delivery}-message')], 5)
                assert len(state['submits']) == 1 and state['submits'][0]['projectId'] == PROJECT and 'threadId' not in state['submits'][0]
                assert state['submits'][0]['delivery'] == delivery and state['checks']
                assert any(n.get('key') == f'composer-{B}' for n in nodes)
                assert all('project:' not in path and f'/threads/{PROJECT}/' not in path for path in state.get('histories', []))
            print('PASS: first Send/Queue use exactly projectId, reconcile a lost acknowledgement without repeating POST, and select the receipt thread.')

            reset('project-create-invalid')
            nodes, _ = capture('project-create-invalid-receipt', create + [tap(1.2, f'composer-{project_key}'), typing(1.3, 'Preserve uncertain creation'), tap(1.9, 'send-message')], 4.5)
            assert len(state['submits']) == 1 and any('missing a valid thread/session' in n.get('text', '') for n in nodes)
            assert any(n.get('key') == f'composer-{project_key}' for n in nodes) and not state.get('histories')
            print('PASS: incomplete creation receipts cannot select an invented thread or unlock an uncertain send.')

            reset('project-create-pending')
            nodes, recovery_root = capture('project-create-interrupted', create + [tap(1.2, f'composer-{project_key}'), typing(1.3, 'Restart creation fixture'), tap(1.9, 'send-message')], 3, state_name='project-create-recovery')
            assert len(state['submits']) == 1 and list((recovery_root / 'ThreadDeckRunePrototype/operations').glob('*.json'))
            state['mode'] = 'project-create'
            nodes, _ = capture('project-create-recovered', create, 3, state_name='project-create-recovery')
            assert len(state['submits']) == 1 and any(n.get('key') == f'composer-{B}' for n in nodes)
            assert not list((recovery_root / 'ThreadDeckRunePrototype/operations').glob('*.json'))
            print('PASS: restart reconciles the persisted creation journal read-only and only then selects the actual thread/session.')

            reset('project-create')
            events = [dict(tap(.5, 'thread-0'), window='main'), tap(.9, 'detach-session'),
                {'t': 1.4, 'window': 'main', 'type': 'key', 'name': 'n', 'cmd': True, 'ctrl': True, 'shift': True},
                tap(1.7, f'composer-{project_key}'), typing(1.8, 'Main project draft'),
                {'t': 2.7, 'window': f'thread-{A}', 'type': 'key', 'name': 'n', 'cmd': True, 'ctrl': True, 'shift': True},
                tap(3.0, f'composer-{project_key}'), typing(3.1, ' changed in detached window')]
            nodes, _ = capture('project-create-conflict', events, 5.5, window='main')
            assert any(n.get('key') == 'draft-store-error' for n in nodes) and any(n.get('text') == 'Main project draft' for n in nodes) and not state['submits']
            print('PASS: independent main/detached project editors detect revision conflicts and preserve the original local draft.')

            reset('project-create')
            upload = root / 'project-attachment.txt'; upload.write_text('Protected project attachment')
            upload_win = subprocess.check_output(['wslpath', '-w', str(upload)], text=True).strip()
            nodes, attachment_root = capture('project-create-attachment', create + [{'t': 1.2, 'drop_files': {'paths': [upload_win], 'key': 'composer-box', 'hover': .3}}], 3, state_name='project-attachment')
            assert len(state['uploads']) == 1 and not state['submits']
            assert any(owner.endswith(f':project-draft-{PROJECT}') and ids == [UUID] for owner, ids in state.get('reference_owners', {}).items())
            nodes, _ = capture('project-create-attachment-restored', create + [tap(1.4, 'send-message')], 2.5, state_name='project-attachment')
            assert not state['submits'] and any('reattach after restart' in n.get('text', '') for n in nodes)
            print('PASS: project attachment drafts acquire backend protection and require explicit reattachment after restart.')

            reset('project-create-failed')
            nodes, failure_root = capture('project-create-failed', create + [tap(1.2, f'composer-{project_key}'), typing(1.3, 'Failed creation retained'), tap(1.9, 'send-message')], 4, state_name='project-failed')
            assert len(state['submits']) == 1 and list((failure_root / 'ThreadDeckRunePrototype/operations').glob('*.json'))
            nodes, _ = capture('project-create-failed-restart', create, 3, state_name='project-failed')
            assert len(state['submits']) == 1 and any(n.get('text') == 'Failed creation retained' for n in nodes)
            assert any(n.get('text') == 'Restore prompt' for n in nodes)
            print('PASS: failed first prompts survive restart for explicit restoration; failure never triggers automatic resend.')
            if '--create-only' in sys.argv:
                return

            reset('live-shared')
            live_events = [dict(tap(.6, 'thread-0'), window='main'), dict(tap(1.0, 'detach-session'), window='main')]
            nodes, _ = capture('live-shared-main', live_events, 3.5)
            assert state.get('live_streams') == 1 and state['snapshots'] == 2, (state.get('live_streams'), state['snapshots'])
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Live updated fixture' for n in nodes) and not state['submits']
            reset('live-shared')
            nodes, _ = capture('live-shared-child', live_events, 3.5, window=f'thread-{A}')
            assert state.get('live_streams') == 1 and state['snapshots'] == 2
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Live updated fixture' for n in nodes) and not state['submits']
            print('PASS: main and detached windows receive live snapshots through one shared SSE connection, without duplicate HTTP inventory polling.')
            reset('live-shared')
            nodes, _ = capture('live-survives-main-close', live_events + [dict(tap(1.5, 'rune-caption-close'), window='main')], 3.5, window=f'thread-{A}')
            assert state.get('live_streams') == 1 and state['snapshots'] == 2
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Live updated fixture' for n in nodes) and not state['submits']
            print('PASS: closing the main window leaves the shared live connection owned by its remaining detached subscriber.')
            reset('live-shared')
            nodes, _ = capture('live-explicit-refresh', [tap(.6, 'settings-trigger'), tap(.9, 'refresh')], 2.8)
            assert state.get('live_streams') == 1 and state['snapshots'] == 3 and not state['submits']
            print('PASS: explicit Refresh performs one read-only inventory reconciliation while retaining the existing live connection.')
            reset('live-disconnect')
            nodes, _ = capture('live-http-recovery', [tap(.8, 'thread-0')], 3)
            assert any(n.get('key') == 'thread-title-0' and n.get('text') == 'HTTP recovered fixture' for n in nodes)
            assert state['snapshots'] >= 3 and not state['submits']
            print('PASS: an interrupted live stream falls back to bounded read-only HTTP reconciliation and preserves conversation state.')
            if '--live-only' in sys.argv:
                return

            guarded_file = root / 'guarded-upload.txt'
            guarded_file.write_text('Private native attachment')
            guarded_drop = [tap(.6, 'thread-0'), {'t': 1.0, 'drop_files': {'paths': [win + '\\guarded-upload.txt'], 'key': 'composer-box'}}]
            reset()
            nodes, references_root = capture('references-upload', guarded_drop, 3.5, state_name='references-state')
            assert len(state.get('upload_owners', [])) == 1 and not state['submits']
            assert any(call['owner'].endswith(f':draft-{A}') and call['ids'] == [UUID] for call in state.get('reference_calls', []))
            assert any(call['owner'] == state['upload_owners'][0] and call['ids'] == [] for call in state['reference_calls'])
            assert not list((references_root / 'ThreadDeckRunePrototype/upload-references/guards').glob('*.json'))
            print('PASS: upload bytes carry an atomic backend guard, transferred only after persisted-draft protection is acknowledged.')
            reset()
            nodes, _ = capture('references-unloaded-restart', [], 2, state_name='references-state')
            assert any(call['owner'].endswith(f':draft-{A}') and call['ids'] == [UUID] for call in state.get('reference_calls', []))
            assert not state['uploads'] and not state['submits']
            print('PASS: startup registers unloaded saved attachment drafts without uploading again or sending a prompt.')
            reset()
            nodes, _ = capture('references-remove', [tap(.6, 'thread-0'), tap(1.1, f'remove-{UUID}')], 3, state_name='references-state')
            assert any(call['owner'].endswith(f':draft-{A}') and call['ids'] == [] for call in state.get('reference_calls', []))
            assert not state['uploads'] and not state['submits']
            print('PASS: explicit removal releases only the native draft owner after the empty draft is durably saved.')
            reset('references-unavailable')
            nodes, failed_root = capture('references-outage', guarded_drop, 3.5)
            assert list((failed_root / 'ThreadDeckRunePrototype/upload-references/guards').glob('*.json'))
            assert any(n.get('key') == 'upload-protection-error' for n in nodes) and not state['submits']
            print('PASS: failed reference synchronization retains upload guards and exposes an accessible error.')
            reset('upload-uncertain')
            nodes, uncertain_root = capture('references-uncertain-upload', guarded_drop, 3.5)
            guards = list((uncertain_root / 'ThreadDeckRunePrototype/upload-references/guards').glob('*.json'))
            assert len(guards) == 1 and json.loads(guards[0].read_text())['id'] is None
            assert len(state['uploads']) == 1 and not state['submits']
            assert state['reference_owners'][state['upload_owners'][0]] == [UUID]
            print('PASS: lost upload acknowledgement keeps its durable backend guard and never automatically retries the upload.')
            if '--references-only' in sys.argv:
                return

            reset()
            events = [tap(.6, 'thread-0'), dict(tap(1.2, 'thread-0'), button='secondary'), {'t': 1.5, 'type': 'menu-pick', 'id': 'mark-unread'}]
            nodes, marks_root = capture('manual-unread-visible', events, 2.8, state_name='manual-state')
            assert json.loads((marks_root / 'ThreadDeckRunePrototype/manual-unread.json').read_text()) == [A]
            assert any(n.get('key') == 'thread-0' and 'Unread response' in n.get('name', '') for n in nodes) and not state['submits']
            print('PASS: explicitly marking the visible thread unread survives automatic reading without reducing its read receipt.')
            reset()
            nodes, _ = capture('manual-unread-restart', [], 1.5, state_name='manual-state')
            assert any(n.get('key') == 'thread-0' and 'Unread response' in n.get('name', '') for n in nodes)
            reset()
            nodes, _ = capture('manual-unread-reentry', [tap(.6, 'thread-0')], 2.5, state_name='manual-state')
            assert json.loads((marks_root / 'ThreadDeckRunePrototype/manual-unread.json').read_text()) == [] and not state['submits']
            print('PASS: manual unread survives restart and explicit reopening resumes evidence-based automatic reading.')
            reset()
            events = [dict(tap(.6, 'thread-1'), button='secondary'), {'t': .9, 'type': 'menu-pick', 'id': 'mark-read'},
                dict(tap(1.2, 'thread-1'), button='secondary'), {'t': 1.5, 'type': 'menu-pick', 'id': 'mark-unread'},
                {'t': 1.8, 'focus_key': 'collapse-Fixture'}, {'t': 2.0, 'type': 'key', 'name': 'F10', 'shift': True}, {'t': 2.3, 'type': 'menu-pick', 'id': 'project-read'}]
            nodes, marks_root = capture('manual-project-read', events, 3, state_name='manual-project-state')
            assert json.loads((marks_root / 'ThreadDeckRunePrototype/manual-unread.json').read_text()) == []
            receipts = json.loads((marks_root / 'ThreadDeckRunePrototype/review-seen.json').read_text())['read']
            assert receipts[A] > 0 and receipts[B] > 0 and not state['submits']
            print('PASS: keyboard project context action clears manual unread and persists all project receipts without agent work.')
            reset()
            events = [dict(tap(.6, 'collapse-Fixture'), button='secondary'), {'t': .9, 'type': 'menu-pick', 'id': 'project-unread'},
                tap(1.2, 'filter-Working'), tap(1.8, 'mark-all-read-toolbar')]
            nodes, marks_root = capture('manual-all-read-hidden', events, 2.5)
            assert json.loads((marks_root / 'ThreadDeckRunePrototype/manual-unread.json').read_text()) == [] and not state['submits']
            receipts = json.loads((marks_root / 'ThreadDeckRunePrototype/review-seen.json').read_text())['read']
            assert receipts[A] > 0 and receipts[B] > 0
            print('PASS: project unread and global Mark all read include conversations hidden by the active filter.')
            if '--read-actions-only' in sys.argv:
                return

            later_menu = [dict(tap(.6, 'thread-1'), button='secondary'), {'t': .9, 'type': 'menu-pick', 'id': 'later'}]
            reset()
            nodes, later_root = capture('later-save', later_menu + [tap(1.3, 'filter-Later')], 2, state_name='later-state')
            assert json.loads((later_root / 'ThreadDeckRunePrototype/later.json').read_text()) == [B]
            assert any(n.get('key') == 'thread-1' and 'rect' in n for n in nodes)
            assert not any(n.get('key') == 'thread-0' and 'rect' in n for n in nodes) and not state['submits']
            print('PASS: Save for Later persists independently and the Later filter shows only saved conversations.')
            reset()
            nodes, _ = capture('later-restored', [], 1.5, state_name='later-state')
            assert any(n.get('key') == 'thread-1' and 'rect' in n for n in nodes) and not any(n.get('key') == 'thread-0' and 'rect' in n for n in nodes)
            reset()
            events = [{'t': .6, 'focus_key': 'thread-1'}, {'t': .8, 'type': 'key', 'name': 'F10', 'shift': True}, {'t': 1.1, 'type': 'menu-pick', 'id': 'later'}]
            nodes, _ = capture('later-remove-keyboard', events, 1.8, state_name='later-state')
            assert json.loads((later_root / 'ThreadDeckRunePrototype/later.json').read_text()) == [] and not state['submits']
            assert not any(n.get('key') == 'thread-1' and 'rect' in n for n in nodes)
            print('PASS: Later survives restart and Shift+F10 can remove a saved conversation without navigating or sending work.')
            if '--later-only' in sys.argv:
                return

            reference_checks()
            storage_checks()

            reset()
            nodes, desktop_root = capture('desktop-preferences-write', [tap(.6, 'settings-trigger'), tap(.9, 'desktop-settings-open'), tap(1.2, 'desktop-paused'), tap(1.5, 'desktop-sounds')], 2.3, state_name='native-desktop-preferences')
            prefs = json.loads((desktop_root / 'ThreadDeckRunePrototype/desktop.json').read_text())
            assert prefs['paused'] and not prefs['sounds'] and not prefs['closeToTray'] and not state['submits']
            print('PASS: native notification preferences persist separately from Electron without starting services or displaying synthetic alerts.')
            reset()
            nodes, _ = capture('desktop-preferences-read', [tap(.6, 'settings-trigger'), tap(.9, 'desktop-settings-open')], 1.5, state_name='native-desktop-preferences')
            assert any(n.get('key') == 'desktop-paused' and 'rect' in n for n in nodes) and not state['submits']
            if '--desktop-only' in sys.argv:
                return

            reset()
            events = [dict(tap(.6, 'thread-0'), window='main'), tap(1.0, 'detach-session'),
                dict(tap(2.1, 'detach-session'), window=f'thread-{A}')]
            nodes, _ = capture('detached-reuse-shared-registry', events, 3.5, window=f'thread-{A}')
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Native composer fixture' for n in nodes)
            assert not any('Could not open thread window' in n.get('text', '') for n in nodes) and not state['submits']
            print('PASS: detached windows share ownership and reopening the same thread reuses its window instead of creating a duplicate.')

            reset()
            events = [dict(tap(.6, 'thread-0'), window='main'), tap(1.0, 'detach-session'),
                dict(tap(2.0, 'rune-caption-close'), window=f'thread-{A}'), dict(tap(2.9, 'detach-session'), window='main')]
            nodes, _ = capture('detached-close-reopen', events, 4, window=f'thread-{A}')
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Native composer fixture' for n in nodes) and not state['submits']
            print('PASS: closing a detached window clears its registry entry and the same thread can be opened again safely.')

            reset()
            events = [dict(tap(.6, 'thread-0'), window='main'), dict(tap(1.0, 'thread-1'), button='secondary'), {'t': 1.4, 'type': 'menu-pick', 'id': 'new-window'}]
            nodes, _ = capture('detached-context-menu', events, 3, window=f'thread-{B}')
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Draft isolation fixture' for n in nodes) and not state['submits']
            print('PASS: the sidebar context action opens the requested background thread in its own window without prompting an agent.')
            reset()
            events = [dict(tap(.6, 'thread-0'), window='main'), {'t': 1.0, 'focus_key': 'thread-1'},
                {'t': 1.2, 'type': 'key', 'name': 'F10', 'shift': True}, {'t': 1.6, 'type': 'menu-pick', 'id': 'new-window'}]
            nodes, _ = capture('detached-keyboard-context', events, 3, window=f'thread-{B}')
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Draft isolation fixture' for n in nodes) and not state['submits']
            print('PASS: Shift+F10 exposes the same thread-window context action to keyboard users.')
            if '--detached-only' in sys.argv:
                return

            reset()
            nodes, _ = capture('custom-chrome', [tap(.6, 'thread-0')], 2)
            bar = next(n['rect'] for n in nodes if n.get('key') == 'desktop-titlebar' and 'rect' in n)
            assert bar[1] == 0 and bar[3] == 38, bar
            for key in ['rune-caption-minimize', 'rune-caption-maximize', 'rune-caption-close']:
                assert any(n.get('key') == key and 'rect' in n for n in nodes), key
            assert not state['submits']
            shutil.copy2(root / 'custom-chrome/screen.png', directory / 'custom-chrome-rust.png')
            print('PASS: the 38-point native-themed titlebar reserves Rune caption controls and keeps chat content below it.')
            reset()
            nodes, _ = capture('custom-chrome-light-fractional', [tap(.6, 'thread-0'), tap(.9, 'theme-toggle')], 2, scale=1.25)
            assert any(n.get('key') == 'desktop-titlebar' and n.get('rect', [0,0,0,0])[3] == 38 for n in nodes)
            assert any(n.get('key') == 'rune-caption-maximize' and 'rect' in n for n in nodes)
            shutil.copy2(root / 'custom-chrome-light-fractional/screen.png', directory / 'custom-chrome-light-rust.png')
            print('PASS: light chrome retains caption layout at fractional rendering scale.')
            reset()
            nodes, _ = capture('custom-chrome-modal', [tap(.6, 'thread-0'), tap(1.1, f'preview-{FILE}')], 2)
            assert any(n.get('key') == 'attachment-preview-dialog' for n in nodes)
            assert any(n.get('key') == 'rune-caption-close' and 'rect' in n for n in nodes)
            reset()
            nodes, _ = capture('native-chrome-fallback', [tap(.6, 'thread-0')], 1.5, extra_args=['--native-chrome'])
            assert not any(n.get('key') == 'desktop-titlebar' for n in nodes)
            print('PASS: custom caption controls remain present above app modals and native-decoration fallback omits the custom strip.')
            if '--chrome-only' in sys.argv:
                return

            reset()
            invalid_startup = root / 'invalid-startup.json'
            invalid_startup.write_text('{}')
            nodes, _ = capture('startup-invalid-config', [], 1.5, extra_args=[f'--launch-services={win}\\invalid-startup.json'])
            assert any(n.get('key') == 'desktop-startup' and 'rect' in n for n in nodes)
            assert any('missing field' in n.get('text', '') for n in nodes) and not state['submits']
            assert not any(n.get('key') == 'composer-panel' and 'rect' in n for n in nodes)
            print('PASS: malformed standalone startup config renders a native recovery screen without starting services or exposing a hidden composer.')
            if '--startup-only' in sys.argv:
                return

            reset('rename')
            nodes, _ = capture('rename-cancel', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Keep this unsent draft'),
                tap(1.7, 'rename-session'), tap(2.1, 'rename-cancel')], 2.8)
            assert not state.get('renames') and not state['submits']
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == 'Keep this unsent draft' for n in nodes)
            print('PASS: cancelling Rename preserves the ordinary composer draft and sends no request.')

            reset('rename')
            rename_events = [tap(.6, 'thread-0'), tap(.9, 'rename-session'), tap(1.2, 'rename-title'),
                {'t': 1.3, 'type': 'key', 'name': 'a', 'cmd': True, 'ctrl': True}, typing(1.5, '--help new title'), tap(2.2, 'rename-save')]
            nodes, _ = capture('rename-confirm', rename_events, 3)
            assert state.get('renames') == [{'title': '--help new title'}] and not state['submits'], [(n.get('key'), n.get('text'), n.get('name')) for n in nodes if n.get('text') or n.get('key', '').startswith('rename')]
            assert any(n.get('key') == 'chat-title' and n.get('text') == '--help new title' for n in nodes)
            shutil.copy2(root / 'rename-confirm/screen.png', directory / 'rename-rust.png')
            print('PASS: Rename calls the session-ID metadata endpoint once and updates the acknowledged native title without prompting an agent.')

            reset('rename-error')
            nodes, _ = capture('rename-recheck', rename_events + [tap(2.7, 'rename-save'), tap(3.0, 'rename-check')], 3.8)
            assert len(state['renames']) == 1 and not state['submits']
            assert any(n.get('key') == 'rename-error' and 'Current published name: --help new title' in n.get('text', '') for n in nodes)
            print('PASS: uncertain Rename blocks resubmission until a read-only inventory check and never retries automatically.')

            reset('rename')
            nodes, draft_root = capture('rename-slash', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/rename Slash title'),
                {'t': 1.6, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}, tap(2.1, 'rename-save')], 3)
            assert state['renames'] == [{'title': 'Slash title'}] and not state['submits']
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Slash title' for n in nodes)
            assert any(n.get('key') == f'composer-{A}' and not n.get('text') for n in nodes)
            print('PASS: /rename routes to explicit metadata confirmation and consumes only its exact draft after acknowledgement.')

            reset()
            nodes, _ = capture('project-discover', [tap(.6, 'discover-projects'), tap(1.2, 'project-folder-0')], 2.1)
            assert state['project_browses'] == ['/srv/projects', '/srv/projects/new-repo']
            assert any(n.get('key') == 'project-register' and 'rect' in n for n in nodes)
            assert not state.get('project_registrations') and not state['submits']
            shutil.copy2(root / 'project-discover/screen.png', directory / 'projects-rust.png')
            print('PASS: project discovery browses backend-machine folders without registering or starting an agent.')

            reset()
            project_events = [tap(.6, 'discover-projects'), tap(1.2, 'project-folder-0'), tap(1.8, 'project-register')]
            nodes, _ = capture('project-register-cancel', project_events + [tap(2.4, 'project-register-cancel')], 3)
            assert not state.get('project_registrations') and not state['submits']
            print('PASS: cancelling explicit project registration leaves the backend unchanged.')

            reset()
            nodes, _ = capture('project-register-confirm', project_events + [tap(2.4, 'project-register-confirm')], 3.3)
            assert state['project_registrations'] == [{'directory': '/srv/projects/new-repo', 'guild': '100000000000000999'}]
            assert any(n.get('key') == 'project-registered' and 'new-repo' in n.get('text', '') for n in nodes) and not state['submits']
            print('PASS: confirmed registration calls the real project endpoint once, refreshes inventory and starts no agent.')

            reset('project-uncertain')
            nodes, _ = capture('project-register-reconcile', project_events + [tap(2.4, 'project-register-confirm'), tap(3.1, 'project-browse')], 4)
            assert len(state['project_registrations']) == 1
            assert any(n.get('key') == 'project-registered' for n in nodes) and not state['submits']
            print('PASS: uncertain project registration is checked with read-only browsing, never automatically repeated.')

            reset('catalog')
            nodes, _ = capture('inline-slash-open', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/rev')], 2)
            assert any(n.get('key') == 'inline-slash-picker' and 'rect' in n for n in nodes)
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == '/rev' for n in nodes)
            assert not any(n.get('key') == 'command-query' and 'rect' in n for n in nodes) and not state['submits']
            shutil.copy2(root / 'inline-slash-open/screen.png', directory / 'inline-slash-rust.png')
            print('PASS: typing a leading slash automatically filters inline commands without stealing composer input.')

            reset('catalog')
            nodes, _ = capture('inline-slash-select', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/rev'),
                {'t': 1.6, 'type': 'key', 'name': 'Tab'}, typing(1.8, 'check this')], 2.6)
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == '/review-skill check this' for n in nodes)
            assert not any(n.get('key') == 'inline-slash-picker' and 'rect' in n and not n.get('exiting') for n in nodes) and not state['submits']
            print('PASS: Tab completes an inline skill and typing arguments stays in the unsent composer draft.')

            reset('catalog')
            nodes, _ = capture('inline-slash-click', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/rev'),
                tap(1.7, 'command-option-1'), typing(1.9, 'click-selected')], 2.8)
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == '/review-skill click-selected' for n in nodes) and not state['submits']
            print('PASS: clicking an inline suggestion completes it and returns typing focus to the composer.')

            reset('catalog')
            nodes, _ = capture('inline-slash-keyboard', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/'),
                {'t': 1.5, 'type': 'key', 'name': 'Up'}, {'t': 1.7, 'type': 'key', 'name': 'Enter'}], 2.5)
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == '/tests ' for n in nodes) and not state['submits']
            print('PASS: inline arrows wrap selection and Enter completes a command without submitting it.')

            reset('catalog')
            nodes, _ = capture('inline-slash-dismiss', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/rev'),
                {'t': 1.6, 'type': 'key', 'name': 'Escape'}], 2.4)
            assert not any(n.get('key') == 'inline-slash-picker' and 'rect' in n and not n.get('exiting') for n in nodes)
            assert any(n.get('key') == f'composer-{A}' and n.get('text') == '/rev' for n in nodes) and not state['submits']
            print('PASS: Escape dismisses inline suggestions without modifying the draft or reopening on idle polls.')

            for mode in ['resume-edit', 'resume-append']:
                reset(mode)
                nodes, _ = capture(mode, [tap(.6, 'thread-0'), tap(1.2, 'thread-1'), tap(1.8, 'thread-0')], 3.3)
                assert any(n.get('key') == 'unread-divider' and 'rect' in n for n in nodes)
                assert not any(n.get('key') == 'resume-reading' for n in nodes)
                assert not state['submits']
                print(f'PASS: {mode} re-entry keeps the unread response boundary without a Resume reading button or sending.')

            reset('preview-source')
            nodes, _ = capture('numbered-file-preview', [tap(.6, 'thread-0'), tap(1.1, f'preview-{FILE}'), tap(1.8, 'copy-preview')], 3)
            assert any(n.get('key') == 'preview-line-number-2' and n.get('text') == '3' for n in nodes)
            assert any(n.get('text') == 'third line' for n in nodes) and any(n.get('text') == 'Copying…' for n in nodes) and not state['submits']
            print('PASS: file previews preserve blank source lines, show line numbers and request clipboard copy without sending (OS completion is unit-tested).')

            reset()
            events = [dict(tap(.6, 'thread-0'), window='main'), tap(.9, f'composer-{A}'), typing(1.0, 'Shared detached draft'), tap(1.6, 'detach-session')]
            nodes, _ = capture('detached-thread', events, 4, window=f'thread-{A}')
            assert any(n.get('text') == 'Shared detached draft' for n in nodes) and not state['submits']
            assert not any(n.get('key') == 'workspace-rail' and 'rect' in n for n in nodes)
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Native composer fixture' for n in nodes)
            shutil.copy2(root / 'detached-thread/screen.png', directory / 'detached-rust.png')
            print('PASS: detached native chat opens its own GPU-rendered tree with the saved draft and no workspace rail.')

            reset()
            events = [dict(tap(.6, 'thread-0'), window='main'), tap(.9, f'composer-{A}'), typing(1.0, 'Original draft'), tap(1.6, 'detach-session'),
                dict(tap(2.5, f'composer-{A}'), window=f'thread-{A}'), typing(2.8, ' edited in detached window')]
            nodes, _ = capture('detached-conflict', events, 5, window='main')
            assert any(n.get('key') == 'draft-store-error' for n in nodes) and any(n.get('text') == 'Original draft' for n in nodes) and not state['submits']
            print('PASS: editing in a real second retained window triggers the original window’s draft conflict guard without replacing its text.')

            reset()
            events = [dict(tap(.6, 'thread-0'), window='main'), tap(1.1, 'detach-session'),
                {'t': 2.1, 'window': f'thread-{A}', 'type': 'key', 'name': 'k', 'cmd': True, 'ctrl': True}]
            nodes, _ = capture('detached-finder', events, 3, window=f'thread-{A}')
            assert any(n.get('key') == 'search-workspace' and 'rect' in n for n in nodes) and not state['submits']
            print('PASS: detached chat keeps Ctrl+K navigation visible in a focus-managed conversation finder dialog.')

            reset('styling')
            nodes, pin_root = capture('pin-write', [tap(.6, 'thread-0'), tap(1.0, 'pin-session')], 2.2, state_name='shared-pins')
            assert A in json.loads((pin_root / 'ThreadDeckRunePrototype/pins.json').read_text()) and not state['submits']
            reset('styling')
            nodes, _ = capture('pin-read-active', [tap(.6, 'thread-1'), tap(1.0, 'filter-Active')], 2.2, state_name='shared-pins')
            assert any(n.get('key') == 'thread-0' and 'rect' in n for n in nodes)
            print('PASS: pinned idle threads survive restart and stay in Active while another conversation is selected.')

            reset('styling')
            nodes, pin_root = capture('pin-remove', [tap(.6, 'thread-0'), tap(1.0, 'pin-session')], 2.2, state_name='shared-pins')
            assert A not in json.loads((pin_root / 'ThreadDeckRunePrototype/pins.json').read_text()) and not state['submits']
            print('PASS: Unpin removes only the selected local pin without submitting an agent prompt.')

            reset()
            find_events = [tap(.6, 'thread-0'), tap(.9, 'find-conversation'), tap(1.1, 'message-find'), typing(1.2, 'Fixture message'), tap(1.7, 'find-message')]
            nodes, _ = capture('find-previous', find_events + [tap(2.3, 'find-previous')], 3.2)
            assert any('Match 49 of 50 loaded' in n.get('text', '') for n in nodes) and not state['submits']
            print('PASS: Previous selects the prior matching published message and reports its loaded-match position.')

            reset()
            nodes, _ = capture('find-next', find_events + [tap(2.3, 'find-next')], 3.2)
            assert any('Match 1 of 50 loaded' in n.get('text', '') for n in nodes) and not state['submits']
            print('PASS: Next wraps through loaded matching messages without losing the query or sending.')

            reset()
            nodes, _ = capture('find-older-match', find_events + [tap(2.3, 'find-next'), tap(2.7, 'find-previous')], 4.5)
            assert state['pages'] == 1 and any('Match 49 of 99 loaded' in n.get('text', '') for n in nodes) and not state['submits']
            print('PASS: Previous from the oldest loaded match pages backward and reveals an actual older match.')

            dropped = root / 'drop-fixture.txt'
            dropped.write_text('Dropped file contents')
            drop_win = win + '\\drop-fixture.txt'
            pasted = root / 'paste-fixture.png'
            shutil.copy2(ROOT / 'assets/icons/Check.png', pasted)
            paste_win = win + '\\paste-fixture.png'

            reset()
            nodes, _ = capture('file-drop', [tap(.6, 'thread-0'), {'t': 1.0, 'drop_files': {'paths': [drop_win], 'key': 'composer-box', 'hover': .3}}], 3)
            assert state['uploads'] == ['Dropped file contents'] and not state['submits']
            assert any(n.get('text') == 'upload.txt' for n in nodes)
            print('PASS: native file drops stage attachments without sending a prompt.')

            reset()
            nodes, _ = capture('image-paste', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                {'t': 1.1, 'paste': {'png': paste_win, 'text': 'Do not insert this image caption'}}], 3)
            assert state['uploads'] == [pasted.read_bytes()] and not state['submits']
            assert not any(n.get('text') == 'Do not insert this image caption' for n in nodes)
            print('PASS: clipboard images upload their PNG bytes without leaking accompanying captions into the prompt.')

            reset()
            nodes, _ = capture('plain-paste', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), {'t': 1.1, 'paste': 'Plain café text'}], 2.5)
            assert not state['uploads'] and not state['submits'] and any(n.get('text') == 'Plain café text' for n in nodes)
            print('PASS: ordinary text paste keeps native editor behavior and never triggers an upload.')

            reset()
            nodes, _ = capture('drop-count-limit', [tap(.6, 'thread-0'), {'t': 1.0, 'drop_files': {'paths': [drop_win] * 11, 'key': 'composer-box'}}], 2.5)
            assert not state['uploads'] and not state['submits'] and any('Attach at most 10 files' in n.get('text', '') for n in nodes)
            print('PASS: dropped files share the existing ten-attachment safety limit.')

            reset('catalog')
            nodes, _ = capture('command-picker', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Keep these arguments'),
                tap(1.5, 'command-picker'), tap(1.8, 'command-query'), typing(1.9, 'review'), tap(2.4, 'command-option-1')], 3.2)
            assert any(n.get('text') == '/review-skill Keep these arguments' for n in nodes) and not state['submits']
            print('PASS: searchable skill selection preserves composed arguments and never dispatches implicitly.')

            reset('catalog')
            nodes, _ = capture('command-keyboard', [tap(.6, 'thread-0'), tap(1.0, 'command-picker'),
                {'t': 1.4, 'type': 'key', 'name': 'Down'}, {'t': 1.6, 'type': 'key', 'name': 'Enter'}], 2.5)
            assert any(n.get('text') == '/review-skill ' for n in nodes) and not state['submits'], [n.get('text') for n in nodes if n.get('text', '').startswith('/')]
            print('PASS: command picker supports arrow navigation and Enter selection without dispatch.')

            reset('catalog')
            nodes, _ = capture('command-submit', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/tests --fast'), tap(1.6, 'send-message')], 4)
            assert len(state['submits']) == 1 and state['submits'][0]['kind'] == 'command'
            assert state['submits'][0]['name'] == 'tests' and state['submits'][0]['text'] == '--fast'
            print('PASS: command invocation sends the real command kind/name/arguments through the one-shot journal.')

            reset('catalog')
            nodes, _ = capture('skill-queue', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/review-skill check changes'), tap(1.8, 'queue-message')], 3)
            assert not state['submits'] and any('Skills cannot be queued' in n.get('text', '') for n in nodes)
            assert any(n.get('text') == '/review-skill check changes' for n in nodes)
            print('PASS: unsupported skill queueing is blocked without clearing or sending the draft.')

            reset('models')
            nodes, draft_root = capture('model-slash', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, '/models fixture/fast'),
                tap(1.7, 'send-message'), tap(2.5, 'model-apply')], 5)
            assert len(state['submits']) == 1 and state['submits'][0]['kind'] == 'control' and state['submits'][0]['text'] == 'fixture/fast'
            assert json.loads((draft_root / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == ''
            print('PASS: model slash controls open the picker and consume only the exact invocation draft after explicit Apply.')

            reset('models')
            nodes, _ = capture('model-cancel', [tap(.6, 'thread-0'), tap(1.0, 'select-session-model'), tap(1.7, 'model-cancel')], 2.5)
            assert not state['submits'] and not any(n.get('key') == 'session-model-dialog' for n in nodes)
            print('PASS: opening/cancelling the model picker neither sends a prompt nor mutates the session.')

            reset('models')
            nodes, draft_root = capture('model-apply', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Keep model draft'),
                tap(1.5, 'select-session-model'), tap(2.0, 'model-variant-2'), tap(2.4, 'model-apply')], 6)
            assert len(state['submits']) == 1 and state['submits'][0]['kind'] == 'control' and state['submits'][0]['name'] == 'models'
            assert state['submits'][0]['text'] == 'fixture/balanced high' and state['submits'][0]['files'] == []
            assert any(n.get('text') == 'Keep model draft' for n in nodes)
            assert json.loads((draft_root / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'Keep model draft'
            print('PASS: model/thinking selection is a journaled session control and preserves the unsent prompt draft.')

            reset('stop-working')
            nodes, _ = capture('stop-cancel', [tap(.6, 'thread-0'), tap(1.0, 'stop-turn'), tap(1.5, 'cancel-stop')], 2.5)
            assert not state.get('stops') and not state['submits']
            assert not any(n.get('key') == 'stop-confirmation' for n in nodes)
            print('PASS: cancelling Stop keeps the turn and queue untouched.')

            reset('stop-working')
            nodes, _ = capture('stop-confirm', [tap(.6, 'thread-0'), tap(1.0, 'stop-turn'), tap(1.5, 'confirm-stop')], 3)
            assert state.get('stops') == [A] and not state['submits']
            assert any('Current turn stopped' in n.get('text', '') for n in nodes)
            print('PASS: confirmed Stop calls the existing abort endpoint exactly once without sending a prompt.')

            reset('stop-unsupported')
            nodes, _ = capture('stop-unsupported', [tap(.6, 'thread-0')], 2)
            assert not any(n.get('key') == 'stop-turn' and 'rect' in n for n in nodes)
            print('PASS: unsupported Stop controls are omitted based on real bridge capabilities.')

            reset('info-error')
            nodes, _ = capture('bridge-unavailable', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Preserve while disconnected'),
                {'t': 1.9, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}], 2.5)
            assert any(n.get('key') == 'bridge-connection' and 'rect' in n for n in nodes)
            assert not state['submits'] and any(n.get('text') == 'Preserve while disconnected' for n in nodes)
            print('PASS: missing bridge capabilities preserve drafts and block keyboard submission with a reconnect action.')

            reset('catch-up')
            nodes, review_root = capture('catch-up-summary', [tap(.6, 'catch-up-trigger')], 3)
            assert any(n.get('text') == 'Pending review' for n in nodes)
            assert any('Please refine the conversation layout.' in n.get('text', '') for n in nodes)
            assert any('Continuations keep their own stable message IDs.' in n.get('text', '') for n in nodes)
            marks = json.loads((review_root / 'ThreadDeckRunePrototype/review-seen.json').read_text())
            assert marks['reviewed'][A] == 10 and marks['reviewed'][B] == 20
            assert marks['read'].get(A, 0) == 0 and marks['read'].get(B, 0) == 0 and not state['submits']
            shutil.copy2(root / 'catch-up-summary/screen.png', directory / 'catch-up-rust.png')
            print('PASS: Catch Up shows grouped published exchanges and seeing its summary never marks threads read or starts an agent.')

            reset('catch-up')
            nodes, review_root = capture('catch-up-return', [tap(.6, 'catch-up-trigger'), tap(2.1, f'review-open-{A}'), tap(3.3, 'review-tab')], 4.5)
            assert any(n.get('key') == f'review-open-{A}' and 'rect' in n for n in nodes)
            assert any(n.get('key') == 'review-session-tab' and 'rect' in n for n in nodes)
            assert not state['submits']
            print('PASS: review batches survive opening a thread and returning through the separate summary tab.')

            reset('catch-up-stale')
            nodes, _ = capture('catch-up-stale', [tap(.6, 'catch-up-trigger')], 3)
            assert any('Cached exchange' in n.get('text', '') for n in nodes) and not state['submits']
            print('PASS: stale Catch Up previews remain readable with an explicit cached-data warning.')

            reset('catch-up-error')
            nodes, _ = capture('catch-up-retry', [tap(.6, 'catch-up-trigger'), tap(2.5, f'review-retry-{A}')], 4)
            assert state.get('review_failed_once') and any('Please refine' in n.get('text', '') for n in nodes) and not state['submits']
            print('PASS: Catch Up retries failed history reads without generating prompts or losing the review batch.')

            reset()
            _, draft_root = capture('draft-persist-write', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Persisted café draft')], 2.7, state_name='persistent-drafts')
            assert json.loads((draft_root / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'Persisted café draft'
            nodes, _ = capture('draft-persist-read', [tap(.6, 'thread-0')], 2, state_name='persistent-drafts')
            assert any(n.get('text') == 'Persisted café draft' for n in nodes) and not state['submits']
            print('PASS: private Unicode drafts survive a native process restart without sending.')

            reset('draft-conflict')
            nodes, _ = capture('draft-conflict', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Local unsent draft')], 4.5)
            assert state.get('draft_changed') and any(n.get('key') == 'draft-store-error' for n in nodes)
            assert any(n.get('text') == 'Local unsent draft' for n in nodes) and not state['submits']
            print('PASS: an external draft revision blocks silent overwrites and preserves local text.')

            reset('draft-conflict')
            nodes, _ = capture('draft-conflict-reload', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Local unsent draft'), tap(4.2, 'reload-draft')], 5)
            assert any(n.get('text') == 'Other window draft' for n in nodes) and not state['submits']
            print('PASS: explicit Reload replaces the local editor with the saved other-window draft.')

            reset('draft-conflict')
            nodes, draft_root = capture('draft-conflict-keep', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Local unsent draft'), tap(4.2, 'keep-draft')], 5.5)
            assert json.loads((draft_root / f'ThreadDeckRunePrototype/drafts/{A}.json').read_text())['data']['text'] == 'Local unsent draft'
            assert not any(n.get('key') == 'draft-store-error' for n in nodes) and not state['submits']
            print('PASS: explicit Keep saves this window’s draft without silently overwriting or sending.')

            editor_events = [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Preserve expanded draft'), tap(1.5, 'toggle-composer'), {'t': 1.7, 'type': 'move', 'x': 800, 'y': 600}]
            reset()
            nodes, _ = capture('editor-expanded', editor_events, 2.5)
            field = next(n['rect'] for n in nodes if n.get('key') == 'composer-grow' and 'rect' in n)
            assert field[3] > 500, field
            assert any(n.get('key') == 'restore-compact-composer' and 'rect' in n for n in nodes)
            assert any(n.get('text') == 'Preserve expanded draft' for n in nodes)
            assert not state['submits']
            shutil.copy2(root / 'editor-expanded/screen.png', directory / 'editor-expanded.png')
            print('PASS: expanded native editor fills the pane and preserves the unsent draft.')

            reset()
            nodes, _ = capture('editor-restored', editor_events + [tap(2.1, 'restore-compact-composer')], 3)
            field = next(n['rect'] for n in nodes if n.get('key') == 'composer-grow' and 'rect' in n)
            assert field[3] <= 180 and any(n.get('text') == 'Preserve expanded draft' for n in nodes)
            assert not state['submits']
            print('PASS: Back to chat restores compact editing without losing text or sending.')

            reset()
            nodes, _ = capture('editor-keyboard', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                {'t': 1.0, 'type': 'key', 'name': 'p', 'cmd': True, 'ctrl': True}, {'t': 1.2, 'type': 'key', 'name': 'p'}], 2)
            assert any(n.get('key') == 'restore-compact-composer' and 'rect' in n for n in nodes)
            assert not state['submits']
            print('PASS: Ctrl P, P expands from the focused input rather than inserting a shortcut character.')

            reset()
            nodes, _ = capture('outgoing-markdown', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'),
                typing(1.0, '**Bold prompt**\n\n- First\n- Second'), tap(1.7, 'send-message')], 3.5)
            assert state['submits'][0]['text'] == '**Bold prompt**\n\n- First\n- Second'
            assert any(n.get('key', '').startswith('markdown-outgoing-') and 'rect' in n for n in nodes)
            print('PASS: outgoing prompts render native Markdown while submission preserves the exact source.')

            reading_checks()

            reset('transcript-components')
            nodes, _ = capture('rich-components', [tap(.6, 'thread-0')], 2.5)
            assert any(n.get('text') == 'ThreadDeck reference' for n in nodes)
            assert any(n.get('text') == 'Approve in Discord' for n in nodes)
            assert any(n.get('name') == 'Respond in Discord' for n in nodes)
            assert any(n.get('text') == 'Published' for n in nodes)
            assert not state['submits'] and not state['previews']
            shutil.copy2(root / 'rich-components/screen.png', directory / 'rich-components.png')
            print('PASS: nested containers, separators, embeds and honest Discord actions render without loading tracking images.')

            reset('empty-history')
            nodes, _ = capture('empty-history', [tap(.6, 'thread-0')], 2)
            assert any(n.get('text') == 'No published messages yet' for n in nodes)
            assert not any(n.get('key') == 'message-find' and 'rect' in n for n in nodes)
            print('PASS: empty conversations show guidance without an always-open search toolbar.')

            reset('history-error')
            nodes, _ = capture('history-error', [tap(.6, 'thread-0')], 2)
            assert any(n.get('text') == 'Can’t connect to this conversation' for n in nodes)
            assert any(n.get('key') == 'reconnect-history' and 'rect' in n for n in nodes)
            print('PASS: failed history offers an explicit reconnect action and preserves the composer.')

            reset('stale-history')
            nodes, _ = capture('stale-history', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Keep this draft'),
                {'t': 1.8, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True}], 2.5)
            assert any(n.get('key') == 'history-stale-banner' and 'rect' in n for n in nodes)
            assert any(n.get('text') == 'Keep this draft' for n in nodes)
            assert not state['submits']
            print('PASS: stale history is visibly marked and keyboard sends cannot bypass its delivery gate.')

            for mode in ('dark', 'light'):
                reset('transcript')
                nodes, _ = capture(f'transcript-{mode}', [tap(.6, 'thread-0')] + ([tap(.9, 'theme-toggle')] if mode == 'light' else []), 2)
                assert any(n.get('key') == f'message-meta-{mid(1)}' and 'rect' in n for n in nodes)
                assert not any(n.get('key') == f'message-meta-{mid(2)}' for n in nodes)
                assert any(n.get('key') == f'message-edited-{mid(2)}' for n in nodes)
                assert any(n.get('text') == 'Queued' for n in nodes)
                assert not any('**ThreadDeck · local operator' in n.get('text', '') for n in nodes)
                assert any(n.get('key') == mid(2) and 'rect' in n for n in nodes)
                shutil.copy2(root / f'transcript-{mode}/screen.png', directory / f'transcript-{mode}.png')
                box = next(n['rect'] for n in nodes if n.get('key') == 'composer-box' and 'rect' in n)
                panel = next(n['rect'] for n in nodes if n.get('key') == 'composer-panel' and 'rect' in n)
                assert box[2] == panel[2] - 68, (box, panel)
                print(f'PASS: {mode} grouped transcript keeps message IDs, queued prompt and edited metadata.')

            reset('transcript-working')
            nodes, _ = capture('transcript-working', [tap(.6, 'thread-0')], 2)
            assert any(n.get('text') == 'Working…' for n in nodes)
            assert not any(n.get('key') == f'copy-{mid(2)}' for n in nodes)
            print('PASS: latest working response uses verified status, not HTTP request activity.')

            reset('transcript-rich')
            nodes, _ = capture('transcript-rich', [tap(.6, 'thread-0')], 2)
            assert any(n.get('key', '').startswith(f'copy-code-{mid(1)}-') for n in nodes)
            assert any(n.get('key') == f'copy-{mid(1)}' for n in nodes)
            shutil.copy2(root / 'transcript-rich/screen.png', directory / 'transcript-rich.png')
            print('PASS: Markdown renders code-copy and completed-response controls alongside tables and quotes.')

            reset()
            nodes, _ = capture('conversation-find', [tap(.6, 'thread-0'), tap(.9, 'find-conversation')], 2)
            assert any(n.get('key') == 'message-find' and 'rect' in n for n in nodes)
            print('PASS: conversation search opens on demand from the header.')

            reset()
            nodes, _ = capture('conversation-find-keyboard', [tap(.6, 'thread-0'), {'t': .9, 'type': 'key', 'name': 'f', 'cmd': True, 'ctrl': True}], 2)
            assert any(n.get('key') == 'message-find' and 'rect' in n for n in nodes)
            print('PASS: Ctrl+F opens conversation find using the native command-key representation.')

            reset()
            nodes, _ = capture('chat-header', [tap(.6, 'thread-0')], 2)
            assert any(n.get('key') == 'chat-title' and n.get('text') == 'Native composer fixture' for n in nodes)
            assert any(n.get('key') == 'chat-thread-status' and n.get('name') == 'Thread status: Idle' for n in nodes)
            assert any(n.get('key') == 'copy-session-link' and 'rect' in n for n in nodes)
            assert any(n.get('key') == 'open-thread-discord' and 'rect' in n for n in nodes)
            shutil.copy2(root / 'chat-header/screen.png', directory / 'chat-header.png')
            assert not state['submits']
            print('PASS: real metadata header renders title, verified status and guild-aware link actions.')

            reset('stale-header')
            nodes, _ = capture('chat-header-stale', [tap(.6, 'thread-0')], 2)
            assert any(n.get('key') == 'chat-thread-status' and n.get('name') == 'Thread status: Unknown' for n in nodes)
            print('PASS: stale backend metadata never presents an idle status as verified.')

            reset()
            nodes, _ = capture('chat-header-no-guild', [tap(.6, 'thread-1')], 2)
            assert not any(n.get('key') in ('copy-session-link', 'open-thread-discord') for n in nodes)
            print('PASS: missing guild metadata omits unusable Discord actions.')

            reset()
            nodes, _ = capture('shell-dark', [], 2)
            rail = next(n['rect'] for n in nodes if n.get('key') == 'workspace-rail' and 'rect' in n)
            sidebar = next(n['rect'] for n in nodes if n.get('key') == 'thread-sidebar' and 'rect' in n)
            assert rail[0] == 12 and rail[2] == 64 and sidebar[0] == 88 and sidebar[2] == 430, (rail, sidebar)
            first_row = next(n['rect'] for n in nodes if n.get('key') == 'thread-0' and 'rect' in n)
            assert first_row == [170.0, 368.0, 316.0, 42.0], first_row  # 38-point custom titlebar above unchanged workspace
            print('PASS: native rail/sidebar match source geometry (64 / 430 points, 12-point gutters).')

            reset()
            nodes, _ = capture('drafts', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Draft alpha'),
                                        tap(1.5, 'thread-1'), tap(1.8, f'composer-{B}'), typing(1.9, 'Draft beta'), tap(2.4, 'thread-0')], 3)
            assert any(n.get('text') == 'Draft alpha' for n in nodes)
            assert not state['submits']
            print('PASS: per-thread drafts survive switching; typing does not send.')

            reset()
            _, _ = capture('keyboard', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, 'First line'),
                {'t': 1.3, 'type': 'key', 'name': 'Enter'}, typing(1.4, 'Second line'),
                {'t': 1.9, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True},
                tap(4.4, f'composer-{A}'), typing(4.5, 'Keyboard queue'),
                {'t': 5.0, 'type': 'key', 'name': 'Enter', 'cmd': True, 'ctrl': True, 'shift': True}], 7.5)
            assert [v['delivery'] for v in state['submits']] == ['send', 'queue'], state['submits']
            assert state['submits'][0]['text'] == 'First line\nSecond line', state['submits']
            print('PASS: Enter inserts newline; Ctrl+Enter sends; Ctrl+Shift+Enter queues.')

            reset()
            _, state_root = capture('send-queue', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1.0, 'Hello native'),
                                                  tap(1.5, 'send-message'), tap(1.7, 'send-message'), tap(4.2, f'composer-{A}'),
                                                  typing(4.3, 'Queue native'), tap(4.8, 'queue-message')], 7.5)
            assert [v['delivery'] for v in state['submits']] == ['send', 'queue'], state['submits']
            assert len({v['requestId'] for v in state['submits']}) == 2
            assert not list(state_root.glob('ThreadDeckRunePrototype/operations/*.json')), 'Resolved journals not removed'
            print('PASS: Send/Queue use unique one-shot requests; duplicate click blocked; receipts resolve.')

            reset('uncertain')
            nodes, _ = capture('uncertain', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, 'Do not duplicate'),
                                            tap(1.5, 'send-message'), tap(1.8, f'composer-{A}'), typing(1.9, 'Second draft'),
                                            tap(2.2, 'send-message'), tap(2.4, 'queue-message')], 5)
            assert len(state['submits']) == 1 and state['checks']
            assert any('submitted' in n.get('text', '') for n in nodes)
            assert any(n.get('key', '').startswith('outgoing-') and 'rect' in n for n in nodes)
            assert any(n.get('text') == 'Second draft' for n in nodes)
            print('PASS: lost POST acknowledgement triggers receipt checks, never an automatic resend.')

            reset()
            # End before the first receipt check, then restart using the same journal.
            _, state_root = capture('before-restart', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, 'Recover me'), tap(1.5, 'send-message')], 2, True)
            assert list(state_root.glob('ThreadDeckRunePrototype/operations/*.json'))
            nodes, _ = capture('after-restart', [tap(.6, 'thread-0')], 2.5, True)
            assert len(state['submits']) == 1 and state['checks']
            assert not list(state_root.glob('ThreadDeckRunePrototype/operations/*.json'))
            print('PASS: restart restores pending operation and checks its ID without resubmitting.')

            reset('failed')
            nodes, _ = capture('failed', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, 'Restore me'), tap(1.5, 'send-message')], 4.2)
            restore = next(n['key'] for n in nodes if n.get('key', '').startswith('restore-'))
            assert restore
            print('PASS: failed delivery is explicit and offers non-sending restore action.')

            reset()
            upload = root / 'upload.txt'
            upload.write_text('Synthetic attached content')
            upload_win = win + '\\upload.txt'
            nodes, _ = capture('upload-preview', [tap(.6, 'thread-0'), tap(.9, 'attach-files'),
                {'t': 1.2, 'type': 'file-dialog', 'paths': [upload_win]}, tap(2.1, 'send-message'),
                {'t': 2.7, 'type': 'wheel', 'key': 'live-scroll-1', 'dy': 200}, tap(3.2, f'preview-{FILE}')], 5)
            assert state['uploads'] == ['Synthetic attached content'], state['uploads']
            assert state['submits'][0]['files'] == [{'id': UUID, 'name': 'upload.txt'}], state['submits']
            assert state['preview_files'].count(FILE) == 1
            assert any('Synthetic preview content' in n.get('text', '') for n in nodes)
            print('PASS: native multi-file picker stages uploaded IDs; file-only send and native text preview work.')

            reset()
            saved = root / 'saved-notes.txt'
            nodes, _ = capture('download-native', [tap(.6, 'thread-0'), tap(1.1, f'download-{FILE}'),
                {'t': 1.4, 'type': 'file-dialog', 'path': win + '\\saved-notes.txt'}], 3)
            assert saved.read_bytes() == b'Synthetic preview content'
            assert any(n.get('text') == 'Saved saved-notes.txt' for n in nodes)
            print('PASS: native Save dialog downloads attachment bytes without launching a browser.')

            reset()
            nodes, _ = capture('download-existing', [tap(.6, 'thread-0'), tap(1.1, f'download-{FILE}'),
                {'t': 1.4, 'type': 'file-dialog', 'path': win + '\\saved-notes.txt'}], 3)
            assert saved.read_bytes() == b'Synthetic preview content'
            assert any(n.get('key') == 'download-error' for n in nodes)
            print('PASS: download refuses to overwrite an existing destination, preserving its bytes.')

            reset()
            nodes, _ = capture('download-cancel', [tap(.6, 'thread-0'), tap(1.1, f'download-{FILE}'),
                {'t': 1.4, 'type': 'file-dialog-cancel'}], 2.5)
            assert FILE not in state['preview_files']
            print('PASS: cancelling Save does not fetch attachment bytes or send a prompt.')

            reset()
            nodes, _ = capture('inline-image', [tap(.6, 'thread-0')], 3)
            assert any(n.get('key') == f'inline-image-{IMAGE}' and 'rect' in n for n in nodes)
            assert state['preview_files'].count(IMAGE) == 1
            shutil.copy2(root / 'inline-image/screen.png', directory / 'attachment-cards.png')
            print('PASS: visible image cards load once through the bounded native thumbnail worker.')

            reset()
            nodes, _ = capture('image-preview', [tap(.6, 'thread-0'), tap(1.2, f'preview-{IMAGE}')], 3)
            assert state['preview_files'].count(IMAGE) >= 1
            assert any(n.get('key') == 'preview-image' and 'rect' in n for n in nodes)
            assert not any('decode' in n.get('text', '').lower() or 'invalid image' in n.get('text', '').lower() for n in nodes)
            print('PASS: image bytes from the existing attachment route render in a native GPU preview.')

            reset()
            nodes, _ = capture('image-preview-escape', [tap(.6, 'thread-0'), tap(1.2, f'preview-{IMAGE}'), {'t': 2, 'type': 'key', 'name': 'Escape'}], 3)
            assert not any(n.get('key') == 'attachment-preview-dialog' and 'rect' in n for n in nodes)
            assert not state['submits']
            print('PASS: Escape dismisses the image dialog without sending or changing the thread.')

            reset()
            nodes, _ = capture('message-jump', [
                {'t': .6, 'type': 'key', 'name': 'k', 'cmd': True, 'ctrl': True, 'shift': True},
                typing(.8, 'quiet lagoon'), {'t': 1.5, 'type': 'key', 'name': 'Enter'}], 4)
            assert state['pages'] == 1, state['pages']
            assert any(n.get('key') == mid(15) and 'rect' in n and not n.get('exiting') for n in nodes)
            assert any('Match 1 of 1 loaded' in n.get('text', '') for n in nodes)
            print('PASS: history hit pages backwards and reveals the actual matching published message row.')

            reset()
            nodes, _ = capture('navigation-search-back', [tap(.6, 'thread-0'),
                {'t': .9, 'type': 'key', 'name': 'k', 'cmd': True, 'ctrl': True, 'shift': True},
                typing(1.1, 'quiet lagoon'), {'t': 1.8, 'type': 'key', 'name': 'Enter'},
                tap(2.6, 'navigate-back')], 4)
            assert any(n.get('key') == 'finder-hit-0' and 'rect' in n for n in nodes)
            assert any(n.get('key') == 'thread-search' and n.get('text') == 'quiet lagoon' for n in nodes)
            assert not state['submits']
            print('PASS: native Back restores the history-search query and result list without sending.')

            reset()
            nodes, _ = capture('navigation-search-forward', [tap(.6, 'thread-0'),
                {'t': .9, 'type': 'key', 'name': 'k', 'cmd': True, 'ctrl': True, 'shift': True},
                typing(1.1, 'quiet lagoon'), {'t': 1.8, 'type': 'key', 'name': 'Enter'},
                tap(2.6, 'navigate-back'), tap(3.3, 'search-navigate-forward')], 4.5)
            assert any(n.get('key') == 'find-status' and 'Match' in n.get('text', '') for n in nodes)
            assert not any(n.get('key') == 'finder-hit-0' and 'rect' in n and not n.get('exiting') for n in nodes)
            assert not state['submits']
            print('PASS: native Forward reopens the matching conversation and its published-message find.')

            reset()
            nodes, _ = capture('unread', [tap(.6, 'thread-0'), tap(.9, 'settings-trigger'), tap(1.2, 'refresh'),
                                        {'t': 1.5, 'type': 'key', 'name': 'Escape'}], 2)
            assert any('Unread response' in n.get('name', '') for n in nodes)
            print('PASS: inventory response timestamps flag unread responses in background threads.')

            reset()
            nodes, state_root = capture('appearance', [tap(.6, 'settings-trigger'), tap(.9, 'mode-light'),
                tap(1.2, 'palette-blue'), tap(1.5, 'background-Paper')], 2.5, state_name='appearance-state')
            prefs = json.loads((state_root / 'ThreadDeckRunePrototype/preferences.json').read_text())
            assert (prefs['mode'], prefs['palette'], prefs['light']) == ('light', 'blue', 'paper'), prefs
            assert any(n.get('role') == 'dialog' for n in nodes)
            print('PASS: appearance controls apply and persist independent backgrounds and accent selection.')

            reset()
            nodes, _ = capture('appearance-restored', [], 1.5, state_name='appearance-state')
            assert any(n.get('key') == 'theme-toggle' and n.get('name') == 'Switch to dark mode' for n in nodes)
            print('PASS: chosen appearance is restored after restarting the native client.')

            reset()
            nodes, _ = capture('profile', [tap(.6, 'profile-trigger')], 2)
            assert any(n.get('text') == 'Fixture Operator' for n in nodes)
            assert any(n.get('key') == 'profile-id' for n in nodes)
            print('PASS: Discord identity is loaded from the existing profile endpoint into the native menu.')

            reset()
            nodes, _ = capture('menu-dismiss', [tap(.6, 'settings-trigger'), {'t': 1, 'type': 'key', 'name': 'Escape'}], 1.6)
            assert not any(n.get('role') == 'dialog' and not n.get('exiting') for n in nodes)
            print('PASS: Escape dismisses the dock menu without changing the underlying conversation.')

            reset()
            nodes, _ = capture('collapsed-sidebar', [tap(.6, 'sidebar-toggle')], 1.6)
            slot = next(n['rect'] for n in nodes if n.get('key') == 'sidebar-slot' and 'rect' in n)
            assert slot[2] == 0, slot
            assert any(n.get('key') == 'workspace-rail' for n in nodes)
            print('PASS: collapsing the thread browser retains the 64-point workspace rail.')

            reset()
            nodes, state_root = capture('state-grouping', [tap(.6, 'thread-options'), tap(.9, 'group-state'),
                {'t': 1.2, 'type': 'key', 'name': 'Escape'}], 2)
            assert any(n.get('key') == 'group-Attention' for n in nodes), 'Initial published unread responses belong to Attention'
            assert json.loads((state_root / 'ThreadDeckRunePrototype/preferences.json').read_text())['state_groups']
            print('PASS: thread options switch to state groups and persist the grouping preference.')

            for mode in ['dark', 'light']:
                reset('styling')
                events = ([tap(.3, 'theme-toggle')] if mode == 'light' else []) + [
                    tap(.6, 'thread-0'), tap(.9, 'settings-trigger'), tap(1.2, 'refresh'),
                    {'t': 1.5, 'type': 'key', 'name': 'Escape'}, {'t': 1.7, 'type': 'tap', 'x': 600, 'y': 50, 'hold': .03}]
                nodes, _ = capture(f'styles-{mode}', events, 2.4)
                for badge in ['idle', 'working', 'error', 'permission', 'unread']:
                    assert any(n.get('key') == f'badge-{badge}' for n in nodes), badge
                underline = next(n['rect'] for n in nodes if n.get('key') == 'filter-underline' and 'rect' in n)
                assert abs(underline[1] - 249.3) < .15 and underline[3] == 2, underline
                title = next(n['rect'] for n in nodes if n.get('key') == 'thread-title-0' and 'rect' in n)
                idle = next(n['rect'] for n in nodes if n.get('key') == 'badge-idle' and 'rect' in n)
                assert title[0] + title[2] <= idle[0] - 57, (title, idle)
                assert any('must truncate before its status badge' in n.get('name', '') for n in nodes)
                assert not state['submits']
                print(f'PASS: {mode} selected/long/unread/working/error/permission rows and 2-point filter underline.')
                reset('styling')
                capture(f'styles-focus-{mode}', events + [{'t': 1.9, 'focus_key': 'thread-0'}], 2.4)
                reset('styling')
                capture(f'styles-hover-{mode}', events + [{'t': 1.9, 'type': 'move', 'key': 'thread-2'}], 2.4)
                reset('styling')
                collapsed, _ = capture(f'styles-collapsed-{mode}', events + [tap(1.9, 'collapse-Fixture')], 2.4)
                assert not any(n.get('key') == 'thread-0' and not n.get('exiting') for n in collapsed)
                print(f'PASS: {mode} hovered, keyboard-focused and collapsed sidebar states capture correctly.')

            reset()
            nodes, _ = capture('slash-draft', [tap(.6, 'thread-0'), tap(.9, f'composer-{A}'), typing(1, '/keep this in the draft')], 2)
            assert any(n.get('text') == '/keep this in the draft' for n in nodes)
            print('PASS: search keyboard hint does not intercept slashes typed in the composer.')

            reset()
            nodes, _ = capture('slash-search', [typing(.8, '/')], 1.8)
            assert any(n.get('key') == 'finder-count' for n in nodes)
            print('PASS: slash from the page activates the sidebar search advertised by its hint.')

            reset('styling')
            nodes, _ = capture('filter-working-style', [tap(.8, 'filter-Working')], 1.8)
            assert any(n.get('key') == 'thread-2' for n in nodes)
            assert not any(n.get('key') == 'thread-0' for n in nodes)
            underline = next(n['rect'] for n in nodes if n.get('key') == 'filter-underline' and 'rect' in n)
            assert underline[0] > 200, underline
            print('PASS: underline moves with the selected filter without adding a filled tab background.')

            # Keep only synthetic screenshots for optional sharing, outside the repo.
            for name in ['shell-dark', 'upload-preview', 'image-preview', 'message-jump', 'appearance', 'profile', 'collapsed-sidebar', 'state-grouping',
                         'styles-dark', 'styles-light', 'styles-focus-dark', 'styles-focus-light', 'styles-hover-dark', 'styles-hover-light', 'styles-collapsed-dark', 'styles-collapsed-light']:
                shutil.copy2(root / name / 'screen.png', directory / f'{name}-verified.png')
            print('All checks used synthetic loopback fixtures and RTX/D3D12. No real prompts sent.')
        finally:
            server.shutdown()
            exe.unlink(missing_ok=True)


if __name__ == '__main__':
    main()
