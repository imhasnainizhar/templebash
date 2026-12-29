"""templebash text-art toolkit: draw with shapes on a sub-cell field, convert to characters.

Coordinates: u = cell columns, v = "square units" (one text row = 2 units, a cell is 1 x 2).
A Field holds ink (0..1) and a role per sub-pixel (4 x 8 per cell, so 1 unit = 4 px both ways).
Converters turn a Field into a Layer of characters; layers are stacked with Canvas.over().
"""
import json
import math
import numpy as np
from PIL import Image, ImageDraw

ROLES = "tdfargybmc"  # text dim faint accent red green yellow blue magenta cyan; '.' = empty cell
RID = {c: i for i, c in enumerate(ROLES)}
SX, SY = 4, 8


# ---------- noise ----------
def _h(ix, iy, seed):
    n = (ix * 374761393 + iy * 668265263 + seed * 1442695041) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    n ^= n >> 16
    return (n & 0xFFFF) / 65535.0


def vnoise(x, y=0.0, seed=0):
    x = np.asarray(x, float)
    y = np.asarray(y, float) + np.zeros_like(x)
    x0 = np.floor(x).astype(np.int64)
    y0 = np.floor(y).astype(np.int64)
    fx, fy = x - x0, y - y0
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a, b = _h(x0, y0, seed), _h(x0 + 1, y0, seed)
    c, d = _h(x0, y0 + 1, seed), _h(x0 + 1, y0 + 1, seed)
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


def fbm(x, y=0.0, seed=0, octaves=4, gain=0.5):
    tot, amp, f, norm = 0.0, 1.0, 1.0, 0.0
    for o in range(octaves):
        tot = tot + amp * vnoise(np.asarray(x) * f, np.asarray(y) * f, seed + o * 17)
        norm += amp
        amp *= gain
        f *= 2.0
    return tot / norm


def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# ---------- layers ----------
class Layer:
    def __init__(self, W, H):
        self.W, self.H = W, H
        self.ch = np.full((H, W), " ", dtype="<U1")
        self.role = np.full((H, W), ".", dtype="<U1")
        self.cover = np.zeros((H, W), bool)

    def put(self, x, y, ch, role="t", opaque=True):
        x, y = int(x), int(y)
        if 0 <= x < self.W and 0 <= y < self.H:
            if ch == " ":
                if opaque:
                    self.ch[y, x], self.role[y, x], self.cover[y, x] = " ", ".", True
                return
            self.ch[y, x], self.role[y, x], self.cover[y, x] = ch, role, True

    def text(self, x, y, s, role="t", transparent=" "):
        for i, c in enumerate(s):
            if c != transparent:
                self.put(x + i, y, c, role)

    def sprite(self, x, y, rows, role="t", roles=None, opaque_space=False):
        """Stamp rows of text. ' ' is transparent unless opaque_space. roles: optional rows of role chars."""
        for j, row in enumerate(rows):
            for i, c in enumerate(row):
                if c == " " and not opaque_space:
                    continue
                r = role
                if roles is not None and i < len(roles[j]) and roles[j][i] not in " .":
                    r = roles[j][i]
                self.put(x + i, y + j, c, r)

    def hline(self, x0, x1, y, ch="─", role="t"):
        for x in range(int(x0), int(x1) + 1):
            self.put(x, y, ch, role)

    def vline(self, x, y0, y1, ch="│", role="t"):
        for y in range(int(y0), int(y1) + 1):
            self.put(x, y, ch, role)

    def box(self, x0, y0, x1, y1, style="light", role="t", fill=None, frole=None):
        s = {"light": "┌┐└┘─│", "round": "╭╮╰╯─│", "double": "╔╗╚╝═║", "heavy": "┏┓┗┛━┃"}[style]
        if fill:
            for y in range(y0 + 1, y1):
                for x in range(x0 + 1, x1):
                    self.put(x, y, fill, frole or role)
        self.hline(x0 + 1, x1 - 1, y0, s[4], role)
        self.hline(x0 + 1, x1 - 1, y1, s[4], role)
        self.vline(x0, y0 + 1, y1 - 1, s[5], role)
        self.vline(x1, y0 + 1, y1 - 1, s[5], role)
        for (x, y, c) in ((x0, y0, s[0]), (x1, y0, s[1]), (x0, y1, s[2]), (x1, y1, s[3])):
            self.put(x, y, c, role)

    def clear(self, x0, y0, x1, y1):
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                self.put(x, y, " ", opaque=True)

    def over(self, other, ox=0, oy=0):
        """Stack another layer on top; its covered cells replace ours."""
        H, W = other.H, other.W
        ys, xs = np.nonzero(other.cover)
        for y, x in zip(ys, xs):
            X, Y = x + ox, y + oy
            if 0 <= X < self.W and 0 <= Y < self.H:
                self.ch[Y, X], self.role[Y, X], self.cover[Y, X] = other.ch[y, x], other.role[y, x], True
        return self

    def lines(self):
        return ["".join(r) for r in self.ch], ["".join(r) for r in self.role]


