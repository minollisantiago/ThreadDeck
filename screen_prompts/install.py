"""Run with 64-bit Python 3.12 on Windows. Opt-in install for both clients."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import venv


def main():
    if sys.platform != 'win32' or sys.version_info[:2] != (3, 12) or sys.maxsize <= 2**32:
        raise SystemExit('Use Windows x64 Python 3.12.')
    root = Path(os.environ['LOCALAPPDATA']) / 'ThreadDeck/screen-prompts-v1'
    root.mkdir(parents=True, exist_ok=True)
    src = Path(__file__).resolve().parent
    if (root/'active.lock').exists():
        raise SystemExit('Close the recorder before updating.')
    python = root / 'venv/Scripts/python.exe'
    if not python.exists():
        venv.create(root/'venv', with_pip=True)

    def run(*args):
        subprocess.run([python, '-E', '-s', *args], cwd=root, check=True)

    run('-m', 'pip', 'install', '-q', '--only-binary=:all:', '--disable-pip-version-check', '-r', src/'requirements.txt')
    with tempfile.TemporaryDirectory(dir=root) as temp:
        stage = Path(temp) / 'app'
        stage.mkdir()
        for file in src.glob('*.py'):
            if file.name != 'install.py':
                shutil.copy2(file, stage)
        run(stage/'speech.py')
        run(stage/'test_screen.py')
        run('-c', 'import windows_capture,sounddevice,faster_whisper,PySide6.QtMultimediaWidgets')
        app = root / 'app'
        old = root / 'previous'
        if app.exists():
            if old.exists():
                shutil.rmtree(old)
            app.rename(old)
        try:
            stage.rename(app)
        except OSError:
            if old.exists():
                old.rename(app)
            raise
    print('Screen prompts installed. Restart the desktop client.')


if __name__ == '__main__':
    main()
