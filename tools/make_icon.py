"""Generates assets/flickycut.ico (16, 24, 32, 48, 64, 128, 256 px) using pure Python + numpy.
Design: warm obsidian squircle with gold rim + diagonally sliced amber-gold Play triangle + spark cut."""
import os, struct, zlib
import numpy as np

def png_bytes(rgba):
    h, w, _ = rgba.shape
    raw = b''.join(b'\x00' + rgba[y].tobytes() for y in range(h))
    def chunk(tag, data):
        return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data) & 0xFFFFFFFF)
    ihdr = struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', ihdr) + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b'')

def sd_rounded_box(px, py, bx, by, r):
    qx = np.abs(px) - bx + r
    qy = np.abs(py) - by + r
    return np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r

def sd_triangle(px, py, p0, p1, p2):
    def edge(ax, ay, bx, by):
        ex, ey = bx - ax, by - ay
        wx, wy = px - ax, py - ay
        t = np.clip((wx * ex + wy * ey) / (ex * ex + ey * ey), 0.0, 1.0)
        dx, dy = wx - ex * t, wy - ey * t
        return dx * dx + dy * dy, ex * wy - ey * wx
    d0, c0 = edge(*p0, *p1)
    d1, c1 = edge(*p1, *p2)
    d2, c2 = edge(*p2, *p0)
    d = np.sqrt(np.minimum(np.minimum(d0, d1), d2))
    inside = ((c0 >= 0) & (c1 >= 0) & (c2 >= 0)) | ((c0 <= 0) & (c1 <= 0) & (c2 <= 0))
    return np.where(inside, -d, d)

def sd_segment(px, py, ax, ay, bx, by):
    ex, ey = bx - ax, by - ay
    wx, wy = px - ax, py - ay
    t = np.clip((wx * ex + wy * ey) / (ex * ex + ey * ey), 0.0, 1.0)
    return np.hypot(wx - ex * t, wy - ey * t)

def render(size):
    # Supersample 2x for crisp edges even at 16px
    ss = size * 2
    lin = (np.arange(ss) + 0.5) / ss * 2.0 - 1.0
    x, y = np.meshgrid(lin, lin)
    px_size = 2.0 / ss

    # Outer squircle background
    d_box = sd_rounded_box(x, y, 0.90, 0.90, 0.34)
    bg_a = np.clip(0.5 - d_box / (px_size * 1.2), 0.0, 1.0)

    # Subtle vertical obsidian gradient (#24201D top -> #13110F bottom)
    t_bg = np.clip((y + 0.9) / 1.8, 0.0, 1.0)
    r = (36 * (1 - t_bg) + 19 * t_bg) / 255.0
    g = (32 * (1 - t_bg) + 17 * t_bg) / 255.0
    b = (29 * (1 - t_bg) + 15 * t_bg) / 255.0

    # Warm gold rim glow on squircle border
    rim = np.clip(1.0 - np.abs(d_box + 0.03) / 0.045, 0.0, 1.0) * 0.65
    r = r * (1 - rim) + (224 / 255.0) * rim
    g = g * (1 - rim) + (180 / 255.0) * rim
    b = b * (1 - rim) + (58 / 255.0) * rim

    # Amber-gold Play triangle (slightly right of center for optical balance)
    d_tri = sd_triangle(x, y, (-0.34, -0.46), (-0.34, 0.46), (0.50, 0.0)) - 0.045
    # Diagonal "cut" slit slicing cleanly across the play button
    d_cut = sd_segment(x, y, -0.52, 0.44, 0.56, -0.46) - 0.055
    tri_mask = np.clip(0.5 - d_tri / (px_size * 1.4), 0.0, 1.0) * np.clip(0.5 + d_cut / (px_size * 1.4), 0.0, 1.0)

    # Gold gradient on the triangle (#FCE078 top-left -> #DC9C22 bottom-right)
    t_tri = np.clip((x + y + 0.8) / 1.6, 0.0, 1.0)
    tr_r = (252 * (1 - t_tri) + 220 * t_tri) / 255.0
    tr_g = (224 * (1 - t_tri) + 156 * t_tri) / 255.0
    tr_b = (120 * (1 - t_tri) + 34 * t_tri) / 255.0
    r = r * (1 - tri_mask) + tr_r * tri_mask
    g = g * (1 - tri_mask) + tr_g * tri_mask
    b = b * (1 - tri_mask) + tr_b * tri_mask

    # Crisp warm-white spark accent along the upper cut blade
    d_spark = sd_segment(x, y, -0.44, 0.37, 0.48, -0.39) - 0.018
    spark = np.clip(0.5 - d_spark / (px_size * 1.5), 0.0, 1.0) * 0.92
    r = r * (1 - spark) + 1.0 * spark
    g = g * (1 - spark) + 0.97 * spark
    b = b * (1 - spark) + 0.86 * spark

    img = np.stack([r, g, b, bg_a], axis=-1).reshape(size, 2, size, 2, 4).mean(axis=(1, 3))
    return np.clip(img * 255.0 + 0.5, 0, 255).astype(np.uint8)

def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    assets = os.path.join(root, 'assets')
    os.makedirs(assets, exist_ok=True)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    pngs = [png_bytes(render(s)) for s in sizes]
    # Save a 256px preview PNG for inspection in out/shots/logo_256.png
    os.makedirs(os.path.join(root, 'out', 'shots'), exist_ok=True)
    with open(os.path.join(root, 'out', 'shots', 'logo_256.png'), 'wb') as f:
        f.write(pngs[-1])
    # Pack ICO (PNG-in-ICO format, supported natively since Windows Vista)
    header = struct.pack('<HHH', 0, 1, len(sizes))
    offset = 6 + 16 * len(sizes)
    entries = []
    for s, data in zip(sizes, pngs):
        dim = 0 if s == 256 else s
        entries.append(struct.pack('<BBBBHHII', dim, dim, 0, 0, 1, 32, len(data), offset))
        offset += len(data)
    out_ico = os.path.join(assets, 'flickycut.ico')
    with open(out_ico, 'wb') as f:
        f.write(header + b''.join(entries) + b''.join(pngs))
    print(f'wrote {out_ico} ({os.path.getsize(out_ico)} bytes)')

if __name__ == '__main__':
    main()
