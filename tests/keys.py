"""Looks at the video that test_engine exported with a white picture that goes across and grows: where its middle is and how wide it is
in each frame, against what its keys say. Run in out/ after test_engine. Needs numpy and ffmpeg."""
import subprocess, sys
import numpy as np

w, h = 1280, 720
r = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'keys.mp4', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], capture_output=True, check=True)
all = np.frombuffer(r.stdout, 'u1').reshape(-1, h, w).astype('f8')
light = np.clip((all - 16) / 219, 0, 1)
light[light < 0.02] = 0
s = np.linspace(0, 1, 100001)
curve = lambda a, b: 3 * (1 - s) ** 2 * s * a + 3 * (1 - s) * s ** 2 * b + s ** 3
part = np.interp(np.clip((np.arange(len(all)) / 30 - 0.5) / 2, 0, 1), curve(0.65, 0.35), curve(0, 1))
size = light.sum(axis=(1, 2))
middle = (light.sum(axis=1) * (np.arange(w) + 0.5)).sum(axis=1) / size
wide = np.sqrt(size * 16 / 9)
off = np.abs(middle - (0.2 + 0.6 * part) * w).max(), np.abs(wide - (0.2 + 0.2 * part) * w).max()
steps = np.diff(middle)
ok = len(all) == 90 and off[0] < 0.5 and off[1] < 1 and steps.min() > -0.1
print(f'{len(all)} frames, {middle[0]:.1f} to {middle[-1]:.1f}: at most {off[0]:.2f} pixels from its place, and {off[1]:.2f} wider or narrower: {"ok" if ok else "WRONG"}')
sys.exit(int(not ok))
