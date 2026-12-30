"""Bounded, seekable recording in memory. No temporary media files."""
from io import BytesIO
from pathlib import Path
import os

import av
import numpy as np

LIMIT = 120
CAP = 128 * 1024 * 1024
RATE = 16000
HOME = Path(os.environ.get('LOCALAPPDATA', Path.home())) / 'ThreadDeck/screen-prompts-v1'


class Recording(BytesIO):
    def write(self, data):
        if self.tell() + len(data) > CAP:
            raise ValueError('Recording reached the size limit.')
        return super().write(data)


def open_media(recording):
    recording.seek(0)
    return av.open(recording, format='mov')


def scan(recording, cancelled):
    samples = []
    audio = np.zeros(RATE * LIMIT, dtype=np.float32)
    end = 0
    convert = av.AudioResampler(format='flt', layout='mono', rate=RATE)
    with open_media(recording) as clip:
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


def still(recording, target):
    with open_media(recording) as clip:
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
