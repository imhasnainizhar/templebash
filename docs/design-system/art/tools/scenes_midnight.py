import numpy as np
from kit import *
from build import piece


def moon_orb(W, H, cx, cy, r, glow=True, ramp=" .:-=+*#"):
    def ink(F, d):
        nx = (F.U - cx) / r; ny = (F.V - cy) / r
        nz = np.sqrt(np.clip(1 - nx ** 2 - ny ** 2, 0, 1))
        lit = np.clip(0.15 + 1.0 * (nx * -0.3 + ny * -0.3 + nz * 0.85), 0, 1)
        for (mx, my, mr) in [(-.3, -.25, .3), (.25, .15, .38), (-.1, .45, .2), (.45, -.35, .18)]:
            dd = np.sqrt((nx - mx) ** 2 + (ny - my) ** 2)
            lit = lit * (1 - .38 * smooth(mr, mr * .6, dd))
        return lit

    def gl(F, d):
        if glow:
            g = np.clip(1 - (d - r) / (r * .55), 0, 1) * .22
            F.paint((d > r) & (d < r * 1.6), ink=g, role='f', occ=False)
    return disc_layer(W, H, cx, cy, r, ink, extra=gl, ramp=ramp)


def lake(L, y0, y1, rng, cx=None, role="d", moon_role="t"):
    """ripples; a broken column of marks under cx"""
    W = L.W
    for y in range(y0, y1):
        k = (y - y0) / max(1, y1 - y0 - 1)
        for x in range(W):
            v = rng.random()
            if v < 0.16 - 0.06 * k:
                L.put(x, y, "~" if v < .08 else "-", role if k > .3 else "f", opaque=False)
        if cx is not None:
            for x in range(int(cx - 3 - 3 * k), int(cx + 4 + 3 * k)):
                if rng.random() < 0.55 - 0.2 * k:
                    L.put(x, y, "=" if k < .5 else "-", moon_role)


def moon_mountains(W, H):
    rng = rngs(5)
    L = Layer(W, H)
    s = W / 104.0
    stars(L, rng, int(70 * s * s), 0, int(H * .65))
    for (x, y, c) in [(.13, .1, '+'), (.3, .23, '*'), (.08, .35, '+'), (.85, .17, '*'), (.43, .13, '+'), (.93, .43, '*')]:
        sparkle(L, int(x * W), int(y * H)) if c == '+' else L.put(int(x * W), int(y * H), '*', 't')
    cx, cy, r = int(W * .66), int(H * .46), max(4, int(H * .4))
    L.over(moon_orb(W, H, cx, cy, r))
    hb = int(H * .86)
    f1 = jag(rng, W, H * .40, H * .66, (12 * s, 22 * s)); f2 = jag(rng, W, H * .50, H * .74, (10 * s, 18 * s)); f3 = jag(rng, W, H * .62, H * .82, (9 * s, 15 * s))
    mountains(L, f1, hb, edge='f', fill='f', fade=H * .2, gap=4)
    mountains(L, f2, hb, edge='d', fill='d', fade=H * .22, gap=3)
    mountains(L, f3, hb, edge='t', fill='t', fade=H * .2, gap=2, lit_dots=True)
    lake(L, hb + 1, H, rng, cx=cx)
    if H >= 20:
        for (x, b, h) in [(.07, .95, 7), (.14, .96, 5), (.2, .94, 8)]:
            pine(L, int(x * W), int(b * H), max(3, int(h * H / 30)), 't', trunk=1)
    return L


piece("midnight-moon-mountains", "Moon over mountains", "midnight", "full", "ascii-shading",
      ["ascii-shading", "line-drawing"], fallback="midnight-moon-mountains-large")(moon_mountains)
piece("midnight-moon-mountains-large", "Moon over mountains", "midnight", "large", "ascii-shading",
      ["ascii-shading", "line-drawing"], fallback="midnight-crescent")(moon_mountains)


