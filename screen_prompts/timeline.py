"""Select a small chronological set, including short-lived local changes."""
import numpy as np


def difference(a, b):
    delta = np.abs(a.astype(np.int16) - b).max(axis=2)
    # Count strong local changes even if their area is tiny on a 4K screen.
    return float((delta > 26).mean() + .006 * (delta > 75).sum().clip(0, 50) / 50)


def select(samples, phrases, budget):
    if not budget:
        return []
    times, pixels = zip(*samples)
    motion = [0.] + [difference(x, y) for x, y in zip(pixels, pixels[1:])]
    midpoints = [(p['start'] + p['end']) // 2 for p in phrases]
    candidates = [(0, 0.)]
    for i in range(1, len(samples)):
        # Keep settled transitions and isolated spikes. A moving cursor alone
        # shouldn't fill the prompt. Prefer changes during speech.
        j = i + 1 if i+1 < len(samples) and motion[i+1] < motion[i] * .25 else i
        weight = 1 + .5 * any(abs(t-times[j]) < 900 for t in midpoints)
        if motion[i] >= .0025:
            candidates.append((j, motion[i] * weight))
    for t in midpoints:
        candidates.append((min(range(len(times)), key=lambda i: abs(times[i]-t)), .003))
    candidates.append((len(times)-1, .01))
    keep = [0]
    for i, score in sorted(candidates, key=lambda item: -item[1]):
        if len(keep) >= min(8, budget):
            break
        if i in keep or any(abs(times[i]-times[j]) < 350 and score < .01 for j in keep):
            continue
        neighbors = [max((j for j in keep if j < i), default=None),
                     min((j for j in keep if j > i), default=None)]
        if any(j is not None and difference(pixels[j], pixels[i]) < .003 for j in neighbors):
            continue
        keep.append(i)
    # A final return to the baseline can precede selection of its intermediate
    # state in score order. Keep the return once the intervening change is known.
    if len(keep) < min(8, budget) and difference(pixels[max(keep)], pixels[-1]) >= .003:
        keep.append(len(times)-1)
    return [times[i] for i in sorted(keep)]


def associate(phrases, frames):
    rows = [dict(ms=phrase['start'], text=phrase['text'].strip(), frame=None) for phrase in phrases]
    for ms in frames:
        match = min((r for r in rows if r['frame'] is None), key=lambda r: abs(r['ms']-ms), default=None)
        if match is not None and abs(match['ms'] - ms) <= 1500:
            match['frame'] = ms
        else:
            rows.append(dict(ms=ms, text='', frame=ms))
    return sorted(rows, key=lambda r: r['ms'])
