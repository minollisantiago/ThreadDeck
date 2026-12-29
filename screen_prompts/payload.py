"""The sole export boundary: edited text and explicitly selected RGB images."""
import base64
from io import BytesIO


def stamp(ms):
    return f'{ms//60000:02}:{ms//1000%60:02}.{ms%1000:03}'


def export(rows, slots):
    events, files = [], []
    for row in rows:
        if text := row['text'].strip():
            events.append((row['ms'], text))
    selected = sorted((r for r in rows if r.get('include')), key=lambda r: r['frame'])
    if len(selected) > min(8, slots):
        raise ValueError('Too many images for the remaining attachment slots.')
    for index, row in enumerate(selected, 1):
        name = f'screen-{index:02}-{row["frame"]:06}ms.jpg'
        with BytesIO() as buffer:
            row['image'].convert('RGB').save(buffer, 'JPEG', quality=90, subsampling=0)
            encoded = base64.b64encode(buffer.getvalue()).decode('ascii')
        if len(encoded) > 13_981_012:
            raise ValueError('Screenshot exceeds 10 MiB. Choose another frame.')
        files.append({'name': name, 'data': encoded})
        events.append((row['frame'], f'Screenshot: {name}'))
    if not events:
        raise ValueError('Include a screenshot or some text.')
    if sum(len(f['data']) for f in files) > 30*1024**2:
        raise ValueError('Choose fewer screenshots.')
    text = 'Screen recording\n' + '\n'.join(f'[{stamp(ms)}] {label}' for ms, label in sorted(events))
    if len(text.encode('utf-16-le')) > 100000:
        raise ValueError('Shorten the transcript to fit the prompt.')
    return {'v': 1, 'text': text, 'files': files}
