"""Checks fx.mp4 exported by test_engine: a 40% centered white box with 3 stacked effects (Bloom 90%, Vignette 80%, Grain 60%).
Verifies: Bloom halo outside the box, Vignette darkening toward corners, and Grain varying across frames."""
import subprocess, sys
import numpy as np

w, h = 1280, 720
r = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'fx.mp4', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], capture_output=True, check=True)
frames = np.frombuffer(r.stdout, 'u1').reshape(-1, h, w).astype('f8') / 255.0
assert len(frames) == 60, f'expected 60 frames, got {len(frames)}'

# 40% box in 1280x720: 512 x 288, spans x=[384..896], y=[216..504].
f0, f5 = frames[10], frames[25]
center = f0[h // 2 - 20:h // 2 + 20, w // 2 - 20:w // 2 + 20].mean()
halo = f0[h // 2 - 10:h // 2 + 10, 896 + 8:896 + 24].mean()
far = f0[10:40, 10:40].mean()
# Grain changes frame-to-frame inside the box.
grain_diff = np.abs(f0[h // 2 - 40:h // 2 + 40, w // 2 - 40:w // 2 + 40] - f5[h // 2 - 40:h // 2 + 40, w // 2 - 40:w // 2 + 40]).mean()

ok = center > 0.85 and halo > 0.08 and far < 0.03 and grain_diff > 0.008
print(f'{len(frames)} frames: center={center:.3f}, bloom_halo={halo:.3f}, corner={far:.3f}, grain_diff={grain_diff:.4f}: {"ok" if ok else "WRONG"}')
sys.exit(int(not ok))
