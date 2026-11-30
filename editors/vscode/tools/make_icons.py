"""Generate Hydrav icons from the Hydra SVG logo: PNG sizes + Windows .ico. Pure stdlib."""
import math
import os
import struct
import zlib

OUT = ["assets", "editors/vscode/icons"]

# Palette matching the SVG gradients and accents
BG_INNER = (30, 41, 59)      # #1E293B
BG_OUTER = (15, 23, 42)      # #0F172A
EMERALD_HI = (16, 185, 129)  # #10B981
EMERALD_MD = (5, 150, 105)   # #059669
EMERALD_DK = (6, 78, 59)     # #064E3B
ACCENT_HI = (52, 211, 153)   # #34D399
ACCENT_MD = (4, 120, 87)     # #047857
EYE_GOLD = (251, 191, 36)    # #FBBF24


def lerp_color(c1, c2, t):
    t = max(0.0, min(1.0, t))
    return tuple(int(c1[i] + (c2[i] - c1[i]) * t) for i in range(3))


def blend_over(dst, src_rgb, alpha):
    """Alpha-composite src_rgb with alpha in [0, 1] over straight RGBA dst."""
    if alpha <= 0.0:
        return dst
    dr, dg, db, da = dst
    da_f = da / 255.0
    out_a = alpha + da_f * (1.0 - alpha)
    if out_a <= 1e-9:
        return (0, 0, 0, 0)
    sr, sg, sb = src_rgb
    # Convert existing straight dst to premultiplied, blend, then unpremultiply
    pr = sr * alpha + dr * da_f * (1.0 - alpha)
    pg = sg * alpha + dg * da_f * (1.0 - alpha)
    pb = sb * alpha + db * da_f * (1.0 - alpha)
    return (
        min(255, int(pr / out_a)),
        min(255, int(pg / out_a)),
        min(255, int(pb / out_a)),
        min(255, int(out_a * 255.0)),
    )


def cubic_bezier(p0, p1, p2, p3, steps=24):
    pts = []
    for i in range(steps + 1):
        t = i / steps
        u = 1.0 - t
        x = (u**3) * p0[0] + 3 * (u**2) * t * p1[0] + 3 * u * (t**2) * p2[0] + (t**3) * p3[0]
        y = (u**3) * p0[1] + 3 * (u**2) * t * p1[1] + 3 * u * (t**2) * p2[1] + (t**3) * p3[1]
        pts.append((x, y))
    return pts


