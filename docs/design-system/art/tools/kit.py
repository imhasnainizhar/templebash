"""reusable scene builders (cell level)"""
import math
import numpy as np
from lib import *


def rngs(seed):
    return np.random.default_rng(seed)


def jag(rng, W, y_lo, y_hi, step=(6, 13), x0=-4, x1=None, smooth=0.0):
    """random alternating peaks and valleys across the width: [(x, y)] in rows"""
    x1 = W + 6 if x1 is None else x1
    pts, x, up = [], x0, bool(rng.integers(0, 2))
    while x < x1:
        y = rng.uniform(y_lo, y_lo + (y_hi - y_lo) * 0.3) if up else rng.uniform(y_lo + (y_hi - y_lo) * 0.55, y_hi)
        pts.append((x, y))
        x += rng.uniform(*step)
        up = not up
    return pts


def crest(pts):
    xs = np.array([p[0] for p in pts], float)
    ys = np.array([p[1] for p in pts], float)
    return lambda x: np.interp(np.asarray(x, float), xs, ys)


def mountains(L, pts, base, edge="t", fill="d", fade=7, light="right", gap=3, hatch_end=1.0, lit_dots=False, edgestyle="ascii", snow=0, body=None, strata=0):
    """faceted ridge: hatch lines on the shaded face, fading out below the crest; the body hides what is behind it"""
    f = crest(pts)
    W = L.W
    for x in range(W):
        yc = float(f(x + 0.5))
        sl = float(f(x + 1.0) - f(x))
        r0 = int(math.floor(yc))
        shaded = (sl < -0.15) if light == "right" else (sl > 0.15)
        for r in range(max(0, r0 + 1), base + 1):
            d = r - yc
            ch = " "
            if d < fade and d > 0.3:
                fall = 1.0 - d / fade
                if shaded and fall > 0.12 and (x + r) % gap == 0:
                    ch = "/" if light == "right" else "\\"
                elif lit_dots and (not shaded) and fall > 0.5 and (x + 2 * r) % 5 == 0:
                    ch = "."
            if body and d >= fade and ch == " " and (x + 2 * r) % body[1] == 0:
                ch = body[0]
            if strata and ch == " " and d > 1 and (r % strata == 0) and ((x * 7 + r * 3) % 11) < 8:
                ch = "-"
            L.put(x, r, ch, fill, opaque=True)
    ridge(L, f, 0, W, edge, style=edgestyle)
    if snow:
        for (px, py) in pts:
            if 0 <= px < W and py < snow:
                x, y = int(px), int(math.floor(py))
                L.put(x, y + 1, ":", edge); L.put(x - 1, y + 1, "'", edge); L.put(x + 1, y + 1, "'", edge)
    return f


def clouds(L, spots, role="d"):
    S = [
        ["   .-~~~-.   ", " .(       )-. ", "(___________) "],
        ["  .--.   ", " (    )-.", "(______) "],
        [" _.-~-._ ", "(_______)"],
    ]
    for (x, y, k) in spots:
        L.sprite(x, y, S[k % len(S)], role)


def birds(L, spots, role="t"):
    for (x, y, k) in spots:
        L.text(x, y, ["v", "^", "-v-", "~v~", "\\v/", ",^."][k % 6], role)


def stars(L, rng, n, y0, y1, x0=0, x1=None, roles="dtd", chars=".....'`,+*"):
    x1 = L.W if x1 is None else x1
    for _ in range(n):
        x, y = int(rng.integers(x0, x1)), int(rng.integers(y0, y1))
        if not L.cover[y, x]:
            L.put(x, y, chars[int(rng.integers(0, len(chars)))], roles[int(rng.integers(0, len(roles)))], opaque=False)


def sparkle(L, x, y, role="t"):
    L.put(x, y, "+", role)
    L.put(x - 1, y, "-", "d"); L.put(x + 1, y, "-", "d")
    L.put(x, y - 1, "'", "d"); L.put(x, y + 1, ".", "d")


def disc_layer(W, H, cx, cy, r, ink, role="t", ramp=" .:-=+*#%", gain=1.1, extra=None, ord_dither=0.0):
    F = Field(W, H)
    d = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    F.paint(d <= r, ink=ink(F, d), role=role)
    if extra:
        extra(F, d)
    return F.ascii(ramp=ramp, gain=gain, dither=ord_dither)


def pine(L, x, base, h, role="t", fill=":", trunk=1, hwmax=99):
    """a layered pine: h rows of tiers ending at row `base`, then a trunk"""
    top = base - h + 1
    L.put(x, top, "^", role)
    for i in range(1, h):
        t, k = (i - 1) // 3, (i - 1) % 3
        hw = min(hwmax, 1 + k + t)
        y = top + i
        for j in range(-hw + 1, hw):
            L.put(x + j, y, fill if abs(j) < hw else " ", role)
        L.put(x - hw, y, "/", role)
        L.put(x + hw, y, "\\", role)
    for k in range(trunk):
        L.put(x, base + 1 + k, "|", role)


