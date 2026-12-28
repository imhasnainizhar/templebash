import numpy as np
from kit import *
from build import piece


def temple(W, H, cols=8, steps=3):
    rng = rngs(50)
    L = Layer(W, H)
    s = W / 104.0
    big = H >= 20
    cx = W // 2
    stars(L, rng, int(30 * s * s), 0, int(H * .35), roles="dd", chars="....'`+")
    # sun / moon halo behind the pediment
    hr = max(4, int(H * .26))
    hy = int(H * .2) * 2
    L.over(sun_disc(W, H, cx, hy, hr, "t", ramp=" .:-=+*"))
    rays(L, cx, hy, hr + 2, hr + 4 + 3 * s, 20 if big else 12, "d", 0, 2 * math.pi)
    # mountains behind
    hz = int(H * .66)
    far = [(-5, hz - 2), (W * .1, hz - 6 * H / 30), (W * .24, hz - 3), (W * .72, hz - 3), (W * .88, hz - 7 * H / 30), (W + 5, hz - 2)]
    mountains(L, far, hz + 3, edge="f", fill="f", fade=H * .1, gap=4)
    # temple geometry
    colw = 5
    gapw = 3 if big else 2
    tw = cols * colw + (cols - 1) * gapw + 6
    x0 = cx - tw // 2
    x1 = x0 + tw - 1
    base = int(H * .86)
    nsteps = steps
    sh = max(5, int(H * .3))             # shaft rows
    ent = 2                              # entablature rows
    ped = max(3, int(H * .12))           # pediment rows
    capr = 1
    y_floor = base - nsteps               # top of the stylobate
    y_shaft1 = y_floor - 1
    y_shaft0 = y_shaft1 - sh + 1
    y_cap = y_shaft0 - 1
    y_arch = y_cap - 1
    y_frieze = y_arch - 1
    y_corn = y_frieze - 1
    y_pedbase = y_corn
    y_peak = y_pedbase - ped
    ex0, ex1 = x0 - 1, x1 + 1
    # steps (widest at the bottom)
    for k in range(nsteps):
        y = base - k
        w0, w1 = x0 - 2 - (nsteps - k) * 2 + 2, x1 + 2 + (nsteps - k) * 2 - 2
        L.hline(w0, w1, y, "▁" if False else "─", "t")
        L.put(w0, y, "└", "t"); L.put(w1, y, "┘", "t")
        for yy in range(y - 1, y):
            pass
    # fill below steps with a stone pattern
    # columns
    sx = x0 + 3
    for c in range(cols):
        cxl = sx + c * (colw + gapw)
        for y in range(y_shaft0, y_shaft1 + 1):
            L.text(cxl + 1, y, "│" + ("║" if (y - y_shaft0) % 2 == 0 else "▒") + "│", "t")
        L.text(cxl, y_cap, "┌───┐", "t")
        L.text(cxl, y_shaft1 + 1, "┴─┴─┴" if False else "└┴─┴┘", "t")
        L.text(cxl + 1, y_cap + 0, "", "t")
    # entablature
    L.hline(ex0, ex1, y_arch, "─", "t")
    L.put(ex0, y_arch, "├", "t"); L.put(ex1, y_arch, "┤", "t")
    for x in range(ex0 + 1, ex1):
        L.put(x, y_frieze, "‖" if (x - ex0) % 4 == 2 else "·" if (x - ex0) % 2 == 0 else " ", "d")
    L.put(ex0, y_frieze, "│", "t"); L.put(ex1, y_frieze, "│", "t")
    L.hline(ex0 - 1, ex1 + 1, y_corn, "▀" if False else "━", "t")
    # pediment: a shallow gable drawn as two low ridge lines, opaque so the sun sits behind it
    xa, xb = ex0 - 1, ex1 + 1
    pf = lambda x: y_pedbase + 0.5 - (y_pedbase - y_peak) * (1 - abs(x - cx) / ((xb - xa) / 2.0))
    for x in range(xa, xb + 1):
        top = int(math.ceil(float(pf(x + .5))))
        for y in range(top, y_pedbase + 1):
            L.put(x, y, " ", "f", opaque=True)
    ridge(L, lambda x: pf(x), xa, cx, "t")
    ridge(L, lambda x: pf(x), cx, xb, "t")
    L.put(cx, y_peak, "▲", "t") if False else None
    for y in range(y_peak + 1, y_pedbase):
        for x in range(xa + 4, xb - 3):
            if int(math.ceil(float(pf(x + .5)))) + 1 <= y and (x + y * 2) % 6 == 0:
                L.put(x, y, ".", "f")
    L.text(cx - 1, y_pedbase - max(0, ped // 2 - 0), "(o)", "d")
    L.hline(xa, xb, y_pedbase, "━", "t") if False else None
    # acroteria and braziers
    L.put(ex0 - 1, y_pedbase, "◢", "t") if False else None
    # door in the middle (between the central columns)
    # stairs rise to the doorway
    for k in range(nsteps):
        y = base - k
        L.text(cx - 3 - (nsteps - k), y, "", "t")
    # braziers
    for bx in (x0 - 6 - 2 * nsteps, x1 + 5 + 2 * nsteps):
        if 1 < bx < W - 2:
            L.text(bx - 1, base - 3, ")(", "y")
            L.text(bx - 1, base - 2, "/ \\", "t")
            L.text(bx, base - 1, "|", "t")
            L.text(bx - 1, base, "/_\\", "t")
    # cypress trees
    for (tx, th) in [(x0 - 16 * s, 12), (x0 - 24 * s, 8), (x1 + 16 * s, 12), (x1 + 24 * s, 8)]:
        tx = int(tx)
        if 2 < tx < W - 3:
            pine(L, tx, base - 1, max(5, int(th * H / 30)), "d", fill=":", trunk=1, hwmax=2)
    # ground, path
    for y in range(base + 1, H):
        k = y - base
        for x in range(W):
            if (x + y * 2) % 5 == 0:
                L.put(x, y, ".", "f", opaque=False)
    for y in range(base + 1, H):
        k = y - base
        w = 4 + k * 3
        L.text(cx - w, y, "'" + "." * (w - 1), "d") if False else None
        L.put(cx - w, y, "/", "d"); L.put(cx + w, y, "\\", "d")
        for x in range(cx - w + 1, cx + w):
            L.put(x, y, "░" if (x + y) % 2 == 0 else " ", "f") if False else None
    for (x, y, i) in [(.14, .18, 1), (.2, .12, 0), (.84, .2, 3)]:
        L.text(int(x * W), int(y * H), GULL[i], "d")
    return L


piece("temple-full", "Temple", "neutral", "full", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="temple-large", bg="any")(lambda W, H: temple(W, H, 8, 3))
piece("temple-large", "Temple", "neutral", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="temple-small", bg="any")(lambda W, H: temple(W, H, 6, 3))
piece("temple-small", "Temple", "neutral", "small", "line-drawing",
      ["line-drawing"], bg="any")(lambda W, H: temple(W, H, 4, 2))


def ringed_planet(W, H):
    rng = rngs(60)
    L = Layer(W, H)
    s = W / 72.0
    stars(L, rng, int(70 * s), 0, H, roles="dddt", chars="....'`+*")
    cx, cy, r = W * .46, H, H * .5
    tilt = math.radians(-16)
    ct, st = math.cos(tilt), math.sin(tilt)
    flat = 3.1

    def ring_pts(rho, half):
        t = np.linspace(0, math.pi, 90) if half == "back" else np.linspace(math.pi, 2 * math.pi, 90)
        ex, ey = rho * r * np.cos(t), rho * r / flat * np.sin(t)   # ey<0 is the far side (v grows downward)
        if half == "back":
            ey = -np.abs(ey)
        else:
            ey = np.abs(ey)
        return list(zip(cx + ex * ct - ey * st, cy + ex * st + ey * ct))

    rings = [(1.42, 1.0, "d", .7), (1.52, 1.0, "d", .7), (1.74, .7, "f", .6), (1.9, 1.0, "t", .8), (2.05, 1.0, "t", .7)]
    B = Field(W, H)
    Dd = np.sqrt((B.U - cx) ** 2 + (B.V - cy) ** 2)
    for rho, ink, role, w in rings:
        B.paint(B.stroke(ring_pts(rho, "back"), w) & (Dd > r + .4), ink, role, occ=False)
    L.over(B.braille(dither=False))
    F = Field(W, H)
    d = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    nx = (F.U - cx) / r; ny = (F.V - cy) / r
    nz = np.sqrt(np.clip(1 - nx ** 2 - ny ** 2, 0, 1))
    lit = np.clip(.12 + 1.0 * (nx * -.55 + ny * -.3 + nz * .8), 0, 1)
    band = .8 + .2 * np.sin(ny * 8 + .9 * fbm(F.U * .05, F.V * .2, 5, 3))
    F.paint(d <= r, ink=np.clip(lit * band, 0, 1) * .85, role="t")
    F.paint((d <= r) & (d > r - 1.0), ink=.55, role="d")
    L.over(F.ascii(ramp=" .:-=+*#", gain=1.2, floor=.04))
    Fr = Field(W, H)
    for rho, ink, role, w in rings:
        Fr.paint(Fr.stroke(ring_pts(rho, "front"), w), ink, role, occ=False)
    L.over(Fr.braille(dither=False))
    L.over(moon_like(W, H, int(W * .86), int(H * .6), 3.4, rng))
    for k in range(7):
        L.put(int(W * .1) + k, int(H * .14) + k // 3, "-" if k < 5 else "=", "d" if k < 4 else "t", opaque=False)
    L.put(int(W * .1) + 7, int(H * .14) + 2, "*", "t")
    return L


def moon_like(W, H, cx, cy, r, rng):
    F = Field(W, H)
    d = np.sqrt((F.U - cx) ** 2 + ((F.V - cy * 2 * .5 * 2 / 2) ) ** 2)
    cyv = cy * 2 * .5 * 1.0 * 2 / 2 * 2 / 2
    d = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    nx = (F.U - cx) / r; ny = (F.V - cy) / r
    lit = np.clip(.5 - .45 * nx - .3 * ny, 0, 1)
    F.paint(d <= r, ink=lit, role="t")
    return F.ascii(ramp=" .:-=+*#", gain=1.1)


piece("ringed-planet", "Ringed planet", "neutral", "large", "ascii-shading",
      ["ascii-shading"], fallback="ringed-planet-small", bg="dark")(ringed_planet)
piece("ringed-planet-small", "Ringed planet", "neutral", "small", "ascii-shading",
      ["ascii-shading"], bg="dark")(ringed_planet)


def chip(L, x, y, w, h, label, role="t", pins="both"):
    L.box(x, y, x + w - 1, y + h - 1, "double", role, fill=" ")
    L.put(x + 1, y + 1, "●", "a")
    L.text(x + (w - len(label)) // 2, y + h // 2, label, "d")
    pts = {"l": [], "r": [], "t": [], "b": []}
    for yy in range(y + 1, y + h - 1, 1):
        L.put(x - 1, yy, "═", role) if False else None
    for yy in range(y + 1, y + h - 1):
        if (yy - y) % 2 == 1:
            L.put(x, yy, "╪", role); L.put(x + w - 1, yy, "╪", role)
            pts["l"].append((x - 1, yy)); pts["r"].append((x + w, yy))
    for xx in range(x + 2, x + w - 2):
        if (xx - x) % 2 == 0:
            L.put(xx, y, "╤", role); L.put(xx, y + h - 1, "╧", role)
            pts["t"].append((xx, y - 1)); pts["b"].append((xx, y + h))
    return pts


def trace(L, x0, y0, x1, y1, xm=None, role="d", horizontal_first=True):
    """route a trace: horizontal, vertical at xm, horizontal; rounded corners"""
    xm = (x0 + x1) // 2 if xm is None else xm
    sgn = 1 if x1 >= x0 else -1
    L.hline(min(x0, xm), max(x0, xm), y0, "─", role)
    L.hline(min(xm, x1), max(xm, x1), y1, "─", role)
    if y0 != y1:
        L.vline(xm, min(y0, y1) + 1, max(y0, y1) - 1, "│", role)
        up = y1 < y0
        # corners
        if sgn > 0:
            L.put(xm, y0, "╮" if not up else "╯", role)
            L.put(xm, y1, "╰" if not up else "╭", role)
        else:
            L.put(xm, y0, "╭" if not up else "╰", role)
            L.put(xm, y1, "╯" if not up else "╮", role)
    L.put(x0, y0, "●" if False else "─", role)


def route_v(L, x0, y0, x1, y1, ym, role="d"):
    """down from (x0,y0) to row ym, across to x1, down to (x1,y1); rounded corners"""
    L.vline(x0, y0, ym - 1, "│", role)
    L.vline(x1, ym + 1, y1, "│", role)
    L.hline(min(x0, x1) + 1, max(x0, x1) - 1, ym, "─", role)
    if x1 > x0:
        L.put(x0, ym, "╰", role); L.put(x1, ym, "╮", role)
    elif x1 < x0:
        L.put(x0, ym, "╯", role); L.put(x1, ym, "╭", role)
    else:
        L.put(x0, ym, "│", role)


def circuit(W, H):
    rng = rngs(70)
    L = Layer(W, H)
    s = W / 72.0
    L.box(0, 0, W - 1, H - 1, "round", "d")
    for (x, y) in [(2, 1), (W - 3, 1), (2, H - 2), (W - 3, H - 2)]:
        L.put(x, y, "○", "d")
    L.text(4, 0, " TB-01 rev A ", "t"); L.text(W - 18, H - 1, " templebash ", "d")
    ca = chip(L, 6, 3, 12, 9, "CPU", "t")
    cb = chip(L, 36, 3, 14, 10, "RAM", "t")
    cc = chip(L, 54, 14, 12, 6, "I/O", "t")
    cd = chip(L, 8, 15, 10, 5, "ROM", "t")
    # buses
    for k in range(min(len(ca["r"]), len(cb["l"]))):
        (x0, y0), (x1, y1) = ca["r"][k], cb["l"][k]
        trace(L, x0, y0, x1, y1, xm=21 + k * 2, role="d" if k % 2 else "g")
    for k in range(min(len(cb["b"]), len(cc["t"]))):
        (x0, y0), (x1, y1) = cb["b"][k], cc["t"][k]
        route_v(L, x0, y0, x1, y1, y0 + 2 + k, "d" if k % 2 else "g")
    for k in range(min(3, len(cc["r"]))):
        L.hline(cc["r"][0][0] + 1, W - 3, cc["r"][k][1], "─", "d")
        L.put(W - 2, cc["r"][k][1], "◦", "a")
    for x in range(8, W - 8, 3):
        L.put(x, H - 2, "╥", "y")
    for k in range(min(3, len(cd["t"]), len(ca["b"]))):
        (x0, y0), (x1, y1) = cd["t"][k], ca["b"][k]
        L.vline(x0, y1, y0, "│", "g")
    # passives
    for (x, y) in [(24, 13), (26, 16), (28, 18), (50, 4), (60, 4)]:
        L.text(x, y, "┤├", "t"); L.text(x - 2, y, "──", "d"); L.text(x + 2, y, "──", "d")
    for (x, y) in [(36, 16), (36, 18), (38, 17)]:
        L.text(x, y, "─[▒]─", "t")
    L.text(58, 3, "(", "d") if False else None
    # led, crystal, test points
    L.text(56, 6, "○─►|─○", "y") if False else L.text(56, 6, "──►|──", "d"); L.put(58, 6, "►", "r"); L.put(59, 6, "|", "r")
    L.text(60, 15 + 4, "", "t")
    L.box(24, 7, 30, 9, "round", "t", fill=" "); L.text(25, 8, "XTAL", "d")
    for (x, y) in [(31, 8), (22, 8)]:
        L.put(x, y, "◦", "a")
    for k in range(5):
        L.put(70 - 3 - k * 2 if W > 72 else W - 6 - k * 2, 2, "●", "a")
    return L


def circuit_small(W, H):
    L = Layer(W, H)
    L.box(0, 0, W - 1, H - 1, "round", "d")
    ca = chip(L, 11, 2, 12, 8, "TB", "t")
    for k in range(min(4, len(ca["l"]))):
        x, y = ca["l"][k]
        L.hline(3, x, y, "─", "g" if k % 2 else "d"); L.put(3, y, "○", "a")
    for k in range(min(4, len(ca["r"]))):
        x, y = ca["r"][k]
        trace(L, x, y, W - 4, y + (k - 1), xm=x + 3 + k, role="d" if k % 2 else "g"); L.put(W - 4, y + (k - 1), "○", "a")
    L.text(2, H - 2, "┤├", "t"); L.text(5, H - 2, "──►|──", "r")
    L.put(W - 6, H - 2, "●", "y")
    return L


piece("circuit-board", "Circuit board", "neutral", "large", "line-drawing",
      ["line-drawing"], fallback="circuit-board-small", bg="any")(circuit)
piece("circuit-board-small", "Circuit board", "neutral", "small", "line-drawing",
      ["line-drawing"], bg="any")(circuit_small)


def mountains_neutral(W, H):
    rng = rngs(80)
    L = Layer(W, H)
    s = W / 72.0
    sky_gradient(L, 0, int(H * .5), 'f', '.', p0=15, p1=6)
    L.over(sun_disc(W, H, int(W * .8), int(H * .2) * 2, 4, "t", ramp=" .:-=+*#"))
    for (x, y, a) in [(.12, .1, CLOUD_M), (.5, .06, CLOUD_S), (.62, .2, CLOUD_S)]:
        L.sprite(int(x * W), int(y * H), a, "d")
    base = int(H * .8)
    main = [(-6, base), (W * .1, H * .5), (W * .22, H * .36), (W * .3, H * .22), (W * .35, H * .12), (W * .4, H * .2), (W * .46, H * .3), (W * .58, H * .26), (W * .64, H * .4), (W * .7, H * .52), (W * .8, H * .6), (W + 6, H * .66)]
    far = [(-6, H * .6), (W * .5, H * .5), (W * .66, H * .4), (W * .86, H * .56), (W + 5, H * .5)]
    mountains(L, far, base, edge="f", fill="f", fade=H * .18, gap=4)
    f = mountains(L, main, base, edge="t", fill="d", fade=H * .42, gap=2, strata=0, light="right", lit_dots=True)
    # snow caps: the top rows of each high peak
    for (px, py) in main:
        if py < H * .4:
            for dy in range(0, 3):
                for dx in range(-(3 + dy * 2), 4 + dy * 2):
                    x, y = int(px) + dx, int(py) + 1 + dy
                    if 0 <= x < W and y <= f(x + .5) + 3 and y > f(x + .5) + .2 and rng.random() < .7:
                        L.put(x, y, "^" if (x + y) % 3 else ":", "t")
    # lake with a reflection of the peaks, pines
    for y in range(base + 1, H):
        k = (y - base) / (H - base)
        for x in range(W):
            if rng.random() < .22 - .08 * k:
                L.put(x, y, "~" if rng.random() < .6 else "-", "d" if k > .3 else "f")
    for x in range(int(W * .3), int(W * .46)):
        for y in range(base + 1, min(H, base + 4)):
            if (x + y) % 3 == 0:
                L.put(x, y, "|" if y % 2 else "'", "t")
    for (x, b, h) in [(.04, .82, 9), (.1, .86, 7), (.16, .82, 6), (.9, .84, 8), (.95, .88, 6)]:
        pine(L, int(x * W), int(b * H), max(3, int(h * H / 22)), "d", fill=":", trunk=1)
    for (x, y, i) in [(.5, .4, 1), (.56, .36, 0), (.2, .3, 3)]:
        pass
    return L


piece("mountains", "Mountains", "neutral", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="forest-pine", bg="any")(mountains_neutral)


FONT5 = {
    "T": ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    "E": ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    "M": ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
    "P": ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    "L": ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
    "B": ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
    "A": [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
    "S": [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    "H": ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
}


def pixel_text(word, gap=1):
    cols = []
    rows = [""] * 7
    for i, ch in enumerate(word):
        g = FONT5[ch]
        for r in range(7):
            rows[r] += g[r] + ("." * gap if i < len(word) - 1 else "")
    return rows


def halfblock_text(L, x, y, word, role="t", shadow_role="f", gap=1, shadow=True):
    """seven pixel rows become four text rows: upper and lower half blocks"""
    px = pixel_text(word, gap) + ["." * len(pixel_text(word, gap)[0])]
    w = len(px[0])
    for ty in range(4):
        for tx in range(w):
            top = px[ty * 2][tx] == "#"
            bot = px[ty * 2 + 1][tx] == "#"
            ch = "█" if top and bot else "▀" if top else "▄" if bot else " "
            if ch != " ":
                L.put(x + tx, y + ty, ch, role)
            elif shadow:
                # a soft shadow one cell right/below of a lit pixel
                pass
    return w


def wordmark_frame(W, H):
    L = Layer(W, H)
    L.box(0, 0, W - 1, H - 1, "round", "d")
    L.text(3, 0, " templebash ", "t"); L.text(W - 14, 0, " v0.1 ", "d")
    w = halfblock_text(L, (W - 59) // 2 + 0, 5, "TEMPLEBASH", "t")
    # temple glyph above
    mid = W // 2
    L.text(mid - 6, 1, "    ▲▲▲     ", "d") if False else None
    L.sprite(mid - 7, 1, spr(r"""
   _.-^-._
  /_______\
  |▒ ▒ ▒ ▒|
  `-------'
"""), "d")
    L.hline(6, W - 7, 10, "─", "f")
    L.text(mid - 21, 11, "a terminal that is drawn in plain text", "d")
    L.text(mid - 14, 13, "[ new ]  [ open ]  [ settings ]", "a")
    L.hline(6, W - 7, 15, "┈", "f")
    L.text(6, 16, "bash", "g"); L.text(11, 16, "·", "f"); L.text(13, 16, "offline", "d"); L.text(W - 19, 16, "ctrl+, settings", "d")
    return L


piece("templebash-wordmark-panel", "Wordmark panel", "neutral", "large", "block-shading",
      ["block-shading", "line-drawing"], fallback="templebash-mark", bg="any", dims=(64, 18))(wordmark_frame)


FONT3 = {
    "T": ["###", ".#.", ".#.", ".#.", ".#."], "E": ["###", "#..", "##.", "#..", "###"],
    "M": ["#.#", "###", "###", "#.#", "#.#"], "P": ["##.", "#.#", "##.", "#..", "#.."],
    "L": ["#..", "#..", "#..", "#..", "###"], "B": ["##.", "#.#", "##.", "#.#", "##."],
    "A": [".#.", "#.#", "###", "#.#", "#.#"], "S": [".##", "#..", ".#.", "..#", "##."],
    "H": ["#.#", "#.#", "###", "#.#", "#.#"],
}


def mini_text(L, x, y, word, role):
    px = ["", "", "", "", "", ""]
    for i, ch in enumerate(word):
        g = FONT3[ch] + ["..."]
        for r in range(6):
            px[r] += g[r] + ("." if i < len(word) - 1 else "")
    for ty in range(3):
        for tx in range(len(px[0])):
            top, bot = px[ty * 2][tx] == "#", px[ty * 2 + 1][tx] == "#"
            ch = "█" if top and bot else "▀" if top else "▄" if bot else " "
            if ch != " ":
                L.put(x + tx, y + ty, ch, role)
    return len(px[0])


def mark_small(W, H):
    L = Layer(W, H)
    L.box(0, 0, W - 1, H - 1, "round", "d")
    w1 = 6 * 4 - 1
    w2 = 4 * 4 - 1
    mini_text(L, (W - w1) // 2, 2, "TEMPLE", "t")
    mini_text(L, (W - w2) // 2, 6, "BASH", "a")
    L.text(W // 2 - 7, H - 3, "┈┈┈┈ ▲ ┈┈┈┈", "f") if False else L.text(3, H - 3, "·" * (W - 6), "f")
    L.text(W // 2 - 8, H - 2, "plain text, drawn", "d")
    return L


piece("templebash-mark", "Wordmark badge", "neutral", "small", "line-drawing",
      ["line-drawing"], bg="any", dims=(34, 12))(mark_small)


def banner_shadow(W, H):
    """TEMPLE / BASH in big pixels: two columns wide per pixel, drawn with shade characters"""
    L = Layer(W, H)
    rng = rngs(5)
    stars(L, rng, 18, 0, H, roles="dd", chars="....'`+")
    def big(word, x, y, role="t"):
        px = pixel_text(word, 1)
        for r, row in enumerate(px):
            for c, v in enumerate(row):
                if v == "#":
                    # face and a one-cell shadow to the right and below
                    L.text(x + c * 2, y + r, "▒▒", role)
                    if c + 1 >= len(row) or row[c + 1] != "#":
                        L.text(x + c * 2 + 2, y + r, "░", "f") if True else None
        # bottom shadow
        for r, row in enumerate(px):
            for c, v in enumerate(row):
                if v == "#" and (r + 1 >= len(px) or px[r + 1][c] != "#"):
                    if not L.cover[y + r + 1, x + c * 2 + 1] if y + r + 1 < H else False:
                        L.text(x + c * 2 + 1, y + r + 1, "░░", "f")
        return len(px[0]) * 2
    w1 = len(pixel_text("TEMPLE", 1)[0]) * 2
    w2 = len(pixel_text("BASH", 1)[0]) * 2
    big("TEMPLE", (W - w1) // 2 - 3, 3, "t")
    big("BASH", (W - w2) // 2 + 3, 13, "a")
    # horizon frieze: a row of little temples and cypresses
    y = H - 4
    x = 3
    while x < W - 12:
        L.sprite(x, y, spr(r"""
 _.-^-._
 |▒|▒|▒|
"""), "d")
        x += 9
        if x < W - 6:
            pine(L, x + 1, y + 1, 3, "f", fill=":", trunk=0, hwmax=1) if False else None
    L.hline(0, W - 1, H - 2, "▁", "f") if False else None
    L.text(W // 2 - 20, H - 1, "plain text. drawn by hand. no pictures.", "d")
    return L


piece("templebash-wordmark-banner", "Wordmark banner", "neutral", "full", "block-shading",
      ["block-shading", "line-drawing"], fallback="templebash-wordmark-panel", bg="any")(banner_shadow)


def bez(p0, p1, p2, p3, n=30):
    t = np.linspace(0, 1, n)[:, None]
    P = [np.array(p) for p in (p0, p1, p2, p3)]
    return [tuple(q) for q in ((1 - t) ** 3 * P[0] + 3 * (1 - t) ** 2 * t * P[1] + 3 * (1 - t) * t * t * P[2] + t ** 3 * P[3])]


def ocean_wave(W, H):
    """a big curling wave: back swell, the curl, foam, and rows of fine sea in front"""
    rng = rngs(90)
    L = Layer(W, H)
    VH = 2 * H
    u = lambda x: x * W / 72.0
    v = lambda y: y * VH / 44.0
    F = Field(W, H)
    # crest path: swell on the left rises into the curl at the right
    crest = (bez((u(0), v(30)), (u(14), v(28)), (u(26), v(20)), (u(36), v(11))) +
             bez((u(36), v(11)), (u(42), v(6)), (u(52), v(5)), (u(58), v(10)))[1:] +
             bez((u(58), v(10)), (u(63), v(14)), (u(62), v(22)), (u(55), v(24)))[1:])
    lip = crest[-1]
    # inner face of the curl, hollow underneath
    hollow = bez((u(55), v(24)), (u(50), v(20)), (u(44), v(21)), (u(42), v(28))) + bez((u(42), v(28)), (u(40), v(34)), (u(34), v(40)), (u(24), v(44)))[1:]
    body = crest + hollow + [(u(0), v(44))]
    F.paint(F.poly(body), .5, "c")
    # layered contour lines follow the back of the wave
    for k in range(1, 7):
        sh = k * v(2.6)
        pts = [(x, y + sh) for (x, y) in crest[:70]]
        F.paint(F.stroke(pts, .5) & F.poly(body), .9 - .08 * k, "c" if k % 2 else "d")
    F.paint(F.stroke(crest, 1.3), 1.0, "t")
    F.paint(F.stroke(hollow, 1.0), 1.0, "t")
    # shade the hollow
    hh = F.poly(crest[-25:] + hollow)
    F.paint(hh, .78, "d", mode="over") if False else None
    # foam: dots shed from the lip
    for _ in range(int(W * H * .12)):
        t = rng.random()
        i = int(t * (len(crest) - 1))
        x, y = crest[i]
        x += rng.normal(0, 2.2); y += rng.normal(1.5, 2.4) * (1 if t > .5 else .5)
        F.paint(F.disc(x, y, rng.uniform(.25, .55)), 1.0, "t")
    # fine sea in front
    for k in range(7):
        y0 = v(30 + k * 2.1)
        xs = np.linspace(0, W, W * 3)
        ys = y0 + 1.1 * np.sin(xs * (.35 + .04 * k) + k * 2.0)
        F.paint(F.stroke(list(zip(xs, ys)), .45) & (F.U > u(25)) & ~F.poly(body), .55 + .06 * k, "c" if k % 2 else "d")
    L.over(F.braille(dither=False))
    stars(L, rng, 14, 0, int(H * .3), roles="dd", chars="..'`")
    return L


piece("ocean-wave", "Ocean wave", "neutral", "large", "braille",
      ["braille"], fallback="forest-pine", bg="dark")(ocean_wave)
