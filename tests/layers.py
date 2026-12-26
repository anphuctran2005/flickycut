"""Looks at the video that test_engine exported with two layers: which of them is on in each frame. Also whether an export is the
same, bit for bit, when the processor decodes some of it. Run in out/ after test_engine. Needs numpy and ffmpeg."""
import subprocess, sys
import numpy as np

w, h = 320, 180
r = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'layers.mp4', '-frames:v', '75', '-vf', f'scale={w}:{h}', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], capture_output=True, check=True)
all = np.frombuffer(r.stdout, 'u1').reshape(-1, h, w).astype('i2')
bad = len(all) != 75
for name, x, first, last in [('left', 80, 15, 59), ('right', 240, 30, 44)]:
    # 40 % of the frame, so 64 pixels to each side of its middle and 36 up and down.
    inside = all[:, 60:120, x - 58:x + 58].std(axis=(1, 2)) > 20
    outside = np.concatenate([all[:, :50, x - 78:x + 78], all[:, 130:, x - 78:x + 78]], 1).max(axis=(1, 2)) > 24
    on = list(np.where(inside)[0])
    ok = on == list(range(first, last + 1)) and not outside.any()
    print(f'{name}: on in frames {on[0] if on else None}..{on[-1] if on else None}, {outside.sum()} with something outside: {"ok" if ok else "WRONG"}')
    bad |= not ok
one, two = [subprocess.run(['ffmpeg', '-v', 'error', '-i', f'helped{n}.mp4', '-map', '0', '-c', 'copy', '-f', 'streamhash', '-'], capture_output=True, check=True).stdout for n in (0, 2)]
print(f'decoded by the card alone, and with the processor: {"the same" if one == two else "DIFFERENT"}')
sys.exit(int(bad or one != two))