def building(L, x, w, top, base, role="t", rng=None, roof="flat", lit="y", pl=0.3, wl=0.12, wrole="f", fillbody=True):
    """a box-drawn building: outline, optional roof, windows on a 2x2 grid"""
    x1 = x + w - 1
    if fillbody:
        for yy in range(top, base + 1):
            for xx in range(x, x1 + 1):
                L.put(xx, yy, " ", opaque=True)
    L.put(x, top, "┌", role); L.put(x1, top, "┐", role)
    L.hline(x + 1, x1 - 1, top, "─", role)
    L.vline(x, top + 1, base, "│", role); L.vline(x1, top + 1, base, "│", role)
    if roof == "spire":
        mx = (x + x1) // 2
        L.put(mx, top, "┬", role)
        for k in range(1, 4):
            L.put(mx, top - k, "│", role)
        L.put(mx, top - 4, "┴" if False else "·", "r")
    elif roof == "step":
        bw = max(3, w - 4)
        bx = x + (w - bw) // 2
        L.put(bx, top, "┌", role); L.put(bx + bw - 1, top, "┐", role)
        L.hline(bx + 1, bx + bw - 2, top - 2, "─", role)
        L.put(bx, top - 2, "┌", role); L.put(bx + bw - 1, top - 2, "┐", role)
        L.vline(bx, top - 1, top - 1, "│", role); L.vline(bx + bw - 1, top - 1, top - 1, "│", role)
        L.put(x + 1, top, "┴", role) if False else None
        for xx in range(x + 1, bx):
            L.put(xx, top, "─", role)
        L.put(bx, top, "┘", role); L.put(bx + bw - 1, top, "└", role)
        for xx in range(bx + 1, bx + bw - 1):
            L.put(xx, top, " ", role, opaque=True)
        L.put(x, top, "┌", role); L.put(x1, top, "┐", role)
    elif roof == "tank":
        mx = (x + x1) // 2
        L.sprite(mx - 2, top - 2, ["┌┬─┬┐", "└┴─┴┘"][0:0] or ["╭───╮", "│   │"], role) if False else None
        L.text(mx - 1, top - 1, "┌─┐", role); L.text(mx - 1, top, "┴┴┴", role)
    if rng is not None:
        for yy in range(top + 1, base, 2):
            for xx in range(x + 1, x1 - 0, 2):
                if xx >= x1:
                    continue
                v = rng.random()
                if v < pl:
                    L.put(xx, yy, "▪", lit)
                elif v < pl + wl:
                    L.put(xx, yy, "·", wrole)


def sun_disc(W, H, cx, cy, r, role="y", ramp=" .:-=+*#", clip_row=None, gain=1.15):
    F = Field(W, H)
    d = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    ink = np.clip(.95 - .5 * (d / r) ** 2, 0, 1)
    m = d <= r
    if clip_row is not None:
        m &= F.V < clip_row * 2
    F.paint(m, ink=ink, role=role)
    return F.ascii(ramp=ramp, gain=gain)


def rays(L, cx, cy, r0, r1, n, role="y", a0=math.pi, a1=2 * math.pi, clip_row=None):
    """radial dashes around a centre (units: cx cols, cy units); chosen by angle"""
    for i in range(n):
        a = a0 + (a1 - a0) * (i + .5) / n
        for rr in np.arange(r0, r1, 1.6):
            x = cx + math.cos(a) * rr
            y = (cy + math.sin(a) * rr) / 2.0
            if clip_row is not None and y >= clip_row:
                continue
            ang = abs(math.degrees(math.atan2(-math.sin(a), math.cos(a)))) % 180
            ch = "-" if (ang < 22 or ang > 158) else "|" if 68 < ang < 112 else ("/" if (math.cos(a) * -math.sin(a)) > 0 else "\\")
            # '.' for the far end of the ray
            L.put(int(round(x)), int(round(y)), ch if rr < r1 - .6 else ".", role, opaque=False)


def sea(L, y0, y1, rng, role="b", glint_x=None, glint_role="y", spread=12):
    W = L.W
    n = max(1, y1 - y0)
    for y in range(y0, y1):
        k = (y - y0) / n
        step = 5 - int(2 * k)
        off = int(rng.integers(0, 4))
        for x in range(-off, W, step + int(rng.integers(0, 3))):
            ln = 2 + int(2 * k) + int(rng.integers(0, 2))
            ch = "~" if rng.random() < .55 else "-"
            for i in range(ln):
                L.put(x + i, y, ch, role if rng.random() < .8 else "d", opaque=False)
        if glint_x is not None:
            w = int(2 + k * spread)
            for x in range(glint_x - w, glint_x + w + 1):
                if rng.random() < .55 - .25 * k and L.ch[y, x] in " ~-" if 0 <= x < W else False:
                    L.put(x, y, "=" if rng.random() < .4 else "-", glint_role)


