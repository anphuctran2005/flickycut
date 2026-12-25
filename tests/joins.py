"""Looks at the brightness of each frame of the videos that `test_engine joins` exported: white, then black, with a transition of
0.5 s around the first second."""
import subprocess, sys
import numpy as np
bad = 0
for name in ("dissolve", "black"):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", f"join_{name}.mp4", "-vf", "crop=16:16,format=yuv420p,extractplanes=y", "-pix_fmt", "gray", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
    level = np.frombuffer(raw, np.uint8).reshape(-1, 256).mean(axis=1)
    x = (np.arange(len(level)) / 60 - 0.75) / 0.5
    # As it is in the file, where white is 235 and black 16.
    want = 16 + 219 * (1 - np.clip(x if name == "dissolve" else x * 2, 0, 1))
    off = np.abs(level - want).max()
    ok = len(level) == 120 and off <= 3
    bad += not ok
    print(f"{name}: {len(level)} frames, brightness at most {off:.1f} of 255 off: {'ok' if ok else 'WRONG'}")
sys.exit(bad)