# ---------- field ----------
class Field:
    def __init__(self, W, H):
        self.W, self.H = W, H
        self.h, self.w = H * SY, W * SX
        self.ink = np.zeros((self.h, self.w), np.float32)
        self.role = np.zeros((self.h, self.w), np.int8)
        self.occ = np.zeros((self.h, self.w), bool)
        ys, xs = np.mgrid[0:self.h, 0:self.w]
        self.U = ((xs + 0.5) / SX).astype(np.float32)
        self.V = ((ys + 0.5) / SY * 2).astype(np.float32)
        self.VH = 2 * H  # height in units

    # masks
    def disc(self, cx, cy, r):
        return (self.U - cx) ** 2 + (self.V - cy) ** 2 <= r * r

    def ellipse(self, cx, cy, rx, ry):
        return ((self.U - cx) / rx) ** 2 + ((self.V - cy) / ry) ** 2 <= 1

    def rect(self, x0, y0, x1, y1):
        return (self.U >= x0) & (self.U < x1) & (self.V >= y0) & (self.V < y1)

    def below(self, fn):
        """pixels under the curve v = fn(u)"""
        return self.V >= fn(self.U)

    def _img(self):
        return Image.new("L", (self.w, self.h), 0)

    def poly(self, pts):
        im = self._img()
        ImageDraw.Draw(im).polygon([(u * SX, v * SX) for u, v in pts], fill=255)
        return np.asarray(im) > 127

    def stroke(self, pts, width=0.8, closed=False):
        im = self._img()
        d = ImageDraw.Draw(im)
        P = [(u * SX, v * SX) for u, v in pts]
        if closed:
            P = P + [P[0]]
        d.line(P, fill=255, width=max(1, int(round(width * SX))), joint="curve")
        return np.asarray(im) > 127

    def curve(self, fn, width=0.8, u0=0, u1=None, n=None):
        u1 = self.W if u1 is None else u1
        us = np.linspace(u0, u1, n or int((u1 - u0) * 3) + 2)
        return self.stroke(list(zip(us, fn(us))), width)

    def dot(self, dx, dy, ink=1.0, role="t"):
        """paint one braille-grid dot (dx 0..2W-1, dy 0..4H-1)"""
        if 0 <= dx < 2 * self.W and 0 <= dy < 4 * self.H:
            self.ink[dy * 2:dy * 2 + 2, dx * 2:dx * 2 + 2] = ink
            self.role[dy * 2:dy * 2 + 2, dx * 2:dx * 2 + 2] = RID[role]

    # painting
    def paint(self, mask, ink=1.0, role="t", occ=True, mode="over"):
        m = np.asarray(mask)
        rid = RID[role]
        if m.dtype == bool:
            sel = m
            val = ink if np.isscalar(ink) else np.asarray(ink, np.float32)
            if mode == "over":
                self.ink = np.where(sel, val, self.ink)
                self.role = np.where(sel, rid, self.role).astype(np.int8)
                if occ:
                    self.occ |= sel
                else:
                    self.occ &= ~sel
            elif mode == "max":
                new = np.where(sel, val, 0)
                up = new > self.ink
                self.ink = np.where(up, new, self.ink)
                self.role = np.where(up, rid, self.role).astype(np.int8)
                if occ:
                    self.occ |= up
            elif mode == "mul":
                self.ink = np.where(sel, self.ink * val, self.ink)
            elif mode == "sub":
                self.ink = np.where(sel, np.clip(self.ink - val, 0, 1), self.ink)
            elif mode == "add":
                self.ink = np.where(sel, np.clip(self.ink + val, 0, 1), self.ink)
                self.role = np.where(sel & (self.ink > 0), rid, self.role).astype(np.int8)
        else:  # float coverage: blend ink
            mm = np.clip(m, 0, 1).astype(np.float32)
            v = ink if np.isscalar(ink) else np.asarray(ink, np.float32)
            self.ink = (self.ink * (1 - mm) + v * mm).astype(np.float32)
            hit = mm >= 0.5
            self.role = np.where(hit, rid, self.role).astype(np.int8)
            if occ:
                self.occ |= hit

    def erase(self, mask):
        self.ink = np.where(mask, 0, self.ink)
        self.occ &= ~mask

    # cell reductions
    def _cells(self, a):
        return a.reshape(self.H, SY, self.W, SX)

    def cell_ink(self):
        return self._cells(self.ink).mean((1, 3))

    def cell_role(self):
        best = np.zeros((self.H, self.W), np.float32) - 1
        out = np.zeros((self.H, self.W), np.int8)
        for r in range(len(ROLES)):
            s = self._cells(np.where(self.role == r, self.ink, 0)).sum((1, 3))
            up = s > best
            best = np.where(up, s, best)
            out = np.where(up, r, out)
        return np.array(list(ROLES))[out]

    def cell_cover(self):
        return self._cells(self.occ.astype(np.float32)).mean((1, 3)) >= 0.5

    # converters
    def ascii(self, ramp=" .:-=+*#%", gain=1.0, gamma=1.0, dither=0.0, floor=0.05, seed=3):
        m = np.clip(self.cell_ink() * gain, 0, 1) ** gamma
        if dither:
            ys, xs = np.mgrid[0:self.H, 0:self.W]
            m = np.clip(m + (_h(xs, ys, seed) - 0.5) * dither, 0, 1)
        idx = np.round(m * (len(ramp) - 1)).astype(int)
        idx = np.where(self.cell_ink() * gain < floor, 0, np.maximum(idx, 1))
        chars = np.array(list(ramp))[idx]
        return self._layer(chars)

    def braille(self, gain=1.0, dither=True, thresh=0.5):
        dots = self.ink.reshape(self.H * 4, 2, self.W * 2, 2).mean((1, 3)) * gain  # (4H, 2W)
        hh, ww = dots.shape
        ys, xs = np.mgrid[0:hh, 0:ww]
        T = _bayer(8)[ys % 8, xs % 8] * 0.9 + 0.05 if dither else thresh
        on = dots > T
        bits = np.zeros((self.H, self.W), np.int32)
        for (dx, dy, b) in ((0, 0, 1), (0, 1, 2), (0, 2, 4), (1, 0, 8), (1, 1, 16), (1, 2, 32), (0, 3, 64), (1, 3, 128)):
            bits |= on[dy::4, dx::2].astype(np.int32) * b
        chars = np.array([chr(0x2800 + int(b)) if b else " " for b in bits.ravel()]).reshape(bits.shape)
        return self._layer(chars)

    def quad(self, thresh=0.5, dither=0.0, seed=5):
        q = self.ink.reshape(self.H, 2, 4, self.W, 2, 2).mean((2, 5))  # (H,2,W,2)
        if dither:
            ys, xs = np.mgrid[0:self.H * 2, 0:self.W * 2]
            nz = (_h(xs, ys, seed) - 0.5) * dither
            q = q + nz.reshape(self.H, 2, self.W, 2)
        on = q > thresh
        idx = on[:, 0, :, 0] * 1 + on[:, 0, :, 1] * 2 + on[:, 1, :, 0] * 4 + on[:, 1, :, 1] * 8
        tab = np.array(list(" ▘▝▀▖▌▞▛▗▚▐▜▄▙▟▓"))
        return self._layer(tab[idx], force=idx > 0)

    def blocks(self, shades="░▒▓", edge=0.5, inner=0.18):
        """shade characters inside shapes, quadrant characters on edges"""
        q = self.ink.reshape(self.H, 2, 4, self.W, 2, 2).mean((2, 5))
        on = q > edge
        idx = on[:, 0, :, 0] * 1 + on[:, 0, :, 1] * 2 + on[:, 1, :, 0] * 4 + on[:, 1, :, 1] * 8
        tab = np.array(list(" ▘▝▀▖▌▞▛▗▚▐▜▄▙▟▓"))
        out = tab[idx]
        mean = q.mean((1, 3))
        interior = (q.min((1, 3)) > inner)
        si = np.clip((mean * len(shades)).astype(int), 0, len(shades) - 1)
        sh = np.array(list(shades))[si]
        out = np.where(interior, sh, out)
        return self._layer(out, force=(idx > 0) | interior)

    def _layer(self, chars, force=None):
        L = Layer(self.W, self.H)
        has = chars != " "
        L.ch = np.where(has, chars, " ")
        L.role = np.where(has, self.cell_role(), ".")
        L.cover = self.cell_cover() | has
        return L