def sky_gradient(L, y0, y1, role="f", ch=".", dense_bottom=True, p0=12, p1=3, x0=0, x1=None, seed=0):
    """soft dotted gradient: a regular lattice of marks that tightens toward the horizon"""
    x1 = L.W if x1 is None else x1
    n = max(1, y1 - y0)
    for y in range(y0, y1):
        k = (y - y0) / n
        if not dense_bottom:
            k = 1 - k
        per = max(p1, int(round(p0 + (p1 - p0) * k)))
        for x in range(x0, x1):
            if (x + 2 * y + (y % 2) * (per // 2)) % per == 0 and not L.cover[y, x]:
                L.put(x, y, ch, role, opaque=False)


def grass(L, rng, x0, x1, y_of, role="g", chars=",\"'`;", p=.5):
    for x in range(int(x0), int(x1)):
        if rng.random() < p:
            L.put(x, int(y_of(x)) , chars[int(rng.integers(0, len(chars)))], role, opaque=False)


def leafy(F, seed=1, groups=("'.,`", ";:oc~", "&@%#8"), gain=1.0):
    """foliage: character picked from a tone group at random, so the canopy reads as leaves"""
    rng = np.random.default_rng(seed)
    m = np.clip(F.cell_ink() * gain, 0, 1)
    L = Layer(F.W, F.H)
    role = F.cell_role()
    cover = F.cell_cover()
    for y in range(F.H):
        for x in range(F.W):
            if m[y, x] < .06:
                continue
            g = groups[0] if m[y, x] < .38 else groups[1] if m[y, x] < .7 else groups[2]
            L.ch[y, x] = g[int(rng.integers(0, len(g)))]
            L.role[y, x] = role[y, x]
            L.cover[y, x] = True
    L.cover |= cover
    return L


def tree_round(L, x, base, h, w, role="g", seed=1, trunk_role="d", dark="g"):
    """round-crowned tree: crown from blobs, trunk with a fork"""
    F = Field(L.W, L.H)
    rng = np.random.default_rng(seed)
    cy = (base - h * .62) * 2
    n = 7
    for i in range(n):
        ang = rng.uniform(0, 2 * math.pi)
        rr = rng.uniform(.0, .55)
        bx, by = x + math.cos(ang) * w * rr, cy + math.sin(ang) * h * .6 * rr * 2 * .5
        br = rng.uniform(.42, .6) * w
        d = np.sqrt((F.U - bx) ** 2 + ((F.V - by) * 1.0) ** 2)
        k = np.clip(1 - d / br, 0, 1)
        F.paint(d <= br, ink=np.clip(.35 + .7 * (F.V - cy) * -.02 + .3 * k + .25 * (F.U - x) / w * -1, .15, 1), role=role)
    L.over(leafy(F, seed))
    top = int(base - h * .45)
    for y in range(top, base + 1):
        L.put(x, y, "|", trunk_role)
        if y > base - 2:
            L.put(x - 1, y, "/", trunk_role); L.put(x + 1, y, "\\", trunk_role)
    L.put(x - 1, top + 1, "\\", trunk_role); L.put(x + 1, top + 1, "/", trunk_role)


CLOUD_L = ["      .--~~--.      ", "   .-(          )-.  ", " .(                )-.", "(____________________)"]
CLOUD_M = ["    .-~~-.    ", " .-(      )-. ", "(__________)  "]
CLOUD_S = ["  .-~-.  ", " (_____) "]
GULL = ["\\v/", "~v~", ",^.", "_v_"]


def spr(s):
    """sprite from a raw triple-quoted block (first and last newline dropped)"""
    return s.strip("\n").split("\n")


def rock(L, x, y, w, role="d", hi="t"):
    """a small boulder standing on row y"""
    if w <= 3:
        L.text(x, y, "(_)", role); return
    L.text(x, y - 1, "/" + "-" * (w - 2) + "\\", role) if w > 5 else L.text(x, y - 1, "/" + "^" * (w - 2) + "\\", role)
    L.text(x - 1, y, "/" + "_" * w + "\\", role)
    L.put(x + 1, y - 1, ".", hi, opaque=False)


def mesa_pts(rng, W, top_lo, top_hi, base, wmin, wmax, gap=(1, 6), slope=2.0, x0=-6):
    """flat-topped buttes: [(x, y)] with steep sides"""
    pts, x = [], x0
    while x < W + 8:
        w = rng.uniform(wmin, wmax)
        t = rng.uniform(top_lo, top_hi)
        pts += [(x, base + 2), (x + slope, t), (x + w - slope, t), (x + w, base + 2)]
        x += w + rng.uniform(*gap)
    return pts
