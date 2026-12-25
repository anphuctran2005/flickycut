"""Looks at the videos that test_engine exported at several speeds. In sync the picture turns white and a tone of 1000 Hz
begins at 1 s; voice is a steady sound of 110 Hz with overtones. Run in out/ after test_engine. Needs numpy and ffmpeg."""
import subprocess, sys
from concurrent.futures import ThreadPoolExecutor
import numpy as np

SPEEDS = [25, 50, 75, 100, 150, 200, 400]
RATE = 48000

def run(*args):
    return subprocess.run(['ffmpeg', '-v', 'error', *args, '-'], capture_output=True, check=True).stdout
def sound(name):
    return np.frombuffer(run('-i', name, '-ac', '1', '-ar', str(RATE), '-f', 'f32le'), 'f4')
def pitch(s, low, high):
    """The strongest frequency there, to a fraction of a bin."""
    p = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << 19))
    f = np.fft.rfftfreq(1 << 19, 1 / RATE)
    return f[np.argmax(np.where((f > low) & (f < high), p, 0))]
def level(s, n):
    s = s[:len(s) // n * n].reshape(-1, n)
    return np.sqrt((s ** 2).mean(1))

def sync(speed):
    name = f'speed_sync_{speed}.mp4'
    light = np.frombuffer(run('-i', name, '-vf', 'scale=16:9', '-f', 'rawvideo', '-pix_fmt', 'gray'), 'u1').reshape(-1, 144).mean(1)
    seen = np.argmax(light > 128) / 60 * 1000
    s = sound(name)
    # Half as loud as it will be, in windows of 2 ms.
    l = level(s, 96)
    heard = np.argmax(l > np.median(l[l > l.max() / 4]) / 2) * 2
    hz = pitch(s[int((heard / 1000 + 0.05) * RATE):][:RATE // 4], 200, 5000)
    want = 100_000 / speed
    ok = abs(seen - want) < 17.5 and abs(heard - seen) < 40 and abs(hz - 1000) < 5
    return ok, f'sync {speed}%: seen at {seen:.0f} ms, heard at {heard:.0f} ms, due {want:.0f} ms, {hz:.1f} Hz'
def voice(speed):
    s = sound(f'speed_voice_{speed}.mp4')
    length = len(s) / RATE
    s = s[int(0.1 * RATE):int((3 * 100 / speed - 0.1) * RATE)]
    hz, l = pitch(s, 80, 140), level(s, RATE // 55)
    ok = abs(hz - 110) < 1.5 and l.min() > l.mean() * 0.8 and l.max() < l.mean() * 1.2 and abs(length - 300 / speed) < 0.06
    return ok, f'voice {speed}%: {hz:.1f} Hz, level {l.min() / l.mean():.2f} to {l.max() / l.mean():.2f} of the mean, {length:.2f} s'

with ThreadPoolExecutor(4) as pool:
    results = list(pool.map(sync, SPEEDS)) + list(pool.map(voice, SPEEDS))
for ok, text in results: print(f'{text}: {"ok" if ok else "WRONG"}')
sys.exit(not all(ok for ok, _ in results))
