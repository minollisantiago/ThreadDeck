"""Windows only. Exercise a generated window and generated PCM. Never opens the device."""
import json
from pathlib import Path
import subprocess
import sys
from threading import Timer
from time import perf_counter
from unittest.mock import patch
from types import SimpleNamespace
from PySide6.QtWidgets import QApplication, QLabel, QMessageBox
from PySide6.QtCore import QTimer
import numpy as np
import main
import picker
from controls import Controls
from media import HOME
from review import Timeline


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


def exercise_host():
    # Enter via the real lock, countdown, message pipe and processing dialog.
    app = QApplication([])
    window = QLabel('Test window')
    window.setFixedSize(640, 360)
    window.show()
    timer = QTimer()
    timer.timeout.connect(lambda: window.setText(f'Synthetic app {perf_counter()}'))
    timer.start(60)
    recorder = None
    visited = set()

    def drive():
        nonlocal recorder
        dialog = app.activeModalWidget() or next((w for w in app.topLevelWidgets()
                                                  if isinstance(w, Controls) and w.isVisible()), None)
        if type(dialog) not in visited:
            print('Reached', type(dialog).__name__, file=sys.stderr, flush=True)
            visited.add(type(dialog))
        if isinstance(dialog, QMessageBox):
            print(dialog.text(), file=sys.stderr)
            dialog.reject()
        elif isinstance(dialog, picker.Picker):
            assert not dialog.start.isEnabled()
            dialog.list.setCurrentRow(0)
            assert dialog.start.isEnabled()
            dialog.start.click()
        elif isinstance(dialog, Controls) and recorder is None:
            recorder = dialog.recorder
            QTimer.singleShot(1000, dialog.toggle)
            QTimer.singleShot(1800, dialog.toggle)
            QTimer.singleShot(3100, dialog.accept)
        elif isinstance(dialog, Timeline):
            if 'play' not in visited:
                visited.add('play')
                dialog.resize(480, 670)
                dialog.player.play()
            elif dialog.player.position() > 100:
                dialog.rows[0]['edit'].setPlainText('Edited prompt')
                dialog.apply()

    driver = QTimer()
    driver.timeout.connect(drive)
    driver.start(80)
    fixture = [(int(window.winId()), 'Fixture', picker.owner(int(window.winId())))]
    with patch.object(main, 'QApplication', return_value=app), patch.object(picker, 'windows', return_value=fixture), \
            patch('sounddevice.InputStream', TestMic), patch('sounddevice.query_hostapis', return_value={'name':'Windows WASAPI'}), \
            patch('sounddevice.query_devices', return_value=[dict(name='Test', max_input_channels=1, default_samplerate=48000, hostapi=0)]):
        main.main()
    assert recorder and recorder.recording.closed and not recorder.mic.active
    assert 1.7 < recorder.stop_at < 3.0


def test():
    def videos():
        return set((HOME/'jobs').rglob('*.mp4'))
    before = videos()
    with subprocess.Popen([sys.executable, '-E', '-s', str(Path(__file__).resolve()), '--fixture'],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        child.stdin.write(b'{"v":1,"slots":8}\n')
        child.stdin.flush()
        timeout = Timer(35, child.kill)
        timeout.start()
        try:
            # Drain stdout while keeping the host lifeline open.
            raw = child.stdout.read()
            assert child.wait() == 0, child.returncode
            result = json.loads(raw)
        finally:
            timeout.cancel()
            if child.poll() is None:
                child.kill()
    assert 'Edited prompt' in result['text'] and result['files']
    assert videos() == before
    print('PASS: host startup, picker, timed pause/resume, in-memory playback, release and export')


if __name__ == '__main__':
    exercise_host() if '--fixture' in sys.argv else test()
