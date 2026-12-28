"""Checks the motion blur exported by test_engine (blur.mp4): a 20% white box moving diagonally from (15%,20%) to (85%,80%)
between t=0.5s and t=1.5s at 30fps with blur=100 (shutter 1/30s). Verifies streak length, direction, and still frames."""
import subprocess, sys
import numpy as np

w, h = 1280, 720
r = subprocess.run(['ffmpeg', '-v', 'error', '-i', 'blur.mp4', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], capture_output=True, check=True)
frames = np.frombuffer(r.stdout, 'u1').reshape(-1, h, w).astype('f8')
light = frames / 255.0

# Expected box size at 20% of 1280x720: 256 x 144.
bw, bh = 256.0, 144.0
# Expected shutter travel at blur=100 (shutter = 1/30s) during constant velocity over 1.0s:
dx_exp = 0.7 * w / 30.0  # 29.8667 px
dy_exp = 0.6 * h / 30.0  # 14.4000 px
travel_exp = np.hypot(dx_exp, dy_exp)
angle_exp = np.degrees(np.arctan2(dy_exp, dx_exp))

# 1. Still frames (t=0.1s..0.3s and t=1.8s..2.5s): sharp edges, exact area, no blur smear.
still_errs = []
for f in [5, 10, 60, 75]:
    area = light[f].sum()
    still_errs.append(abs(area - bw * bh) / (bw * bh))
    # Width of lit pixels (>0.5) on center row must be 256 px (within 1 px of H.264 rounding).
    row = light[f, int(round((0.2 if f < 15 else 0.8) * h))]
    lit = (row > 0.5).sum()
    assert abs(lit - bw) <= 1.5, f'still frame {f} width {lit} != {bw}'
    # No wide gray ramp on still frame.
    ramp = ((row > 0.1) & (row < 0.9)).sum()
    assert ramp <= 4, f'still frame {f} has gray ramp {ramp} px'

# 2. Moving frames (t=0.7s..1.3s, frames 21..39): compare against analytic motion-blurred box in Python.
max_len_err = 0.0
max_ang_err = 0.0
max_mae = 0.0
xs = np.arange(w) + 0.5
ys = np.arange(h) + 0.5
for f in range(21, 40):
    t = f / 30.0
    p = t - 0.5
    cx = (0.15 + 0.7 * p) * w
    cy = (0.20 + 0.6 * p) * h
    # Analytic 48-sample motion blur of the box in Python.
    us = (np.arange(48) + 0.5) / 48.0 - 0.5
    pred = np.zeros((h, w), dtype='f8')
    x0_all = cx + us * dx_exp - bw / 2
    y0_all = cy + us * dy_exp - bh / 2
    # Only compute in bounding box for speed.
    ix0, ix1 = max(0, int(x0_all.min()) - 2), min(w, int(x0_all.max() + bw) + 3)
    iy0, iy1 = max(0, int(y0_all.min()) - 2), min(h, int(y0_all.max() + bh) + 3)
    sub_x = xs[ix0:ix1][None, :]
    sub_y = ys[iy0:iy1][:, None]
    acc = np.zeros((iy1 - iy0, ix1 - ix0), dtype='f8')
    for u in us:
        csx = cx + u * dx_exp
        csy = cy + u * dy_exp
        cov_x = np.clip(bw / 2 + 0.5 - np.abs(sub_x - csx), 0, 1)
        cov_y = np.clip(bh / 2 + 0.5 - np.abs(sub_y - csy), 0, 1)
        acc += cov_x * cov_y
    acc /= len(us)
    got = light[f, iy0:iy1, ix0:ix1]
    mae = np.abs(got - acc).mean()
    max_mae = max(max_mae, mae)

    # Measure streak (dx, dy) from the second central moments of the exported frame:
    # A sharp box (bw x bh) convolved with a uniform shutter (dx, dy) has
    # Var(x) = (bw^2 + dx^2) / 12, Var(y) = (bh^2 + dy^2) / 12, Cov(x, y) = dx * dy / 12.
    wsum = got.sum()
    mx = (got * sub_x).sum() / wsum
    my = (got * sub_y).sum() / wsum
    vx = (got * (sub_x - mx) ** 2).sum() / wsum
    vy = (got * (sub_y - my) ** 2).sum() / wsum
    cxy = (got * (sub_x - mx) * (sub_y - my)).sum() / wsum
    got_dx = np.sqrt(max(0.0, 12.0 * vx - bw ** 2))
    got_dy = np.sqrt(max(0.0, 12.0 * vy - bh ** 2)) * (1.0 if cxy >= 0 else -1.0)
    got_len = np.hypot(got_dx, got_dy)
    got_ang = np.degrees(np.arctan2(got_dy, got_dx))
    max_len_err = max(max_len_err, abs(got_len - travel_exp))
    max_ang_err = max(max_ang_err, abs(got_ang - angle_exp))

ok = len(frames) == 90 and max_mae < 0.015 and max_len_err < 1.5 and max_ang_err < 2.0
print(f'{len(frames)} frames, streak expected {travel_exp:.1f} px @ {angle_exp:.1f} deg: max length err {max_len_err:.2f} px, angle err {max_ang_err:.2f} deg, MAE {max_mae:.4f}: {"ok" if ok else "WRONG"}')
sys.exit(int(not ok))