def seg_dist(x, y, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    denom = dx * dx + dy * dy
    t = 0.0 if denom == 0 else max(0.0, min(1.0, ((x - ax) * dx + (y - ay) * dy) / denom))
    return math.hypot(x - (ax + t * dx), y - (ay + t * dy))


class PolyShape:
    def __init__(self, points, fill_fn, stroke_rgb=None, stroke_w=0.0, stroke_alpha=1.0, alpha=1.0):
        self.pts = points
        self.fill_fn = fill_fn
        self.stroke_rgb = stroke_rgb
        self.stroke_w = stroke_w
        self.stroke_alpha = stroke_alpha
        self.alpha = alpha
        pad = stroke_w * 0.5 + 2.0
        self.min_x = min(p[0] for p in points) - pad
        self.max_x = max(p[0] for p in points) + pad
        self.min_y = min(p[1] for p in points) - pad
        self.max_y = max(p[1] for p in points) + pad

    def contains(self, x, y):
        if x < self.min_x or x > self.max_x or y < self.min_y or y > self.max_y:
            return False
        inside = False
        n = len(self.pts)
        j = n - 1
        for i in range(n):
            xi, yi = self.pts[i]
            xj, yj = self.pts[j]
            if ((yi > y) != (yj > y)) and (x < (xj - xi) * (y - yi) / ((yj - yi) or 1e-12) + xi):
                inside = not inside
            j = i
        return inside

    def stroke_dist(self, x, y):
        if not self.stroke_rgb or self.stroke_w <= 0:
            return float("inf")
        best = float("inf")
        n = len(self.pts)
        for i in range(n):
            ax, ay = self.pts[i]
            bx, by = self.pts[(i + 1) % n]
            d = seg_dist(x, y, ax, ay, bx, by)
            if d < best:
                best = d
        return best


def hydra_grad(x, y):
    t = max(0.0, min(1.0, ((x - 44.0) + (y - 32.0)) / (212.0 + 194.0)))
    if t < 0.5:
        return lerp_color(EMERALD_HI, EMERALD_MD, t * 2.0)
    return lerp_color(EMERALD_MD, EMERALD_DK, (t - 0.5) * 2.0)


def accent_grad(x, y):
    t = max(0.0, min(1.0, (y - 32.0) / 186.0))
    return lerp_color(ACCENT_HI, ACCENT_MD, t)


def mirror_x(pts):
    return [(256.0 - x, y) for x, y in pts]


def build_shapes():
    shapes = []

    # Base coiled tail / trunk
    tail1 = (
        cubic_bezier((96, 218), (96, 196), (160, 196), (160, 218))[1:]
        + cubic_bezier((160, 218), (160, 226), (96, 226), (96, 218))[1:]
    )
    tail2 = (
        cubic_bezier((104, 205), (104, 185), (152, 185), (152, 205))[1:]
        + cubic_bezier((152, 205), (152, 213), (104, 213), (104, 205))[1:]
    )
    shapes.append(PolyShape(tail1, lambda x, y: EMERALD_DK))
    shapes.append(PolyShape(tail2, lambda x, y: ACCENT_MD))

    # Left hydra neck, head/horns, jaw, eye
    left_neck = (
        cubic_bezier((122, 195), (110, 165), (55, 150), (52, 105))[1:]
        + cubic_bezier((52, 105), (50, 85), (62, 72), (74, 68))[1:]
        + [(82, 82)]
        + cubic_bezier((82, 82), (72, 86), (68, 95), (70, 108))[1:]
        + cubic_bezier((70, 108), (74, 138), (120, 152), (128, 190))[1:]
    )
    left_head = [
        (74, 68), (58, 52), (66, 72), (46, 66), (60, 80),
        (44, 92), (66, 94), (78, 104), (88, 92), (82, 82),
    ]
    left_jaw = [(46, 95), (66, 97), (74, 105), (54, 105)]
    left_eye = [(62, 82), (70, 79), (68, 85)]

    shapes.append(PolyShape(left_neck, hydra_grad))
    shapes.append(PolyShape(left_head, accent_grad))
    shapes.append(PolyShape(left_jaw, lambda x, y: EMERALD_DK))
    shapes.append(PolyShape(left_eye, lambda x, y: EYE_GOLD))

    # Right hydra (mirrored)
    shapes.append(PolyShape(mirror_x(left_neck), hydra_grad))
    shapes.append(PolyShape(mirror_x(left_head), accent_grad))
    shapes.append(PolyShape(mirror_x(left_jaw), lambda x, y: EMERALD_DK))
    shapes.append(PolyShape(mirror_x(left_eye), lambda x, y: EYE_GOLD))

    # Center hydra neck, crown, snout, ridge, eyes
    center_neck = (
        cubic_bezier((114, 198), (114, 155), (116, 115), (118, 76))[1:]
        + [(138, 76)]
        + cubic_bezier((138, 76), (140, 115), (142, 155), (142, 198))[1:]
    )
    center_crown = [(118, 76), (102, 42), (116, 58), (128, 32), (140, 58), (154, 42), (138, 76)]
    center_snout = [(112, 68), (128, 56), (144, 68), (148, 92), (136, 112), (128, 118), (120, 112), (108, 92)]
    center_ridge = [(128, 58), (134, 88), (128, 114), (122, 88)]
    eye_l = [(114, 82), (123, 86), (117, 90)]
    eye_r = [(142, 82), (133, 86), (139, 90)]

    shapes.append(PolyShape(center_neck, hydra_grad))
    shapes.append(PolyShape(center_crown, lambda x, y: ACCENT_MD))
    shapes.append(PolyShape(center_snout, accent_grad))
    shapes.append(PolyShape(center_ridge, lambda x, y: EMERALD_DK, alpha=0.5))
    shapes.append(PolyShape(eye_l, lambda x, y: EYE_GOLD))
    shapes.append(PolyShape(eye_r, lambda x, y: EYE_GOLD))

    return shapes


SHAPES = build_shapes()
SCALES = [
    (122, 185, 134, 185),
    (121, 172, 135, 172),
    (121, 159, 135, 159),
    (122, 146, 134, 146),
    (123, 133, 133, 133),
]


def sample(x, y, simple=False):
    """Sample in 256x256 SVG coordinate space."""
    # Backdrop circle (r=120, stroke=4 #10B981) + inner guide ring (r=110, alpha=0.3)
    dist_c = math.hypot(x - 128.0, y - 128.0)
    if dist_c > 122.0:
        return (0, 0, 0, 0)

    t_bg = min(1.0, dist_c / 128.0)
    col = blend_over((0, 0, 0, 0), lerp_color(BG_INNER, BG_OUTER, t_bg), 1.0)

    if abs(dist_c - 110.0) <= 0.6:
        col = blend_over(col, EMERALD_HI, 0.3)

    if abs(dist_c - 120.0) <= 2.0:
        col = blend_over(col, EMERALD_HI, 1.0)

    for sh in SHAPES:
        if sh.contains(x, y):
            col = blend_over(col, sh.fill_fn(x, y), sh.alpha)

    if not simple:
        for ax, ay, bx, by in SCALES:
            if seg_dist(x, y, ax, ay, bx, by) <= 1.25:
                col = blend_over(col, ACCENT_HI, 0.7)

        for nx, ny in ((124.0, 105.0), (132.0, 105.0)):
            if math.hypot(x - nx, y - ny) <= 1.5:
                col = blend_over(col, BG_OUTER, 1.0)

    return col


def render(n, simple=False):
    px = []
    for py in range(n):
        row = []
        for pxx in range(n):
            x = (pxx + 0.5) * 256.0 / n
            y = (py + 0.5) * 256.0 / n
            row.append(sample(x, y, simple))
        px.append(row)
    return px


def shrink(px, size):
    n = len(px)
    f = n // size
    out = []
    for y in range(size):
        row = []
        for x in range(size):
            r = g = b = a = 0
            for dy in range(f):
                for dx in range(f):
                    pr, pg, pb, pa = px[y * f + dy][x * f + dx]
                    r += pr * pa
                    g += pg * pa
                    b += pb * pa
                    a += pa
            row.append((r // a, g // a, b // a, a // (f * f)) if a else (0, 0, 0, 0))
        out.append(row)
    return out


def write_png(path, px):
    h = len(px)
    w = len(px[0])
    raw = b"".join(b"\x00" + bytes(v for p in row for v in p) for row in px)

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    data = b"\x89PNG\r\n\x1a\n"
    data += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(raw, 9))
    data += chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(data)
    return data


def write_ico(path, frames):
    out = struct.pack("<HHH", 0, 1, len(frames))
    offset = 6 + 16 * len(frames)
    blob = b""
    for size, data in frames:
        s = 0 if size >= 256 else size
        out += struct.pack("<BBBBHHII", s, s, 0, 0, 1, 32, len(data), offset)
        blob += data
        offset += len(data)
    with open(path, "wb") as f:
        f.write(out + blob)


def main():
    os.chdir(_repo_root())
    for d in OUT:
        os.makedirs(d, exist_ok=True)
    big = render(512)
    small = render(256, simple=True)
    pngs = {}
    for s in (512, 256, 128, 64, 48):
        pngs[s] = write_png(os.path.join("assets", f"logo-{s}.png"), shrink(big, s))
    for s in (32, 16):
        pngs[s] = write_png(os.path.join("assets", f"logo-{s}.png"), shrink(small, s))
    for d in OUT:
        write_png(os.path.join(d, "logo.png"), shrink(big, 128))
        write_png(os.path.join(d, "hv-dark.png"), shrink(big, 128))
        write_png(os.path.join(d, "hv-light.png"), shrink(big, 128))
    write_ico(os.path.join("assets", "hydrav.ico"), [(s, pngs[s]) for s in (16, 32, 48, 256)])
    print("icons written to assets/ and editors/vscode/icons/")

def _repo_root():
    p = os.path.dirname(os.path.abspath(__file__))
    for _ in range(8):
        if os.path.isfile(os.path.join(p, "Cargo.toml")):
            return p
        p = os.path.dirname(p)
    raise SystemExit("Cargo.toml not found above this script — is it inside the hydrav repo?")


if __name__ == "__main__":
    main()