def night_city(W, H):
    rng = rngs(21)
    L = Layer(W, H)
    s = W / 104.0
    big = W > 60
    stars(L, rng, int(45 * s * s), 0, int(H * .5))
    cx, cy, r = int(W * .76), int(H * .27), max(4, int(H * .22))
    L.over(moon_orb(W, H, cx, cy, r, ramp=" .:-=+*"))
    base = int(H * .80)
    # back row, lines only
    x = 0
    while x < W:
        w = int(rng.integers(7, 13) * (s if big else .8)) | 1
        top = int(rng.integers(int(H * .3), int(H * .55)))
        w = max(5, w)
        building(L, x, w, top, base, "f", rng, "flat", pl=.05, wl=.05)
        x += w + int(rng.integers(0, 2))
    # front row
    x = int(rng.integers(0, 3))
    roofs = ["flat", "spire", "step", "flat", "tank", "spire"]
    k = 0
    while x < W:
        w = int(rng.integers(8, 15) * (s if big else .8)) | 1
        w = max(6, w)
        top = int(rng.integers(int(H * .42), int(H * .66)))
        building(L, x, w, top, base, "d", rng, roofs[k % len(roofs)], pl=.3, wl=.1)
        x += w + int(rng.integers(0, 3))
        k += 1
    # river with reflections
    for y in range(base + 1, H):
        d = y - base
        for xx in range(W):
            above = L.ch[base - 2, xx]
            v = rng.random()
            if above == "▪" or (L.ch[base - 4, xx] == "▪"):
                pass
            if v < .5 - .08 * d and L.role[base - 1 - (d % 3), xx] != ".":
                src = L.ch[max(0, base - 1 - 2 * d), xx]
                if src == "▪":
                    L.put(xx, y, "¦", "y", opaque=False)
                elif v < .18:
                    L.put(xx, y, "│" if d == 1 else ":", "f", opaque=False)
            elif v < .14:
                L.put(xx, y, "~" if v < .07 else "-", "f", opaque=False)
    # a suspension bridge over the river
    deck = base + 1
    tx = [int(W * .42), int(W * .8)]
    for x in range(int(W * .3), W):
        L.put(x, deck, "═", "d")
    for t in tx:
        for y in range(deck - 7, deck):
            L.put(t, y, "║", "t"); L.put(t + 1, y, "║", "t")
        L.text(t, deck - 8, "╦╦", "t")
    cab = lambda x, a, b: deck - 1 - 6 * (1 - ((x - (a + b) / 2) / ((b - a) / 2)) ** 2)
    ridge(L, lambda x: cab(x, tx[0], tx[1]), tx[0] + 2, tx[1], "d")
    ridge(L, lambda x: deck - 1 - 6 * (1 - ((x - tx[0] + (tx[0] - W * .3)) / ((tx[0] - W * .3))) ** 2) if False else deck - 1 - (tx[0] - x) * .5, int(W * .3), tx[0], "d")
    for x in range(tx[0] + 3, tx[1], 4):
        yy = int(cab(x, tx[0], tx[1])) + 1
        for y in range(yy, deck):
            L.put(x, y, "¦", "f", opaque=False)
    # moon path on the water
    for y in range(base + 1, H):
        d = y - base
        for xx in range(cx - 2 - d, cx + 3 + d):
            if rng.random() < .5:
                L.put(xx, y, "=" if d < 3 else "-", "t", opaque=False)
    return L


piece("midnight-night-city", "Night city", "midnight", "full", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="midnight-night-city-large")(night_city)
piece("midnight-night-city-large", "Night city", "midnight", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="midnight-crescent")(night_city)


def starfield(F, rng, n, y1, role="t"):
    for _ in range(n):
        F.dot(int(rng.integers(0, 2 * F.W)), int(rng.integers(0, int(4 * F.H * y1))), 1.0, "d" if rng.random() < .6 else role)


def milky_way(W, H, rng, role="d"):
    F = Field(W, H)
    a = np.array([0, H * 2 * .75]); b = np.array([W, H * 2 * .1])
    d = b - a; d = d / np.hypot(*d)
    rel_x, rel_y = F.U - a[0], F.V - a[1]
    dist = np.abs(rel_x * d[1] - rel_y * d[0])
    along = rel_x * d[0] + rel_y * d[1]
    band = np.exp(-(dist / (H * .22)) ** 2) * (0.5 + 0.5 * fbm(F.U * .12, F.V * .12, 3, 4))
    F.paint(band > 0.2, ink=np.clip(band * .5, 0, 1), role=role, occ=False)
    return F.braille()


