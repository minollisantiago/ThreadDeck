"""Private, responsive timeline shared by both desktop hosts."""
import threading
from PySide6.QtCore import QBuffer, QIODevice, QUrl, Qt, QTimer
from PySide6.QtGui import QPixmap, QIcon
from PySide6.QtMultimedia import QAudioOutput, QMediaPlayer
from PySide6.QtMultimediaWidgets import QVideoWidget
from PySide6.QtWidgets import (QCheckBox, QDialog, QHBoxLayout, QLabel, QMessageBox, QPlainTextEdit,
                               QProgressDialog, QPushButton, QScrollArea, QSlider, QVBoxLayout, QWidget)
from PIL.ImageQt import ImageQt
from media import scan, still
from payload import export, stamp
from speech import transcribe
from timeline import associate, select


def analyze(recording, slots, cancelled, status):
    samples, audio = scan(recording, cancelled)
    status('Transcribing locally…')
    try:
        phrases, _ = transcribe(audio, cancelled)
        notice = '' if phrases else 'No speech detected. Add text or use the screenshots.'
    except InterruptedError:
        raise
    except Exception:
        phrases, notice = [], 'Transcription unavailable. Check the speech model or add text.'
    status('Choosing screenshots…')
    rows = associate(phrases, select(samples, phrases, slots))
    for row in rows:
        if cancelled():
            raise InterruptedError()
        if row['frame'] is not None:
            row['frame'], row['image'] = still(recording, row['frame'])
    return rows or [dict(ms=0, text='', frame=None)], notice


