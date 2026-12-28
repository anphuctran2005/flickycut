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
# join_slide.mp4: white clip pushes out to the left while black clip slides in over frames 45..75 (0.75s..1.25s).
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", "join_slide.mp4", "-f", "rawvideo", "-pix_fmt", "gray", "-"], capture_output=True, check=True).stdout
slide = np.frombuffer(raw, np.uint8).reshape(-1, 720, 1280).astype(float) / 255.0
p = np.clip((np.arange(len(slide)) / 60 - 0.75) / 0.5, 0, 1)
e = np.where(p < 0.5, 4 * p ** 3, 1 - (-2 * p + 2) ** 3 / 2)
white_part = slide[:, 360, :].mean(axis=1)
off_slide = np.abs(white_part - (1 - e)).max()
ok = len(slide) == 120 and off_slide < 0.03
bad += not ok
print(f"slide_left: {len(slide)} frames, white share at most {off_slide:.3f} off cubic curve: {'ok' if ok else 'WRONG'}")
# join_flash.mp4: white -> flash -> black; frame 60 (midpoint) is peak white (>= 230).
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", "join_flash.mp4", "-vf", "crop=16:16,format=yuv420p,extractplanes=y", "-pix_fmt", "gray", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
fl = np.frombuffer(raw, np.uint8).reshape(-1, 256).mean(axis=1)
ok = len(fl) == 120 and fl[60] >= 225 and fl[90] <= 20
bad += not ok
print(f"flash: {len(fl)} frames, midpoint {fl[60]:.1f}, after {fl[90]:.1f}: {'ok' if ok else 'WRONG'}")
# look.mp4 is in color for one second, then gray.
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", "look.mp4", "-vf", "extractplanes=u", "-pix_fmt", "gray", "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
color = np.abs(np.frombuffer(raw, np.uint8).reshape(-1, 640 * 360).astype(float) - 128).mean(axis=1)
ok = len(color) == 60 and color[:30].min() > 20 and color[30:].max() < 1.5
bad += not ok
print(f"gray from the second clip on: {color[:30].min():.1f}, then {color[30:].max():.1f}: {'ok' if ok else 'WRONG'}")
sys.exit(bad)
