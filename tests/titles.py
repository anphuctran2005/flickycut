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
# Red from 0.5 to 2 s, green over it from 0.5 to 1.5 s, and blue over both from 1 to 1.5 s: the pixel in the middle.
r = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'title_lanes.mp4', '-frames:v', '60', '-vf', 'crop=8:8', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True, check=True)
mid = np.frombuffer(r.stdout, 'u1').reshape(-1, 64, 3).mean(1)
want = [None] * 15 + [(0, 255, 0)] * 15 + [(0, 0, 255)] * 15 + [(255, 0, 0)] * 15
wrong = [i for i in range(15, 60) if np.abs(mid[i] - want[i]).max() > 40]
print(f'three lanes: {len(mid)} frames, {len(wrong)} in the wrong order: {"ok" if len(mid) == 60 and not wrong else "WRONG"}')
bad |= bool(wrong) or len(mid) != 60
# Styled title: blue background pill + yellow text from 1 to 2 s (frames 30..60) at 1280x720.
r = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'title_styled.mp4', '-frames:v', '45', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True, check=True)
styled = np.frombuffer(r.stdout, 'u1').reshape(-1, 720, 1280, 3).astype('i2')
r0 = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'plain_small.mp4', '-frames:v', '45', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True, check=True)
plain = np.frombuffer(r0.stdout, 'u1').reshape(-1, 720, 1280, 3).astype('i2')
before_diff = (np.abs(styled[10] - plain[10]).max(2) > 20).sum()
during_diff = (np.abs(styled[40, 280:440, 240:1040] - plain[40, 280:440, 240:1040]).max(2) > 20).sum()
crop = styled[40, 280:440, 240:1040]
yellow_txt = ((crop[:, :, 0] > 180) & (crop[:, :, 1] > 150) & (crop[:, :, 2] < 80)).sum()
styled_ok = before_diff == 0 and during_diff > 25000 and yellow_txt > 5000
print(f'styled title: before_diff={before_diff} during_diff={during_diff} yellow_txt={yellow_txt}: {"ok" if styled_ok else "WRONG"}')
bad |= not styled_ok
# Karaoke word-by-word highlight: at 0.5 s (frame 15) left word is yellow & right is white; at 1.5 s (frame 45) swapped!
rk = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'title_karaoke.mp4', '-frames:v', '55', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True, check=True)
kar = np.frombuffer(rk.stdout, 'u1').reshape(-1, 720, 1280, 3)
def yellow_px(img): return ((img[:, :, 0] > 180) & (img[:, :, 1] > 150) & (img[:, :, 2] < 80)).sum()
f15_l, f15_r = int(yellow_px(kar[15, 260:460, 200:640])), int(yellow_px(kar[15, 260:460, 640:1080]))
f45_l, f45_r = int(yellow_px(kar[45, 260:460, 200:640])), int(yellow_px(kar[45, 260:460, 640:1080]))
kar_ok = (f15_l - f45_l) > 4000 and (f45_r - f15_r) > 3000 and f15_r < 200
print(f'karaoke: dL={f15_l - f45_l} dR={f45_r - f15_r} (f15 L={f15_l} R={f15_r}, f45 L={f45_l} R={f45_r}): {"ok" if kar_ok else "WRONG"}')
bad |= not kar_ok
sys.exit(bad)
