"""ThreadDeck Windows companion. One job per child; stdin EOF revokes ownership."""
import json
import os
import sys
import threading
from PySide6.QtCore import QTimer, QLockFile
from PySide6.QtWidgets import QApplication, QDialog, QMessageBox, QProgressDialog
from capture import Recorder
from controls import Controls, theme
from picker import Picker
from media import HOME, Recording


def countdown():
    dialog = QProgressDialog('Recording in 3…', 'Cancel', 0, 3)
    dialog.setWindowTitle('ThreadDeck')
    dialog.setAutoClose(False)
    dialog.setValue(0)
    timer = QTimer(dialog)

    def tick():
        value = dialog.value() + 1
        if value >= 3:
            dialog.accept()
        else:
            dialog.setValue(value)
            dialog.setLabelText(f'Recording in {3-value}…')

    timer.timeout.connect(tick)
    timer.start(1000)
    try:
        return dialog.exec() == QDialog.Accepted
    finally:
        timer.stop()


def record(recording):
    picker = Picker()
    if not picker.exec() or not countdown():
        return False
    target, screen, (device, rate) = picker.selection()
    recorder = Recorder(recording, rate)
    controls = Controls(recorder, screen)
    if 'monitor_index' in target and not controls.excluded:
        if QMessageBox.question(None, 'Entire screen', 'Controls may appear in the recording. Continue?',
                                QMessageBox.Yes | QMessageBox.No, QMessageBox.No) != QMessageBox.Yes:
            return False
    controls.show()
    QApplication.processEvents()
    try:
        recorder.start(target, device)
        keep = controls.exec()
    finally:
        controls.timer.stop()
        controls.hide()
        recorder.finish()
    if keep and recorder.problem:
        raise RuntimeError(recorder.problem)
    return keep


def main():
    options = json.loads(sys.stdin.buffer.readline(2048))
    if options['v'] != 1 or not 0 <= options['slots'] <= 10:
        raise ValueError('Unsupported host')
    app = QApplication([])
    app.setQuitOnLastWindowClosed(False)
    app.setStyleSheet(theme(options.get('accent')))
    lock = QLockFile(str(HOME / 'active.lock'))
    lock.setStaleLockTime(0)
    if not lock.tryLock(0):
        QMessageBox.information(None, 'Record screen', 'Finish the other recording first.')
        return
    # Read a single byte with a raw handle (no buffered lock at interpreter exit).
    disconnected = threading.Event()
    def watch():
        try:
            os.read(sys.stdin.fileno(), 1)
        finally:
            disconnected.set()
    watchdog = QTimer()
    watchdog.timeout.connect(lambda: app.exit(1) if disconnected.is_set() else None)
    watchdog.start(200)
    threading.Thread(target=watch, daemon=True).start()
    while not disconnected.is_set():
        with Recording() as recording:
            try:
                if not record(recording):
                    return
            except Exception as exc:
                if disconnected.is_set() or QMessageBox.warning(None, 'Recording stopped', str(exc), QMessageBox.Retry | QMessageBox.Cancel) != QMessageBox.Retry:
                    return
                continue
            if disconnected.is_set():
                return
            from review import review
            result = review(recording, options)
        if result and not disconnected.is_set():
            sys.stdout.buffer.write(json.dumps(result).encode())
            sys.stdout.buffer.flush()
        return


if __name__ == '__main__':
    main()
