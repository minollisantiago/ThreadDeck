"""One explicit window or display. No source title/path crosses the host pipe."""
import ctypes as c
from ctypes import wintypes as w
import os
from PySide6.QtCore import Qt, QSize
from PySide6.QtGui import QIcon
from PySide6.QtWidgets import (QApplication, QComboBox, QDialog, QDialogButtonBox,
                               QListWidget, QListWidgetItem, QTabBar, QVBoxLayout)
import sounddevice as sd

user = c.windll.user32
user.MonitorFromWindow.restype = w.HANDLE


class MonitorInfo(c.Structure):
    _fields_ = [('size', w.DWORD), ('bounds', w.RECT), ('work', w.RECT),
                ('flags', w.DWORD), ('name', w.WCHAR * 32)]


def displays():
    result = {}

    @c.WINFUNCTYPE(w.BOOL, w.HANDLE, w.HDC, c.POINTER(w.RECT), w.LPARAM)
    def add(handle, dc, rect, data):
        info = MonitorInfo(c.sizeof(MonitorInfo))
        if not user.GetMonitorInfoW(w.HANDLE(handle), c.byref(info)):
            return False
        result[handle] = (len(result) + 1, info.name, info.bounds.left, info.bounds.top)
        return True

    if not user.EnumDisplayMonitors(None, None, add, 0):
        raise RuntimeError('Could not identify displays.')
    return result


def owner(hwnd):
    pid = w.DWORD()
    user.GetWindowThreadProcessId(w.HWND(hwnd), c.byref(pid))
    return pid.value


def windows():
    result = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def add(hwnd, param):
        h = w.HWND(hwnd)
        if user.IsWindowVisible(h) and not user.IsIconic(h) and owner(hwnd) != os.getpid():
            title = c.create_unicode_buffer(256)
            if user.GetWindowTextW(h, title, 256) and not user.GetWindowLongW(h, -20) & 0x80:
                result.append((hwnd, title.value, owner(hwnd)))
        return True

    user.EnumWindows(add, 0)
    return result


class Picker(QDialog):
    def __init__(self):
        super().__init__()
        self.setWindowTitle('Record screen')
        self.resize(540, 510)
        layout = QVBoxLayout(self)
        self.tabs = QTabBar()
        self.tabs.addTab('Window')
        self.tabs.addTab('Entire screen')
        layout.addWidget(self.tabs)
        self.list = QListWidget()
        self.list.setViewMode(QListWidget.IconMode)
        self.list.setMovement(QListWidget.Static)
        self.list.setResizeMode(QListWidget.Adjust)
        self.list.setIconSize(QSize(215, 123))
        self.list.setGridSize(QSize(241, 155))
        self.list.setAccessibleName('Recording source')
        layout.addWidget(self.list)
        self.mic = QComboBox()
        self.mic.setAccessibleName('Microphone')
        for index, device in enumerate(sd.query_devices()):
            if device['max_input_channels'] and sd.query_hostapis(device['hostapi'])['name'] == 'Windows WASAPI':
                self.mic.addItem(device['name'], (index, int(device['default_samplerate'])))
        if not self.mic.count():
            raise RuntimeError('Connect a microphone and allow desktop apps to access it.')
        layout.addWidget(self.mic)
        buttons = QDialogButtonBox(QDialogButtonBox.Cancel)
        self.start = buttons.addButton('Start in 3s', QDialogButtonBox.AcceptRole)
        self.start.setObjectName('primary')
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)
        layout.addWidget(buttons)
        self.list.itemSelectionChanged.connect(lambda: self.start.setEnabled(bool(self.list.selectedItems())))
        self.tabs.currentChanged.connect(self.populate)
        self.populate(0)

    def populate(self, display):
        self.list.clear()
        self.targets = []
        self.start.setEnabled(False)
        # Qt uses friendly display names (which may be identical). Match by
        # virtual-desktop origin; WGC uses Win32 enumeration order, not DISPLAYn.
        screens = {(s.geometry().x(), s.geometry().y()): s for s in QApplication.screens()}
        monitors = displays()
        if display:
            for handle, (index, name, x, y) in monitors.items():
                if screen := screens.get((x, y)):
                    title = f'Display {index}' + (' · Main' if screen == QApplication.primaryScreen() else '')
                    self.add(title, screen, 0, (handle, monitors[handle]))
        else:
            for hwnd, title, pid in windows():
                monitor = user.MonitorFromWindow(w.HWND(hwnd), 2)
                if monitor in monitors and (screen := screens.get(monitors[monitor][2:])):
                    self.add(title, screen, hwnd, pid)

    def add(self, name, screen, hwnd, identity):
        image = screen.grabWindow(hwnd).scaled(self.list.iconSize(), Qt.KeepAspectRatio, Qt.SmoothTransformation)
        item = QListWidgetItem(QIcon(image), name)
        item.setToolTip(name)
        self.list.addItem(item)
        self.targets.append((hwnd, identity, screen))

    def selection(self):
        if not self.list.selectedItems():
            raise ValueError('Select a recording source.')
        hwnd, identity, screen = self.targets[self.list.currentRow()]
        if hwnd:
            if owner(hwnd) != identity or not user.IsWindowVisible(w.HWND(hwnd)):
                raise RuntimeError('Window closed. Select it again.')
            target = dict(window_hwnd=hwnd)
        else:
            handle, expected = identity
            if displays().get(handle) != expected:
                raise RuntimeError('Displays changed. Select a display again.')
            target = dict(monitor_index=expected[0])
        return target, screen, self.mic.currentData()