def _bayer(n):
    m = np.array([[0]])
    while m.shape[0] < n:
        m = np.block([[4 * m, 4 * m + 2], [4 * m + 3, 4 * m + 1]])
    return (m + 0.5) / (n * n)


# ---------- ridge lines (ascii) ----------
def ridge(L, fn, x0, x1, role="t", steep="/\\", style="ascii"):
    """draw the curve y = fn(x) (in rows, y grows downward) as characters, one column at a time"""
    flat = {"ascii": ("¯", "-", "_"), "box": ("▔", "─", "▁")}[style]
    for x in range(int(x0), int(x1)):
        a, b = float(fn(x)), float(fn(x + 1))
        lo, hi = min(a, b), max(a, b)
        d = b - a
        if hi - lo <= 0.55:
            m = (a + b) / 2
            row = int(math.floor(m))
            fr = m - row
            L.put(x, row, flat[0] if fr < 0.3 else flat[1] if fr < 0.7 else flat[2], role)
        else:
            r0, r1 = int(math.floor(lo)), int(math.floor(hi - 1e-6))
            for r in range(r0, r1 + 1):
                if hi - lo > 2.4:
                    ch = "|"
                else:
                    ch = steep[0] if d < 0 else steep[1]
                L.put(x, r, ch, role)


# ---------- piece output ----------
SIZES = {"small": (36, 12), "large": (80, 24), "full": (110, 32)}


def write_piece(path, pid, name, theme, size, technique, techniques, layer, fallback=None, bg="any", note=""):
    lines, roles = layer.lines()
    # trim trailing control; keep exact width
    d = {
        "id": pid, "name": name, "theme": theme, "size": size, "technique": technique,
        "techniques": techniques, "bg": bg, "columns": layer.W, "rows": layer.H,
        "fallback": fallback, "note": note, "lines": lines, "roles": roles,
    }
    with open(path, "w", encoding="utf-8") as f:
        f.write("{\n")
        keys = [k for k in d if k not in ("lines", "roles")]
        for k in keys:
            f.write(f' "{k}": {json.dumps(d[k], ensure_ascii=False)},\n')
        for k in ("lines", "roles"):
            f.write(f' "{k}": [\n')
            f.write(",\n".join("  " + json.dumps(s, ensure_ascii=False) for s in d[k]))
            f.write("\n ]" + ("," if k == "lines" else "") + "\n")
        f.write("}\n")
