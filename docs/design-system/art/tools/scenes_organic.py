import numpy as np
from kit import *
from build import piece

FERN = [
    r"  .\  | /.  ",
    r" _.\\ |// _ ",
    r"  `\\\|///'  ",
    r"     |||     ",
]
POT = [
    r" ___ ",
    r"|___|",
    r" \_/ ",
]


def palm(L, x, base, h, role="g", trunk="d"):
    for y in range(base - h, base + 1):
        L.put(x + (1 if (y - base) % 4 == 0 and h > 5 else 0) * 0, y, "|" if (base - y) % 2 else "¦", trunk)
    top = base - h
    fr = [(-6, 1, "_.-~'"), (-4, 0, "_.-'"), (6, 1, "'~-._"), (4, 0, "'-._")]
    L.text(x - 6, top + 1, "~-._", role); L.text(x - 3, top, ".-'", role)
    L.text(x + 1, top, "'-.", role); L.text(x + 3, top + 1, "_.-~", role)
    L.text(x - 4, top + 2, "\\\\", role); L.text(x + 3, top + 2, "//", role)
    L.put(x, top, "*", "r")


def garden(W, H):
    rng = rngs(17)
    L = Layer(W, H)
    s = W / 104.0
    big = W > 60
    sky_gradient(L, 0, int(H * .5), 'f', '.', p0=12, p1=12)
    # greenhouse: gable roof with a glazing grid
    gx0, gx1 = int(W * .08), int(W * .68)
    gtop, gbot = int(H * .1), int(H * .78)
    rid = (gx0 + gx1) // 2
    eave = gtop + int(H * .22)
    L.box(gx0, eave, gx1, gbot, "light", "t", fill=" ")
    for k in range(rid - gx0 + 1):  # roof lines
        yy = eave - int(k * (eave - gtop) / max(1, rid - gx0))
        L.put(gx0 + k, yy, "/", "t"); L.put(gx1 - k, yy, "\\", "t")
    L.put(rid, gtop, "▲", "t") if False else L.put(rid, gtop - 1, "|", "t")
    L.put(rid, gtop - 2, "*", "y") if False else None
    # glass ribs
    for x in range(gx0 + 6, gx1, 6):
        L.vline(x, eave + 1, gbot - 1, "│", "f")
    for y in range(eave + 3, gbot, 4):
        L.hline(gx0 + 1, gx1 - 1, y, "─", "f")
    for x in range(gx0 + 6, gx1, 6):
        for y in range(eave + 3, gbot, 4):
            L.put(x, y, "┼", "f")
    for k in range(1, rid - gx0, 6):
        yy = eave - int(k * (eave - gtop) / max(1, rid - gx0))
        for yy2 in range(yy + 1, eave):
            L.put(gx0 + k, yy2, "¦", "f"); L.put(gx1 - k, yy2, "¦", "f")
    # door
    L.box(rid - 3, gbot - 6, rid + 3, gbot, "light", "t", fill=" ")
    L.vline(rid, gbot - 5, gbot - 1, "│", "t"); L.put(rid - 1, gbot - 3, "o", "t"); L.put(rid + 1, gbot - 3, "o", "t")
    # plants inside
    palm(L, gx0 + 10, gbot - 1, 8, "g"); palm(L, gx1 - 10, gbot - 1, 9, "g"); palm(L, gx0 + 19, gbot - 1, 6, "g")
    palm(L, gx1 - 19, gbot - 1, 6, "g")
    for x in (gx0 + 4, gx0 + 25, gx1 - 31, gx1 - 5):
        L.sprite(x, gbot - 4, FERN, "g")
    # beds and ground
    for y in range(gbot + 1, H):
        for x in range(W):
            L.put(x, y, ".", "y" if (x + y * 2) % 7 == 0 else "d", opaque=False) if (x + y * 3) % 5 == 0 else None
    L.hline(0, W - 1, gbot, "▁", "d") if False else None
    # path of stepping stones leading to the door
    for k, y in enumerate(range(gbot + 1, H)):
        w = 4 + k * 2
        L.text(rid - w // 2, y, "(" + "_" * (w - 2) + ")", "d") if k % 2 == 0 else None
    # trees on the right, flower beds
    tree_round(L, int(W * .84), int(H * .78), int(H * .55), int(14 * s), "g", seed=3)
    tree_round(L, int(W * .95), int(H * .8), int(H * .4), int(9 * s), "g", seed=9)
    for xx in range(2, gx0 + 20, 3):
        L.put(xx, gbot + 1, "*" if rng.random() < .5 else "o", "r" if rng.random() < .5 else "m")
        L.put(xx, gbot + 2, "|", "g")
    for xx in range(gx1 + 3, int(W * .76), 3):
        L.put(xx, gbot + 1, "@", "y"); L.put(xx, gbot + 2, "|", "g")
    # bench
    L.sprite(int(W * .72), gbot - 1, ["[=====]", "|_| |_|"], "d")
    # watering can and butterflies
    L.text(int(W * .2), int(H * .88), "\\_/", "d") if False else None
    for (x, y) in [(.7, .2), (.74, .3), (.12, .06)]:
        L.text(int(x * W), int(y * H), "}{", "m")
    return L


piece("organic-botanical-garden", "Botanical garden", "organic", "full", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="organic-leaf", bg="light")(garden)


HOUSE = [" /\\ ", "/__\\", "|[]|"]


def river_valley(W, H):
    rng = rngs(12)
    L = Layer(W, H)
    s = W / 104.0
    VH = 2 * H
    big = W > 60
    # sky
    sky_gradient(L, 0, int(H * .45), 'y', '.', p0=15, p1=6)
    L.over(sun_disc(W, H, int(W * .78), int(H * .17) * 2, max(3, int(H * .11)), "y", ramp=" .:-=+*#"))
    for (x, y, a) in [(.1, .08, CLOUD_M), (.4, .15, CLOUD_S), (.58, .06, CLOUD_M)]:
        L.sprite(int(x * W), int(y * H), a, "d")
    F = Field(W, H)
    def ridge_fn(a, b, ph, fr):
        return lambda u: VH * a + VH * b * (np.sin(u * fr + ph) * .6 + np.sin(u * fr * 2.3 + ph * 2) * .25)
    far = ridge_fn(.40, .09, 1.0, .06); mid = ridge_fn(.52, .10, 2.5, .05); near = ridge_fn(.68, .09, 4.0, .045)
    patch = np.floor(fbm(F.U * .07, F.V * .16, 4, 3) * 4) / 4.0
    for fn, role, k, seed in [(far, "f", .4, 1), (mid, "d", .55, 2), (near, "g", .75, 3)]:
        yy = fn(F.U)
        F.paint(F.V >= yy, ink=np.clip(k * (.35 + 1.1 * patch) * (1 - .3 * np.clip((F.V - yy) / 16, 0, 1)), 0, 1), role=role)
        F.paint(F.stroke(list(zip(np.linspace(0, W, 200), fn(np.linspace(0, W, 200)))), .55), 1.0, role)
    L.over(F.braille(dither=True))
    # the river winds from the far valley toward the viewer
    v0 = VH * .5
    cx0 = W * .46
    for y in range(int(v0 / 2), H):
        v = (y + .5) * 2
        t = (v - v0) / (VH - v0)
        xc = cx0 + 22 * s * math.sin(t * 5.2 + .4) * (0.25 + t) - 8 * t * s
        w = 1.5 + 17 * s * t ** 1.3
        for x in range(int(xc - w), int(xc + w) + 1):
            ch = "~" if (x + y) % 3 else "-"
            L.put(x, y, ch, "b" if (x * 7 + y) % 5 else "c", opaque=True)
        L.put(int(xc - w) - 1, y, ",", "g", opaque=False); L.put(int(xc + w) + 1, y, ",", "g", opaque=False)
        if y == int(H * .72):
            bridge_y, bx0, bx1 = y, int(xc - w) - 2, int(xc + w) + 2
    # bridge
    by = bridge_y
    L.hline(bx0, bx1, by - 1, "▁", "t"); L.hline(bx0, bx1, by, "▔", "d") if False else None
    for x in range(bx0, bx1 + 1, 3):
        L.put(x, by, "|", "t")
    L.hline(bx0, bx1, by + 1, "═", "t")
    # houses, trees, hay
    for (x, y) in [(.12, .66), (.2, .74), (.9, .62)]:
        hx, hy = int(x * W), int(y * H)
        L.sprite(hx, hy - 2, HOUSE if big else HOUSE, "t", opaque_space=False)
        L.put(hx + 3, hy - 3, "~", "f") if False else None
    for (x, y, h) in [(.3, .84, 5), (.06, .88, 6), (.9, .84, 6), (.82, .9, 4), (.64, .62, 3)]:
        pine(L, int(x * W), int(y * H), max(3, int(h * H / 30)), "g", trunk=1) if x in (.06, .9) else tree_round(L, int(x * W), int(y * H), max(3, int(h * H / 30)), max(3, int(6 * s)), "g", seed=int(x * 100))
    # birds
    for (x, y, i) in [(.3, .12, 1), (.35, .17, 0), (.66, .22, 3)]:
        L.text(int(x * W), int(y * H), GULL[i], "t")
    return L


piece("organic-river-valley", "River valley", "organic", "full", "braille",
      ["braille", "line-drawing", "ascii-shading"], fallback="organic-river-valley-large", bg="light")(river_valley)
piece("organic-river-valley-large", "River valley", "organic", "large", "braille",
      ["braille", "line-drawing", "ascii-shading"], fallback="organic-leaf", bg="light")(river_valley)


def leaf(W, H):
    L = Layer(W, H)
    F = Field(W, H)
    def leaf_shape(bx, by, tx, ty, wd, role="g", veins=6, width=.8):
        dx, dy = tx - bx, ty - by
        Ln = math.hypot(dx, dy)
        ux, uy = dx / Ln, dy / Ln
        nx, ny = -uy, ux
        ts = np.linspace(0, 1, 60)
        hw = lambda t: wd * np.sin(np.pi * np.clip(t, 0, 1) ** .7)
        left = [(bx + ux * Ln * t + nx * hw(t), by + uy * Ln * t + ny * hw(t)) for t in ts]
        right = [(bx + ux * Ln * t - nx * hw(t), by + uy * Ln * t - ny * hw(t)) for t in ts]
        F.paint(F.poly(left + right[::-1]), .14, role)
        F.paint(F.stroke(left + right[::-1], width * .7, closed=True), 1.0, role)
        F.paint(F.stroke([(bx - ux * 5, by - uy * 5), (tx, ty)], width), 1.0, "y")
        for i in range(veins):
            t = .16 + i * .8 / veins
            for sg in (1, -1):
                t2 = min(1, t + .17)
                p0 = (bx + ux * Ln * t, by + uy * Ln * t)
                p1 = (bx + ux * Ln * t2 + sg * nx * hw(t2) * .9, by + uy * Ln * t2 + sg * ny * hw(t2) * .9)
                F.paint(F.stroke([p0, p1], .45), .9, "d")
    leaf_shape(W * .26, H * 2 * .96, W * .46, H * 2 * .08, 6.5)
    leaf_shape(W * .56, H * 2 * .96, W * .88, H * 2 * .36, 4.8, veins=5)
    leaf_shape(W * .56, H * 2 * .96, W * .62, H * 2 * .5, 3.2, veins=4)
    L.over(F.braille(dither=False))
    return L


piece("organic-leaf", "Leaf sprig", "organic", "small", "braille", ["braille", "line-drawing"], bg="light")(leaf)
