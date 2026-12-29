"""WSL integration proof. Capture only the test-pattern window, with generated audio."""
import argparse
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess as sp
import tempfile
import uuid

import av
import numpy as np

ROOT = Path(__file__).resolve().parent
PS = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe'
EXE = ROOT / 'target/x86_64-pc-windows-gnu/debug/threaddeck-capture-proof.exe'
RATE = 16000
FRAME = 640 * 360 * 4
PAUSES = [(1000, 2000), (3500, 4500)]


def capture(electron):
    nonce = uuid.uuid4().hex
    local = sp.check_output([PS, '-NoProfile', '-Command', '$env:LOCALAPPDATA'], text=True).strip()
    root = Path(sp.check_output(['wslpath', '-u', local], text=True).strip())
    with tempfile.TemporaryDirectory(dir=root / 'Temp') as tmp:
        exe = shutil.copy2(EXE, tmp)
        shutil.copy2(root / 'ThreadDeckRunePrototype/libunwind.dll', tmp)
        script = sp.check_output(['wslpath', '-w', shutil.copy2(ROOT / 'fixture.ps1', tmp)], text=True).strip()
        with sp.Popen([PS, '-NoProfile', '-NonInteractive', '-File', script, nonce], stdout=sp.PIPE) as fixture:
            pid = fixture.stdout.readline().strip()
            if not pid.isdigit():
                raise RuntimeError('Fixture did not start')
            if electron:
                host = os.getenv('ELECTRON_BIN') or root / 'ThreadDeck/electron-44.9.1-x64/electron.exe'
                entry = sp.check_output(['wslpath', '-w', shutil.copy2(ROOT / 'electron.cjs', tmp)], text=True).strip()
                sp.run([host, entry, pid, nonce], check=True, timeout=20)
                raw = (Path(tmp) / 'frames.bin').read_bytes()
            else:
                raw = sp.check_output([exe, pid, nonce], timeout=15)
    if not raw or len(raw) % (8 + FRAME):
        raise RuntimeError('Empty or truncated capture')
    views = {}
    for pos in range(0, len(raw), FRAME + 8):
        t, = struct.unpack_from('<q', raw, pos)
        assert active_time(t) is not None, f'paused video leaked at {t}'
        views[t] = np.frombuffer(raw, np.uint8, FRAME, pos + 8).reshape(360, 640, 4)
        if electron:
            r, g, b = views[t][:100, :300, :3].transpose(2, 0, 1)
            assert not ((r > 220) & (g < 30) & (b > 220)).any(), 'overlay leaked'
    if max(views) < 5650 or len(views) < 30:
        raise RuntimeError(f'Short capture: {len(views)} frames, {max(views)} ms')
    if len({img[100:260, 120:520].tobytes() for img in views.values()}) < 12:
        raise RuntimeError('Missing moving test pattern')
    print(f'{len(views)} distinct timestamps from Windows, last frame at {max(views)} ms')
    return views


def active_time(ms):
    if any(start <= ms < stop for start, stop in PAUSES):
        return None
    return ms - sum(stop - start for start, stop in PAUSES if ms >= stop)


def encode(views, output):
    # The synthetic audio source emits 1 kHz in paused intervals and 440 Hz
    # after resume. The native probe marks video before transfer.
    frames = []
    samples = []
    for t in range(0, 6000, 100):
        pts = active_time(t)
        paused = any(a <= t < b for a, b in PAUSES)
        marker = 1000 if paused else 440 if 4500 <= t < 5000 else 0
        tone = np.sin(np.arange(RATE // 10) * 2 * np.pi * marker / RATE)
        if pts is not None:
            segment = sum(end <= t for _, end in PAUSES)
            eligible = [v for v in views if sum(end <= v for _, end in PAUSES) == segment]
            nearest = min(eligible, key=lambda x: abs(x - t))
            assert abs(nearest - t) <= 150, f'missing video near {t} ms'
            assert pts == len(frames) * 100
            frames.append(views[nearest])
            samples.append((tone * 16000).astype('<i2'))
    with tempfile.TemporaryDirectory() as tmp:
        pcm = Path(tmp) / 'tones.pcm'
        np.concatenate(samples).tofile(pcm)
        ffmpeg = os.getenv('FFMPEG_BIN') or ROOT.parents[1] / 'node_modules/ffmpeg-static/ffmpeg'
        sp.run([ffmpeg, '-loglevel', 'error', '-nostdin', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgba',
                '-s', '640x360', '-r', '10', '-i', 'pipe:0', '-f', 's16le', '-ar', str(RATE), '-ac', '1',
                '-i', pcm, '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', output],
               input=b''.join(f.tobytes() for f in frames), timeout=30, check=True)


def verify(output):
    green = []
    samples = []
    with av.open(str(output)) as media:
        assert media.duration == 4 * av.time_base, media.duration
        for frame in media.decode(video=0, audio=0):
            if isinstance(frame, av.AudioFrame):
                samples.append(frame.to_ndarray().flatten())
            else:
                _, g, _ = frame.to_ndarray(format='rgb24')[:32, :32].mean(axis=(0, 1))
                if g > 180:
                    green.append(round(frame.time * 1000))
    assert green[:4] == [2500, 2600, 2700, 2800] and green[-1] <= 3000, green
    audio = np.concatenate(samples)[:4*RATE].reshape(40, -1)
    spectrum = abs(np.fft.rfft(audio, axis=1))
    assert max(spectrum[:, 100]) < 10, 'paused audio escaped'
    assert np.flatnonzero(spectrum[:, 44] > 100).tolist() == [25, 26, 27, 28, 29]
    return {'durationMs': 4000, 'pauseCount': 2, 'videoMarkerMs': green[0], 'audioMarkerMs': 2500,
            'bytes': output.stat().st_size}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--electron', action='store_true')
    args = parser.parse_args()
    folder = ROOT.parents[1] / 'artifacts/screen-capture'
    folder.mkdir(parents=True, exist_ok=True)
    clip = folder / ('electron.mp4' if args.electron else 'native.mp4')
    encode(capture(args.electron), clip)
    print(json.dumps(verify(clip)))
