#!/usr/bin/env python3
"""Optional read-only integration test: existing profile API -> CDN TLS -> native GPU.
Pass the Discord user ID explicitly. Uses synthetic inventory and temporary state.
"""
import http.server
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
import urllib.request

user = sys.argv[1]
assert user.isdigit() and 17 <= len(user) <= 20
with urllib.request.urlopen(f'http://127.0.0.1:43127/api/chat/profile?userId={user}', timeout=40) as response:
    identity = json.load(response)
assert identity.get('profile', {}).get('avatarUrl'), 'Selected profile has no avatar'


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_args):
        pass

    def do_GET(self):
        value = identity if self.path.startswith('/api/chat/profile') else {'projects': []}
        body = json.dumps(value).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


ps = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
local = subprocess.check_output([ps, '-NoProfile', '-NonInteractive', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
directory = Path(subprocess.check_output(['wslpath', '-u', local + '\\ThreadDeckRunePrototype'], text=True).strip())
exe = directory / 'ThreadDeck-Rune-Avatar-Verify.exe'
root = Path(__file__).resolve().parent.parent
shutil.copy2(root / 'target/x86_64-pc-windows-gnu/preview/threaddeck-rune-prototype.exe', exe)
server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
try:
    with tempfile.TemporaryDirectory(prefix='avatar-verify-', dir=directory) as temp:
        folder = Path(temp)
        win = subprocess.check_output(['wslpath', '-w', temp], text=True).strip()
        # Headless frame time is not wall time. Wait for the async decoded-image
        # key explicitly rather than assuming --at gives the network N seconds.
        (folder / 'input.json').write_text(json.dumps({'events': [
            {'t': .8, 'type': 'tap', 'key': 'profile-trigger', 'hold': .03},
            {'t': 1, 'type': 'tap', 'key': 'discord-avatar', 'wait_s': 15, 'hold': .03}]}))
        command = f"""$ErrorActionPreference='Stop'; $env:LOCALAPPDATA='{win}'; $env:THREADDECK_RUNE_PORT='{server.server_port}';
$env:THREADDECK_RUNE_GPU_REPORT='{win}\\gpu.json';
$null=Invoke-RestMethod -Uri 'http://127.0.0.1:{server.server_port}/api/snapshot' -TimeoutSec 10;
$p=Start-Process -FilePath '{local}\\ThreadDeckRunePrototype\\ThreadDeck-Rune-Avatar-Verify.exe' -WorkingDirectory '{local}\\ThreadDeckRunePrototype' -ArgumentList @('--require-hardware','--realtime','--fps','20','--at','2','--script','{win}\\input.json','--tree','{win}\\tree.json','--scale','1') -RedirectStandardError '{win}\\stderr.log' -Wait -PassThru;
exit $p.ExitCode"""
        result = subprocess.run([ps, '-NoProfile', '-NonInteractive', '-Command', command], capture_output=True, text=True, timeout=45)
        assert result.returncode == 0, (result.stdout, result.stderr, (folder / 'stderr.log').read_text())
        nodes, stack = [], [json.loads((folder / 'tree.json').read_text())]
        while stack:
            value = stack.pop()
            if isinstance(value, dict):
                nodes.append(value)
                stack.extend(value.values())
            elif isinstance(value, list):
                stack.extend(value)
        errors = [n.get('text') for n in nodes if n.get('key') == 'identity-error' and n.get('text')]
        assert any(n.get('key') == 'discord-avatar' for n in nodes), f'Native CDN avatar missing; alerts: {errors}'
        gpu = json.loads((folder / 'gpu.json').read_text())
        assert gpu['hardware'] and gpu['backend'] == 'Dx12'
        print('PASS: profile endpoint -> HTTPS Discord CDN -> native image decode -> hardware GPU avatar.')
        print('Synthetic inventory only; no prompts sent, no profile selection persisted, temporary captures removed.')
finally:
    server.shutdown()
    exe.unlink(missing_ok=True)