class Timeline(QDialog):
    def __init__(self, recording, slots, rows, notice):
        super().__init__()
        self.setWindowTitle('Review screen recording')
        self.resize(760, 740)
        self.recording, self.slots, self.rows = recording, slots, rows
        self.result_data = None
        self.layouts = []
        layout = QVBoxLayout(self)
        self.player = QMediaPlayer(self)
        self.audio = QAudioOutput(self)
        self.player.setAudioOutput(self.audio)
        self.video = QVideoWidget()
        self.video.setMinimumHeight(130)
        self.video.setMaximumHeight(230)
        self.player.setVideoOutput(self.video)
        layout.addWidget(self.video)
        controls = QHBoxLayout()
        play = QPushButton('Play')
        play.clicked.connect(lambda: self.player.pause() if self.player.isPlaying() else self.player.play())
        self.player.playingChanged.connect(lambda active: play.setText('Pause' if active else 'Play'))
        controls.addWidget(play)
        self.slider = QSlider(Qt.Horizontal)
        self.slider.setAccessibleName('Video position')
        self.player.durationChanged.connect(self.slider.setMaximum)
        self.player.positionChanged.connect(self.slider.setValue)
        self.slider.sliderMoved.connect(self.player.setPosition)
        controls.addWidget(self.slider)
        # Qt reads asynchronously. Keep its cursor independent of PyAV seeks.
        self.playback = QBuffer(self)
        self.playback.setData(recording.getvalue())
        self.playback.open(QIODevice.ReadOnly)
        self.player.setSourceDevice(self.playback)
        layout.addLayout(controls)
        if notice:
            message = QLabel(notice)
            message.setWordWrap(True)
            layout.addWidget(message)
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        content = QWidget()
        self.list = QVBoxLayout(content)
        for row in rows:
            self.add_row(row)
        scroll.setWidget(content)
        layout.addWidget(scroll, 1)
        self.summary = QLabel()
        self.summary.setWordWrap(True)
        layout.addWidget(self.summary)
        bar = QHBoxLayout()
        for label, callback in [('Discard', self.reject), ('Preview', self.preview), ('Add to prompt', self.apply)]:
            button = QPushButton(label)
            button.setAutoDefault(False)
            button.clicked.connect(callback)
            bar.addWidget(button)
        button.setObjectName('primary')
        layout.addLayout(bar)
        self.update_count()

    def resizeEvent(self, event):
        for box in self.layouts:
            box.setDirection(QHBoxLayout.TopToBottom if self.width() <= 650 else QHBoxLayout.LeftToRight)
        super().resizeEvent(event)

    def add_row(self, row):
        box = QHBoxLayout()
        self.layouts.append(box)
        self.list.addLayout(box)
        if 'image' in row:
            thumb = QPushButton()
            thumb.setAutoDefault(False)
            thumb.setAccessibleName('Show screenshot in player')
            thumb.clicked.connect(lambda: self.seek(row['frame']))
            box.addWidget(thumb)
        right = QVBoxLayout()
        box.addLayout(right, 1)
        tools = QHBoxLayout()
        right.addLayout(tools)
        jump = QPushButton(stamp(row['ms']))
        jump.clicked.connect(lambda: self.seek(row['ms']))
        tools.addWidget(jump)
        if 'image' in row:
            def refresh():
                pixmap = QPixmap.fromImage(ImageQt(row['image'])).scaled(192, 108, Qt.KeepAspectRatio, Qt.SmoothTransformation)
                thumb.setIconSize(pixmap.size())
                thumb.setIcon(QIcon(pixmap))
                thumb.setToolTip(stamp(row['frame']))

            def replace():
                row['frame'], row['image'] = still(self.recording, self.player.position())
                refresh()

            refresh()
            check = QCheckBox('Include')
            check.setChecked(True)
            row['check'] = check
            check.toggled.connect(self.update_count)
            check.toggled.connect(thumb.setEnabled)
            tools.addWidget(check)
            replace_button = QPushButton('Use current frame')
            replace_button.clicked.connect(replace)
            tools.addWidget(replace_button)
        tools.addStretch()
        edit = QPlainTextEdit(row['text'])
        edit.setAccessibleName('Transcript at ' + stamp(row['ms']))
        edit.setPlaceholderText('Add context…')
        edit.setFixedHeight(74)
        row['edit'] = edit
        right.addWidget(edit)

    def seek(self, ms):
        self.player.pause()
        self.player.setPosition(ms)

    def update_count(self):
        count = sum(r['check'].isChecked() for r in self.rows if 'check' in r)
        self.summary.setText(f'Video won’t be saved · {count} images · Send or Queue from the original prompt')

    def collect(self):
        for row in self.rows:
            row.update(text=row['edit'].toPlainText(), include='check' in row and row['check'].isChecked())
        try:
            return export(self.rows, self.slots)
        except ValueError as error:
            QMessageBox.warning(self, 'Review recording', str(error))

    def preview(self):
        result = self.collect()
        if result:
            message = QMessageBox(self)
            message.setTextFormat(Qt.PlainText)
            message.setWindowTitle('Screen prompt preview')
            message.setText(result['text'])
            message.exec()

    def apply(self):
        self.result_data = self.collect()
        if self.result_data:
            self.accept()

    def reject(self):
        if QMessageBox.question(self, 'Discard?', 'Delete recording and edits?', QMessageBox.Yes | QMessageBox.No, QMessageBox.No) == QMessageBox.Yes:
            super().reject()


def review(recording, options):
    slots = options['slots']
    progress = QProgressDialog('Reading video…', 'Cancel', 0, 0)
    progress.setWindowTitle('Screen recording')
    progress.setMinimumDuration(0)
    stop = threading.Event()
    status = ['Reading video…']
    result = []

    def work():
        try:
            result.append(analyze(recording, slots, stop.is_set, status.append))
        except Exception as exc:
            result.append(exc)

    job = threading.Thread(target=work, daemon=True)
    timer = QTimer(progress)
    timer.timeout.connect(lambda: progress.setLabelText(status[-1]) if job.is_alive() else progress.accept())
    job.start()
    timer.start(100)
    ok = progress.exec()
    timer.stop()
    if not ok:
        stop.set()
        return None
    if isinstance(result[0], Exception):
        QMessageBox.warning(None, 'Recording failed', str(result[0]))
        return None
    dialog = Timeline(recording, slots, *result[0])
    try:
        dialog.exec()
        return dialog.result_data
    finally:
        dialog.player.stop()
        dialog.player.setSource(QUrl())
        dialog.playback.close()
        dialog.playback.setData(b'')
