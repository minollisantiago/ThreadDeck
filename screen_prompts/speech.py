"""Offline speech model. Download only during explicit installation."""
import hashlib
import urllib.request
from media import HOME

MODEL = HOME / 'small'
URL = 'https://huggingface.co/Systran/faster-whisper-small/resolve/536b0662742c02347bc0e980a01041f333bce120/'
HASHES = {
    'config.json': 'b55496ac7940a7ae47d2c01eab40edfd8701feec1229d9cce3b40014383fb828',
    'model.bin': '3e305921506d8872816023e4c273e75d2419fb89b24da97b4fe7bce14170d671',
    'tokenizer.json': 'fb7b63191e9bb045082c79fd742a3106a12c99513ab30df4a0d47fa6cb6fd0ab',
    'vocabulary.txt': '34ce3fe1c5041027b3f8d42912270993f986dbc4bb34cf27f951e34a1e453913',
}


def valid(path, digest):
    if not path.is_file():
        return False
    with path.open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest() == digest


def install():
    MODEL.mkdir(exist_ok=True, parents=True)
    for name, digest in HASHES.items():
        target = MODEL / name
        if valid(target, digest):
            continue
        part = target.with_suffix('.part')
        try:
            with urllib.request.urlopen(URL + name, timeout=90) as src, part.open('wb') as out:
                while data := src.read(1024**2):
                    out.write(data)
                    print(f'\r{name}: {out.tell()//1024**2} MiB', end='', flush=True)
            if not valid(part, digest):
                raise ValueError('Model integrity check failed')
            part.replace(target)
        finally:
            part.unlink(missing_ok=True)


def transcribe(audio, cancelled, directory=MODEL):
    if not len(audio) or abs(audio).max() < .002:
        return [], []
    if not all(valid(directory / name, digest) for name, digest in HASHES.items()):
        raise ValueError('Speech model missing or damaged. Run the screen prompt installer again.')
    from faster_whisper import WhisperModel
    engine = WhisperModel(str(directory), local_files_only=True, device='cpu', compute_type='int8', cpu_threads=6)
    segments, _ = engine.transcribe(audio, word_timestamps=True, condition_on_previous_text=False, vad_filter=True)
    words, phrases = [], []
    for segment in segments:
        if cancelled():
            raise InterruptedError()
        for word in segment.words or []:
            start, end = round(word.start * 1000), round(word.end * 1000)
            words.append((start, end, word.word))
            if (not phrases or start - phrases[-1]['end'] > 650 or end - phrases[-1]['start'] > 5000
                    or phrases[-1]['text'].endswith(('.', '?', '!'))):
                phrases.append(dict(start=start, text=''))
            phrases[-1].update(end=end, text=phrases[-1]['text'] + word.word)
    return phrases, words


if __name__ == '__main__':
    install()
