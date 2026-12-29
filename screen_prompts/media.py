"""Bounded local media jobs. Only run on files owned by this process."""
from contextlib import contextmanager
from pathlib import Path
import os
import shutil
import tempfile
import time

import av
import numpy as np

LIMIT = 120
CAP = 128 * 1024 * 1024
RATE = 16000
HOME = Path(os.environ.get('LOCALAPPDATA', Path.home())) / 'ThreadDeck/screen-prompts-v1'


@contextmanager
def workspace(root=HOME / 'jobs'):
    root.mkdir(parents=True, exist_ok=True, mode=0o700)
    for path in root.glob('capture-*'):
        if not path.is_symlink() and path.stat().st_mtime < time.time() - 86400:
            shutil.rmtree(path, ignore_errors=True)
    with tempfile.TemporaryDirectory(dir=root, prefix='capture-', ignore_cleanup_errors=True) as tmp:
        yield Path(tmp)


def open_media(path):
    if not path.is_file() or path.stat().st_size > CAP:
        raise ValueError('Recording missing or larger than 128 MiB.')
    return av.open(str(path), options={'protocol_whitelist': 'file', 'format_whitelist': 'mov,matroska,webm'})


def scan(path, cancelled):
    samples = []
    audio = np.zeros(RATE * LIMIT, dtype=np.float32)
    end = 0
    convert = av.AudioResampler(format='flt', layout='mono', rate=RATE)
    with open_media(path) as clip:
        if not clip.streams.video:
            raise ValueError('Video track missing.')
        video = clip.streams.video[0]
        if video.width * video.height > 4096 * 2160:
            raise ValueError('Recording resolution exceeds 4K.')
        tracks = [video, *clip.streams.audio[:1]]
        origin = (clip.start_time or 0) / av.time_base

        def put(chunk):
            nonlocal end
            start = round((chunk.time - origin) * RATE) if chunk.pts is not None else end
            values = chunk.to_ndarray().reshape(-1)
            stop = min(len(audio), start + len(values))
            if stop > max(start, 0):
                audio[max(start, 0):stop] = values[max(0, -start):stop-start]
                end = max(end, stop)

        for frame in clip.decode(*tracks):
            if cancelled():
                raise InterruptedError()
            if frame.pts is None or frame.time - origin > LIMIT + .1:
                raise ValueError('Invalid timestamps or duration exceeds two minutes.')
            ms = round((frame.time - origin) * 1000)
            if isinstance(frame, av.AudioFrame):
                for chunk in convert.resample(frame):
                    put(chunk)
            elif 0 <= ms <= LIMIT*1000 and (not samples or ms >= samples[-1][0] + 95):
                pixels = frame.reformat(width=192, height=108, format='rgb24').to_ndarray()
                samples.append((ms, pixels))
        if end:
            for chunk in convert.resample(None):
                put(chunk)
    if not samples:
        raise ValueError('No readable video frames.')
    return samples, audio[:end]


def still(path, target):
    with open_media(path) as clip:
        stream = clip.streams.video[0]
        origin = (clip.start_time or 0) / av.time_base
        clip.seek(int((origin + target / 1000) / stream.time_base), stream=stream)
        nearest = None
        for frame in clip.decode(video=0):
            ms = round((frame.time - origin) * 1000)
            if nearest is None or abs(ms-target) < abs(nearest[0]-target):
                nearest = (ms, frame)
            if ms >= target:
                break
        if nearest is None:
            raise ValueError('Frame unavailable.')
        image = nearest[1].to_image()
        if frame.rotation:
            image = image.rotate(frame.rotation, expand=True)
        image.thumbnail((1920, 1920))
        return max(0, nearest[0]), image
