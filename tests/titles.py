"""Compares the videos that test_engine exported with and without a title: it must be on from 1 to 2 s only, and in the
same place of the frame at every size. Run in out/ after test_engine. Needs numpy and ffmpeg."""
import subprocess, sys
import numpy as np

def frames(name, w, h):
    r = subprocess.run(['ffmpeg', '-v', 'error', '-i', name, '-frames:v', '75', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], capture_output=True, check=True)
    return np.frombuffer(r.stdout, 'u1').reshape(-1, h, w).astype('i2')

bad = False
for kind, w, h in [('wide', 1920, 1080), ('small', 1280, 720), ('tall', 1080, 1920)]:
    d = np.abs(frames(f'title_{kind}.mp4', w, h) - frames(f'plain_{kind}.mp4', w, h)) > 60
    on = [i for i in range(len(d)) if d[i].sum() > w * h / 2000]
    ys, xs = np.where(d[30:60].sum(0) > 5)
    k = min(w, h) / 1080
    box = [xs.min(), xs.max() + 1, ys.min(), ys.max() + 1]
    x, y = (box[0] + box[1]) / 2 / w, (box[2] + box[3]) / 2 / h
    size = (box[1] - box[0]) / k, (box[3] - box[2]) / k
    ok = on == list(range(30, 60)) and abs(x - 0.3) < 0.01 and abs(y - 0.25) < 0.02
    if kind == 'wide': first = size
    ok = ok and abs(size[0] - first[0]) < 8 and abs(size[1] - first[1]) < 8
    print(f'{kind}: on in frames {on[0]}..{on[-1]}, middle {x:.4f} {y:.4f}, size {size[0]:.0f}x{size[1]:.0f}: {"ok" if ok else "WRONG"}')
    bad |= not ok
sys.exit(bad)
