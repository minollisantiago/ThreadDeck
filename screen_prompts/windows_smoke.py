"""Windows only. Exercise a generated window and generated PCM. Never opens the device."""
from time import perf_counter
from unittest.mock import patch
from types import SimpleNamespace
from PySide6.QtWidgets import QApplication, QLabel
from PySide6.QtCore import QTimer
import numpy as np
from capture import Recorder
from controls import Controls, theme
from media import workspace, scan
from review import Timeline, analyze


class TestMic:
    def __init__(self, callback, **kwargs):
        self.callback = callback
        self.tick = QTimer()

    def start(self):
        self.active = True
        self.tick.timeout.connect(lambda: self.callback(np.ones((960, 1), dtype=np.int16), 960,
                                  SimpleNamespace(currentTime=0, inputBufferAdcTime=0), None))
        self.tick.start(20)

    def close(self):
        self.active = False
        self.tick.stop()


def test():
    app = QApplication([])
    app.setStyleSheet(theme(None))
    app.setQuitOnLastWindowClosed(False)
    window = QLabel('Test window')
    window.setFixedSize(640, 360)
    window.show()
    timer = QTimer()
    timer.timeout.connect(lambda: window.setText(f'Synthetic app {perf_counter()}'))
    timer.start(60)
    with workspace() as job, patch('sounddevice.InputStream', TestMic):
        r = Recorder(job/'test.mp4', 48000)
        bar = Controls(r, window.screen())
        bar.show()
        app.processEvents()
        r.start({'window_hwnd': int(window.winId())}, 0)
        QTimer.singleShot(1000, bar.toggle)
        QTimer.singleShot(1800, bar.toggle)
        QTimer.singleShot(3100, bar.accept)
        try:
            assert bar.exec()
        finally:
            bar.timer.stop()
            r.finish()
        assert not r.problem, r.problem
        assert not r.mic.active
        frames, audio = scan(r.path, lambda: False)
        assert len(frames) > 9 and 1.7 < len(audio)/16000 < 3.0
        dialog = Timeline(r.path, 8, *analyze(r.path, 8, lambda:False, lambda _:None))
        dialog.resize(480, 670)
        dialog.show()
        app.processEvents()
        dialog.rows[0]['edit'].setPlainText('Edited prompt')
        dialog.apply()
        assert 'Edited prompt' in dialog.result_data['text'] and dialog.result_data['files']
        print('PASS: Rust capture, timed pause/resume, release, private review and export')


if __name__ == '__main__':
    test()
