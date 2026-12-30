"""Rust Windows Graphics Capture and PortAudio on one active-time clock."""
from fractions import Fraction
from threading import Lock, Thread, Event
from time import perf_counter

import av
import numpy as np
from media import CAP, LIMIT


class Recorder:
    def __init__(self, recording, rate):
        self.recording = recording
        self.rate = rate
        self.lock = Lock()
        self.done = Event()
        self.origin = perf_counter()
        self.resume_at = self.origin
        self.paused = None
        self.last = None
        self.level = 0
        self.problem = ''
        self.stop_at = None
        self.sound = np.zeros(rate * LIMIT, dtype=np.int16)
        self.mic = self.control = self.worker = None

    def elapsed(self):
        return min(LIMIT, max(0., (self.paused or perf_counter()) - self.origin))

    def pause(self, paused):
        with self.lock:
            if paused and self.paused is None:
                self.paused = perf_counter()
                self.level = 0
            elif not paused and self.paused is not None:
                self.resume_at = perf_counter()
                self.origin += self.resume_at - self.paused
                self.paused = None

    def audio(self, data, size, timing, status):
        at = perf_counter() - max(0., timing.currentTime - timing.inputBufferAdcTime)
        with self.lock:
            if self.paused or self.done.is_set() or at < self.resume_at:
                return
            offset = round((at - self.origin) * self.rate)
            length = min(size, len(self.sound)-offset)
            if length > 0:
                self.sound[offset:offset+length] = data[:length, 0]
                self.level = min(1., float(np.max(np.abs(data.astype(float)))) / 8000)

    def start(self, target, device):
        import sounddevice as sd
        from windows_capture import WindowsCapture
        capture = WindowsCapture(**target, cursor_capture=True)

        @capture.event
        def on_frame_arrived(frame, control):
            with self.lock:
                if self.paused or self.done.is_set():
                    return
                if frame.width * frame.height > 4096*2160:
                    self.problem = 'Select a window or display up to 4K.'
                    return
                # The mapped texture belongs to WGC until this callback returns.
                self.last = frame.frame_buffer.copy()

        @capture.event
        def on_closed():
            if not self.done.is_set():
                self.problem = 'The selected source closed.'

        try:
            self.mic = sd.InputStream(device=device, samplerate=self.rate, channels=1, dtype='int16',
                                      blocksize=self.rate//50, callback=self.audio)
            self.origin = self.resume_at = perf_counter()
            self.mic.start()
            self.control = capture.start_free_threaded()
            self.worker = Thread(target=self.encode, daemon=True)
            self.worker.start()
        except Exception:
            self.finish()
            raise

    def finish(self):
        with self.lock:
            if self.done.is_set():
                return
            self.stop_at = self.elapsed()
            self.done.set()
        try:
            if self.mic:
                self.mic.close()
        finally:
            if self.control:
                self.control.stop()
            if self.worker:
                self.worker.join(timeout=12)
                if self.worker.is_alive():
                    raise RuntimeError('Encoder did not finalize in time.')

    def encode(self):
        try:
            with av.open(self.recording, 'w', format='mp4') as output:
                video = output.add_stream('libx264', rate=15)
                video.options = {'preset': 'veryfast', 'crf': '20', 'maxrate': '6000k', 'bufsize': '6000k'}
                video.pix_fmt = 'yuv420p'
                audio = output.add_stream('aac', rate=self.rate)
                audio.layout = 'mono'
                previous = -1
                while not self.done.wait(.015):
                    with self.lock:
                        pixels, tick = self.last, int(self.elapsed()*15)
                        if self.paused or tick <= previous or pixels is None:
                            continue
                    if previous < 0:
                        h, w, _ = pixels.shape
                        scale = min(1, 1920/max(w,h), 1080/min(w,h))
                        video.width, video.height = max(2, int(w*scale)//2*2), max(2, int(h*scale)//2*2)
                    frame = av.VideoFrame.from_ndarray(pixels, format='bgra').reformat(video.width, video.height, 'yuv420p')
                    frame.pts, frame.time_base = tick, Fraction(1, 15)
                    output.mux(video.encode(frame))
                    previous = tick
                    if self.recording.tell() >= CAP-4*1024**2:
                        self.problem = 'Recording reached the local size limit.'
                        break
                if previous < 0:
                    raise ValueError('No visible frames received. Check capture permissions.')
                output.mux(video.encode())
                end = int((self.stop_at or self.elapsed())*self.rate)
                for i in range(0, end, 1024):
                    packet = av.AudioFrame.from_ndarray(self.sound[None, i:min(i+1024,end)], format='s16', layout='mono')
                    packet.sample_rate, packet.pts, packet.time_base = self.rate, i, Fraction(1, self.rate)
                    output.mux(audio.encode(packet))
                output.mux(audio.encode())
        except Exception as exc:
            self.problem = f'Could not encode recording: {exc}'
