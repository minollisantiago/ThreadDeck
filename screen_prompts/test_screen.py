"""Synthetic cross-host regression fixtures. No microphone or desktop access."""
import unittest
from unittest.mock import patch
import numpy as np
from PIL import Image

from capture import Recorder
from media import Recording
from payload import export
from timeline import select


class ScreenPromptTests(unittest.TestCase):
    def test_hover_and_return(self):
        base = np.zeros((108, 192, 3), np.uint8)
        hover = base.copy()
        hover[6:16, 10:28] = 255
        repeated = [(i*100, hover if 6 <= i < 21 else base) for i in range(30)]
        chosen = select(repeated, [dict(start=200, end=2100)], 8)
        self.assertEqual(len(chosen), 3)
        self.assertTrue(chosen[1] in range(600, 2100) and chosen[2] >= 2100)
        self.assertEqual(select(repeated, [], 1), [0])
        self.assertEqual(select(repeated, [], 0), [])

    def test_static_and_transient_menu(self):
        blank = np.zeros((108, 192, 3), np.uint8)
        samples = [(i*100, blank) for i in range(20)]
        self.assertEqual(select(samples, [], 8), [0])
        samples[8] = (800, blank + 190)
        self.assertIn(800, select(samples, [], 8))

    def test_multistep_form(self):
        samples = [(i*100, np.full((108, 192, 3), (i//10)*60, np.uint8)) for i in range(40)]
        self.assertEqual({ms//1000 for ms in select(samples, [], 8)}, set(range(4)))

    def test_timestamps_and_exclusion(self):
        rows = [dict(ms=3000, text='fixed', frame=3000, include=True, image=Image.new('RGB',(16,16))),
                dict(ms=500, text='earlier', frame=420, include=False, image=None)]
        result = export(rows, 1)
        self.assertEqual(len(result['files']), 1)
        self.assertNotIn('420ms', result['text'])
        self.assertIn('[00:00.500] earlier', result['text'])
        self.assertIn('screen-01-003000ms.jpg', result['text'])
        with self.assertRaises(ValueError):
            export(rows, 0)
        rows[0]['include'] = False
        self.assertEqual(export(rows, 0)['files'], [])

    def test_paused_mic_never_enters_output(self):
        with patch('capture.perf_counter', side_effect=[10, 11, 12, 13, 14]):
            r = Recorder(Recording(), 1000)
            timing = type('Timing', (), dict(currentTime=0, inputBufferAdcTime=0))
            r.pause(True)
            r.audio(np.full((20, 1), 100), 20, timing, None)
            r.pause(False)
            r.audio(np.full((20, 1), 50), 20, timing, None)
            self.assertEqual(r.sound.sum(), 1000)
            self.assertEqual(r.sound[2000], 50)

    def test_bounded_memory_and_cleanup(self):
        with patch('media.CAP', 8), self.assertRaises(ValueError):
            with Recording() as clip:
                clip.write(b'12345678')
                clip.seek(0)
                clip.write(b'ab')  # MP4 finalization rewrites the header.
                self.assertEqual(clip.getvalue(), b'ab345678')
                clip.seek(0, 2)
                clip.write(b'!')
        self.assertTrue(clip.closed)


if __name__ == '__main__':
    unittest.main()