def observatory(W, H):
    rng = rngs(8)
    L = Layer(W, H)
    s = W / 72.0
    L.over(milky_way(W, H, rng))
    F = Field(W, H)
    starfield(F, rng, int(W * H * .07), .8)
    L.over(F.braille(dither=False))
    for (x, y) in [(.12, .12), (.42, .08), (.88, .2), (.28, .3)]:
        sparkle(L, int(x * W), int(y * H), "t")
    for (x, y) in [(.2, .06), (.6, .16), (.93, .09), (.05, .35)]:
        L.put(int(x * W), int(y * H), "*", "t")
    # hill
    hb = H - 1
    hill = [(-4, H * .84), (W * .25, H * .78), (W * .5, H * .8), (W * .78, H * .74), (W + 4, H * .82)]
    f = crest(hill)
    for x in range(W):
        yc = float(f(x + .5))
        for r in range(int(yc) + 1, H):
            L.put(x, r, " ", "f", opaque=True)
            if r - yc < 2.6 and (x + r) % 3 == 0:
                L.put(x, r, "." if r - yc > 1.2 else ":", "d")
    ridge(L, f, 0, W, "t")
    # building
    bw = int(26 * s) | 1
    bx = int(W * .5) - bw // 2
    bb = int(H * .79)
    bt = bb - int(5 * H / 22)
    L.box(bx, bt, bx + bw - 1, bb, "light", "t", fill=" ")
    for xx in range(bx + 3, bx + bw - 3, 5):
        L.text(xx, bt + 2, "┌─┐", "d"); L.text(xx, bt + 3, "│▪│", "y"); L.text(xx, bt + 4, "└─┘", "d")
    mx = bx + bw // 2
    L.text(mx - 2, bb - 2, "┌──┐", "t"); L.text(mx - 2, bb - 1, "│▪▪│", "y")
    for k in range(bb - 3, bb + 1):
        pass
    # dome (braille arcs) over the building
    D = Field(W, H)
    rx = bw / 2 - 1.5
    cyv = bt * 2 + .5
    ry = rx * .95
    t = np.linspace(np.pi, 2 * np.pi, 160)
    inside = ((D.U - mx) / rx) ** 2 + ((D.V - cyv) / ry) ** 2 <= 1
    D.paint(inside & (D.V <= cyv), ink=np.clip(.12 + .28 * (mx - D.U) / rx * -1 * -1, 0, .4), role="f")
    D.paint(D.stroke(list(zip(mx + rx * np.cos(t), cyv + ry * np.sin(t))), 1.0), 1.0, "t")
    for sa in (-.88, -.5, .5, .88):  # ribs: meridians of the dome
        ph = np.linspace(0.0, 1.5, 40)
        D.paint(D.stroke(list(zip(mx + rx * sa * np.cos(ph), cyv - ry * np.sin(ph))), .4), .8, "d")
    # open slit: erase a band at right of centre and draw the telescope
    slit = (D.U > mx + rx * .12) & (D.U < mx + rx * .42) & (D.V < cyv - ry * .15)
    D.erase(slit)
    tube = [(mx + rx * .27, cyv - ry * .35), (mx + rx * .75, cyv - ry * 1.7)]
    D.paint(D.stroke(tube, 1.6), 1.0, "t")
    D.paint(D.stroke([(tube[0][0] - 1.6, tube[0][1]), (tube[1][0] - 1.6, tube[1][1])], .5), .5, "d", mode="max")
    L.over(D.braille(dither=False))
    # path, fence, tree
    for k in range(0, 5):
        L.put(mx - 1 + (k % 2), bb + 1 + k, "▒", "d") if bb + 1 + k < H else None
    for (x, b, h) in [(.12, .84, 6), (.19, .83, 4), (.88, .77, 7)]:
        pine(L, int(x * W), int(b * H), max(3, int(h * H / 22)), "d", trunk=1)
    return L


