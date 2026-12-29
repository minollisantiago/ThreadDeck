import ctypes
import re
from PySide6.QtCore import Qt, QTimer
from PySide6.QtWidgets import (QDialog, QHBoxLayout, QLabel, QMessageBox,
                               QProgressBar, QPushButton, QStyle)
from media import LIMIT


def theme(accent):
    if not isinstance(accent, str) or not re.fullmatch(r'#[0-9a-fA-F]{6}', accent):
        accent = '#f77c9d'
    return '''
        QWidget {background:#17171e;color:#eeeef2;font:13px 'Cascadia Mono';}
        QPushButton,QComboBox,QPlainTextEdit {border-radius:6px;border:1px solid #393842;padding:7px;background:#24232b}
        QPushButton:hover {background:#373642}
        QPushButton:focus,QPlainTextEdit:focus,QComboBox:focus {border:1px solid ACCENT}
        QPushButton:checked {border:2px solid ACCENT;color:ACCENT}
        QPushButton#primary {background:ACCENT;color:#17171e;font-weight:bold}
        QPushButton#primary:disabled {background:#302f38;color:#aba9ba}
        QLabel#time {color:ACCENT}
        QProgressBar {background:#34333f;border:none;border-radius:2px}
        QProgressBar::chunk {background:ACCENT}
    '''.replace('ACCENT', accent)


class Grip(QLabel):
    def mousePressEvent(self, event):
        self.window().windowHandle().startSystemMove()


class Controls(QDialog):
    def __init__(self, recorder, screen):
        super().__init__(None, Qt.WindowType.FramelessWindowHint | Qt.WindowType.WindowStaysOnTopHint | Qt.WindowType.Tool)
        self.setWindowTitle('ThreadDeck recording')
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.recorder = recorder
        self.timer = QTimer(self)
        self.timer.timeout.connect(self.update_status)
        row = QHBoxLayout(self)
        row.setContentsMargins(7, 6, 7, 6)
        grip = Grip('⠿')
        grip.setCursor(Qt.CursorShape.SizeAllCursor)
        row.addWidget(grip)
        self.clock = QLabel('● 00:00')
        self.clock.setObjectName('time')
        row.addWidget(self.clock)
        self.level = QProgressBar()
        self.level.setAccessibleName('Microphone level')
        self.level.setFixedSize(36, 6)
        self.level.setTextVisible(False)
        row.addWidget(self.level)
        self.pause = QPushButton()
        self.pause.clicked.connect(self.toggle)
        stop = QPushButton('■ Stop')
        stop.setObjectName('primary')
        stop.clicked.connect(self.accept)
        discard = QPushButton(self.style().standardIcon(QStyle.StandardPixmap.SP_TrashIcon), '')
        discard.setAccessibleName('Discard recording')
        discard.setToolTip('Discard recording')
        discard.clicked.connect(self.reject)
        for button in (self.pause, stop, discard):
            button.setAutoDefault(False)
            row.addWidget(button)
        self.sync()
        self.adjustSize()
        area = screen.availableGeometry()
        self.move(area.right()-self.width()-16, area.top()+16)
        self.excluded = bool(ctypes.windll.user32.SetWindowDisplayAffinity(ctypes.c_void_p(int(self.winId())), 0x11))
        self.timer.start(120)

    def toggle(self):
        self.recorder.pause(self.recorder.paused is None)
        self.sync()

    def sync(self):
        paused = self.recorder.paused is not None
        name = 'Resume' if paused else 'Pause'
        self.pause.setText('▶' if paused else 'Ⅱ')
        self.pause.setAccessibleName(name)
        self.pause.setToolTip(name)
        self.update_status()

    def update_status(self):
        r = self.recorder
        seconds = int(r.elapsed())
        self.clock.setText(('Paused ' if r.paused else '● ') + f'{seconds//60:02}:{seconds%60:02}')
        self.level.setValue(round(100*r.level))
        if not self.isVisible():
            return
        if r.mic and not r.mic.active:
            r.problem = 'Microphone disconnected.'
        if seconds > 5 and r.last is None:
            r.problem = 'No frames. Check that the window is visible.'
        if seconds >= LIMIT or r.problem:
            self.accept()

    def reject(self):
        self.recorder.pause(True)
        self.sync()
        self.timer.stop()
        if QMessageBox.question(self, 'Discard recording?', 'Delete this recording?',
                                QMessageBox.Yes | QMessageBox.No, QMessageBox.No) == QMessageBox.Yes:
            super().reject()
        else:
            self.timer.start()
