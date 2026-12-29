#!/usr/bin/env python3
"""Live Win32 window verification, not Rune's offscreen --snap runner."""
import http.server
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[1]
support = runpy.run_path(str(ROOT / 'scripts/verify-chat.py'))
PS = support['PS']
HTML = b'''<!doctype html><style>body{background:#16243a;color:#eef4ff;font:18px sans-serif;padding:32px}h1{color:#78d2b4}button{padding:12px;border-radius:6px}</style>
<h1>Embedded HTML attachment</h1><p>This document is inside the Rust chat panel.</p>
<button id="counter" onclick="this.textContent='Count: '+(++window.count)">Count: 0</button>
<script>window.__executed=true;window.count=0;</script><p>Source, download and trust controls stay native.</p>'''


class Handler(support['Handler']):
    def do_GET(self):
        if self.server.video and self.path.split('?')[0].endswith('/messages'):
            self.respond({'cursor': 'video:0', 'before': None, 'stale': False, 'messages': [{
                'id': '100000000000000099', 'channel_id': support['A'], 'timestamp': '2026-10-29T00:00:00Z',
                'author': {'id': 'bot', 'username': 'Kimaki', 'bot': True},
                'attachments': [{'id': support['FILE'], 'filename': 'Relay.mp4', 'size': 0}],
            }]})
        elif self.server.video and self.path.endswith(support['FILE'] + '?thumbnail=1'):
            self.respond(self.server.thumbnail, binary=True)
        elif '/attachments/' in self.path and self.path.endswith(support['FILE']):
            self.server.downloads += 1
            self.respond(self.server.video or HTML, binary=True)
        else:
            super().do_GET()


def ps(command):
    return subprocess.check_output([PS, '-NoProfile', '-NonInteractive', '-Command', command], text=True).strip()


def win(path):
    return subprocess.check_output(['wslpath', '-w', str(Path(path).resolve())], text=True).strip()


def main():
    support['reset']('html-source')
    server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    server.video = None
    server.downloads = 0
    if '--video' in sys.argv:
        ffmpeg = subprocess.check_output(['node', '-p', 'require("ffmpeg-static")'], cwd=ROOT, text=True).strip()
        server.video = subprocess.check_output([ffmpeg, '-loglevel', 'error', '-f', 'lavfi', '-i', 'testsrc2=size=320x180:rate=12:duration=6', '-c:v', 'libx264', '-movflags', 'frag_keyframe+empty_moov', '-f', 'mp4', 'pipe:1'])
        server.thumbnail = subprocess.check_output([ffmpeg, '-loglevel', 'error', '-i', 'pipe:0', '-frames:v', '1', '-f', 'mjpeg', 'pipe:1'], input=server.video)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    local = ps('$env:LOCALAPPDATA')
    directory = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
    try:
        with tempfile.TemporaryDirectory(prefix='embedded-html-verify-', dir=directory) as tmp:
            root = Path(tmp)
            build = ROOT / 'target/x86_64-pc-windows-gnu/preview'
            for source, target in [('threaddeck-rune-prototype.exe', 'Embedded-Verify.exe'), ('threaddeck-html-preview.exe', 'threaddeck-html-preview.exe'), ('WebView2Loader.dll', 'WebView2Loader.dll')]:
                shutil.copy2(build / source, root / target)
            shutil.copy2(directory / 'libunwind.dll', root)
            node = Path(subprocess.check_output(['wslpath', '-u', ps('(Get-Command node.exe).Source')], text=True).strip())
            for mode in (('video',) if server.video else ('safe', 'interactive')):
                support['reset']('html-source')
                state = root / f'state-{mode}/ThreadDeckRunePrototype'
                state.mkdir(parents=True)
                (state / 'preferences.json').write_text(json.dumps({'mode': 'dark', 'dark': 'original', 'filter': 'all', 'vim': False}))
                result = subprocess.run([str(node), win(ROOT / 'scripts/verify-embedded-html.cjs'), win(root / 'Embedded-Verify.exe'), win(ROOT.parent.parent / 'node_modules/playwright-core'), win(root), str(server.server_port), mode], text=True, capture_output=True, timeout=180)
                print(result.stdout + result.stderr, end='')
                if result.returncode:
                    break
            for name in ['embedded-html.png', 'embedded-html-window.png', 'live-tree.json', 'main-stderr.log']:
                if (root / name).exists():
                    shutil.copy2(root / name, Path('/tmp/opencode') / ('rune-' + name))
            assert result.returncode == 0, 'Live embedded HTML verification failed'
            if server.video:
                assert server.downloads == 1
            assert not support['state']['submits'] and not support['state']['uploads']
    finally:
        server.shutdown()
        server.server_close()


if __name__ == '__main__':
    main()