piece("midnight-observatory", "Observatory", "midnight", "large", "braille",
      ["braille", "line-drawing"], fallback="midnight-crescent")(observatory)


def stars_sky(W, H):
    rng = rngs(31)
    L = Layer(W, H)
    s = W / 72.0
    L.over(milky_way(W, H, rng, "f"))
    F = Field(W, H)
    starfield(F, rng, int(W * H * .1), 1.0)
    L.over(F.braille(dither=False))
    # constellation: dots joined by thin lines
    C = Field(W, H)
    pts = [(.14, .3), (.22, .2), (.32, .24), (.4, .36), (.33, .5), (.22, .48)]
    ppx = [(x * W, y * 2 * H) for x, y in pts]
    C.paint(C.stroke(ppx, .35), .9, "d", occ=False)
    L.over(C.braille(dither=False))
    for (x, y) in pts:
        sparkle(L, int(x * W), int(y * H), "t")
    q = [(.62, .45), (.7, .38), (.78, .44), (.82, .6), (.72, .66)]
    C2 = Field(W, H)
    C2.paint(C2.stroke([(x * W, y * 2 * H) for x, y in q[:4]], .35), .9, "d", occ=False)
    L.over(C2.braille(dither=False))
    for (x, y) in q:
        L.put(int(x * W), int(y * H), "*", "t"); L.put(int(x * W) + 1, int(y * H), "·", "d")
    # shooting star
    S = Field(W, H)
    sx0, sy0, sx1, sy1 = W * .56, H * 2 * .1, W * .76, H * 2 * .27
    n = 40
    for i in range(n):
        t = i / n
        S.paint(S.disc(sx0 + (sx1 - sx0) * t, sy0 + (sy1 - sy0) * t, .25 + t * .55), t ** 1.2, "t", occ=False)
    L.over(S.braille(dither=False))
    L.put(int(sx1 / 1) + 1, int(sy1 / 2) + 1, "*", "t")
    # planet with ring (small)
    P = Field(W, H)
    px, py, pr = W * .88, H * 2 * .28, 4.0 * s
    d = np.sqrt((P.U - px) ** 2 + (P.V - py) ** 2)
    P.paint(d <= pr, ink=np.clip(.9 - (P.U - px + P.V - py) / (pr * 4), .15, 1), role="t")
    L.over(P.ascii(ramp=" .:-=+*#", gain=1.1))
    # horizon: a few small pines
    for x in range(2, W - 2, 6):
        pine(L, x, H - 2, 3 + (x * 7) % 3, "d", fill=":", trunk=1, hwmax=2)
    for x in range(W):
        L.put(x, H - 1, "_", "f", opaque=False)
    return L


piece("midnight-stars", "Starfield", "midnight", "large", "braille",
      ["braille", "line-drawing", "ascii-shading"], fallback="midnight-crescent")(stars_sky)


def crescent(W, H):
    L = Layer(W, H)
    rng = rngs(3)
    F = Field(W, H)
    cx, cy, r = W * .5, H, H * .8
    d1 = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    d2 = np.sqrt((F.U - (cx + r * .5)) ** 2 + (F.V - (cy - r * .16)) ** 2)
    m = (d1 <= r) & (d2 > r * .93)
    nx = (F.U - cx) / r
    F.paint(m, ink=np.clip(.35 + .3 * (-nx) + .15 * np.sqrt(np.clip(1 - nx ** 2 - ((F.V - cy) / r) ** 2, 0, 1)), 0, .62), role="t")
    g = np.clip(1 - (d1 - r) / (r * .5), 0, 1) * .25
    F.paint((d1 > r) & (d1 < r * 1.5), ink=g, role="f", occ=False)
    L.over(F.ascii(ramp=" .:-=+*", gain=1.2))
    stars(L, rng, 22, 0, H - 2, 0, W)
    for (x, y) in [(.12, .2), (.86, .3)]:
        sparkle(L, int(x * W), int(y * H))
    return L


piece("midnight-crescent", "Crescent moon", "midnight", "small", "ascii-shading",
      ["ascii-shading"], fallback=None)(crescent)
