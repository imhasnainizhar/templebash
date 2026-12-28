import numpy as np
from kit import *
from build import piece

CABIN = spr(r"""
             __
            |  |
       _____|~~|_______
      /'''''''''''''''''\
     /                    \
    /     ___________      \
   /_____/___________\______\
   |=====================~===|
   |  .----.     .-----.    |
   |  |▪▪▪▪|     |     |    |
   |  |▪▪▪▪|     |  o  |    |
   |  '----'     |     |    |
   |=============|     |====|
   |_____________|_____|____|
""")


def forest_cabin(W, H):
    rng = rngs(23)
    L = Layer(W, H)
    s = W / 104.0
    big = W > 60
    stars(L, rng, int(70 * s * s), 0, int(H * .5), roles="dtd", chars="....'`+*")
    L.over(disc_layer(W, H, int(W * .8), int(H * .2) * 2, max(3, int(H * .13)), lambda F, d: np.clip(.9 - .45 * (d / max(3, H * .13)) ** 2, 0, 1), role="t", ramp=" .:-=+*#"))
    # ridge line of far hills with tiny pine teeth
    far = [(-5, H * .52), (W * .12, H * .4), (W * .3, H * .5), (W * .5, H * .42), (W * .72, H * .52), (W * .9, H * .44), (W + 5, H * .5)]
    f = crest(far)
    for x in range(W):
        yc = int(float(f(x + .5)))
        for y in range(yc, int(H * .75)):
            L.put(x, y, " ", "f", opaque=True)
        L.put(x, yc, "^" if x % 2 == 0 else "'", "f")
        for k in range(1, 4):
            if (x + k * 2) % 3 == 0:
                L.put(x, yc + k, "^" if k % 2 else ":", "f")
    ground = int(H * .78)
    hill = [(-5, ground - 1), (W * .3, ground - 3), (W * .6, ground - 2), (W * .8, ground - 3), (W + 5, ground)]
    mountains(L, hill, H, edge="d", fill="d", fade=H * .2, gap=3, lit_dots=True)
    # cabin
    cx = int(W * .46)
    cab = CABIN if big else CABIN
    L.sprite(cx - 11, ground - len(cab) + 2, cab, "t")
    for k in range(5):
        L.text(cx + 2 + k, ground - len(cab) - 2 - k, "~" if k % 2 else ")", "f") if False else None
    for k in range(7):
        L.put(cx - 7 + (k % 2) + k // 2, ground - len(cab) - k + 1, ")" if k % 2 else "(", "f", opaque=False)
    # warm light spilling out of the door and windows
    for k in range(1, 4):
        L.text(cx - 3 - k, ground + 1, "·", "y", transparent=" ")
    # the path
    for y in range(ground + 1, H):
        k = y - ground
        w = 3 + k * 2
        L.text(cx + 2 - w // 2, y, "(" + "_" * max(1, w - 2) + ")" if k % 2 else "'" + "." * max(1, w - 2) + "'", "d")
    # foreground pines
    for (x, b, h) in [(.05, .93, 18), (.13, .97, 13), (.22, .9, 9), (.9, .95, 18), (.97, .98, 12), (.8, .9, 10), (.7, .84, 7)]:
        hh = max(5, int(h * H / 30))
        pine(L, int(x * W), int(b * H) - 1, hh, "g", fill=":;", trunk=1)
    for x in range(int(W * .26), int(W * .6), 5):
        L.put(x, ground + 1, "|", "d"); L.put(x, ground + 2, "|", "d") if False else None
    L.hline(int(W * .26), int(W * .6), ground + 1, "-", "d") if False else None
    return L


piece("forest-pines-cabin", "Cabin among the pines", "forest", "full", "ascii-shading",
      ["ascii-shading", "line-drawing"], fallback="forest-pines-cabin-large", bg="dark")(forest_cabin)
piece("forest-pines-cabin-large", "Cabin among the pines", "forest", "large", "ascii-shading",
      ["ascii-shading", "line-drawing"], fallback="forest-pine", bg="dark")(forest_cabin)


def waterfall(W, H):
    rng = rngs(30)
    L = Layer(W, H)
    s = W / 72.0
    stars(L, rng, 20, 0, int(H * .15), roles="dd", chars="..'`+")
    cx = int(W * .5)
    fw = int(5 * s) + 2
    top = int(H * .22)
    pool = int(H * .8)
    # cliffs left and right of the fall
    left = [(-6, H + 3), (-4, 0), (W * .18, 1), (W * .3, top - 3), (cx - fw - 1, top), (cx - fw - 1, pool - 3), (cx - fw - 8, H + 5)]
    right = [(cx + fw + 8, H + 5), (cx + fw + 1, pool - 3), (cx + fw + 1, top + 1), (W * .72, top - 4), (W * .86, 2), (W + 4, 0), (W + 6, H + 3)]
    mountains(L, left, H - 2, edge="t", fill="d", fade=H * .8, gap=2, strata=0, light="right", body=("/", 3))
    mountains(L, right, H - 2, edge="t", fill="d", fade=H * .8, gap=2, strata=0, light="right", body=("\\", 3))
    # water: braided streaks that slide down
    for y in range(top, pool + 1):
        for x in range(cx - fw, cx + fw + 1):
            v = (x * 5 + y * 3) % 7
            edge = x in (cx - fw, cx + fw)
            ch = "║" if edge else ("|" if v < 3 else ":" if v < 5 else "¦" if v < 6 else " ")
            L.put(x, y, ch, "c" if v % 2 else "t", opaque=True)
    # lip and mist
    for x in range(cx - fw - 1, cx + fw + 2):
        L.put(x, top - 1, "_" if x % 2 else "-", "c")
    for k in range(int(40 * s)):
        x = int(rng.normal(cx, fw * 1.6)); y = int(rng.normal(pool - 1, 1.6))
        L.put(x, y, "o°.:~"[int(rng.integers(0, 5))], "t", opaque=False)
    # pool
    for y in range(pool + 1, H):
        k = (y - pool) / (H - pool)
        for x in range(int(W * .18), int(W * .82)):
            if (x + y * 2) % 4 == 0 and not L.cover[y, x] or (not L.cover[y, x] and rng.random() < .1):
                L.put(x, y, "~" if rng.random() < .6 else "-", "c", opaque=False)
    for r in range(3):
        for sg in (-1, 1):
            L.text(cx - fw - 6 - r * 4 if sg < 0 else cx + fw + 3 + r * 4, pool + 1 + r, "(" if sg < 0 else ")", "c") if False else None
    for k in range(3):
        w = 6 + k * 5
        L.text(cx - w, pool + 1 + k, "(" + "~" * 0, "t") if False else None
        L.hline(cx - w, cx + w, pool + 1 + k, "~", "c") if False else None
    # ferns, rocks and pines on top
    for (x, y) in [(.12, .9), (.22, .86), (.8, .88), (.9, .84)]:
        L.sprite(int(x * W), int(y * H) - 2, ["\\|/", "\\\\|//"], "g")
    for (x, y, w) in [(.3, .96, 6), (.64, .95, 5), (.5, .92, 4)]:
        rock(L, int(x * W), int(y * H), w, "t")
    for (x, b, h) in [(.08, .2, 6), (.15, .06, 5), (.88, .07, 5), (.8, .22, 6)]:
        pine(L, int(x * W), int(b * H) + 4, max(3, int(h * H / 22)), "g", trunk=1)
    return L


piece("forest-waterfall", "Waterfall", "forest", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="forest-pine", bg="dark")(waterfall)


def misty_ridge(W, H):
    rng = rngs(40)
    L = Layer(W, H)
    s = W / 104.0
    VH = 2 * H
    stars(L, rng, int(24 * s * s), 0, int(H * .3), roles="dd", chars="...'`")
    sun = Field(W, H)
    cx, cy, r = int(W * .7), int(H * .3) * 2, max(4, int(H * .17))
    L.over(sun_disc(W, H, cx, cy, r, "y", ramp=" .:-=+*#"))
    F = Field(W, H)
    specs = [(.44, 5.0, .05, 1.0, "f", .2), (.54, 6.0, .06, 2.4, "d", .26), (.64, 7.0, .07, 4.1, "g", .34), (.75, 8.0, .055, 5.5, "g", .44), (.87, 9.0, .05, 7.7, "t", .55)]
    for base, amp, fr, ph, role, k in specs:
        def fn(u, base=base, amp=amp, fr=fr, ph=ph):
            return VH * base - amp * (np.sin(u * fr + ph) * .55 + np.sin(u * fr * 2.7 + ph * 1.7) * .3 + np.abs(np.sin(u * 1.9 + ph)) * .2 * (1 + 0))
        yy = fn(F.U)
        mist = np.clip((F.V - yy) / (9 + 5 * k), 0, 1)
        ink = np.clip(k * (.15 + .85 * (1 - mist) ** 2.2), 0, 1)
        F.paint(F.V >= yy, ink=ink, role=role)
        us = np.linspace(0, W, int(W * 3))
        F.paint(F.stroke(list(zip(us, fn(us))), .6), 1.0, role)
        # pine teeth on the crest
        for x in np.arange(2, W - 1, 2.4):
            tx = x + rng.uniform(-.6, .6)
            h = rng.uniform(1.0, 2.6) * (.6 + k)
            F.paint(F.poly([(tx - .8, float(fn(np.array([tx]))[0]) + .4), (tx, float(fn(np.array([tx]))[0]) - h * 1.8), (tx + .8, float(fn(np.array([tx]))[0]) + .4)]), 1.0, role)
    L.over(F.braille(dither=True))
    # birds
    for (x, y, i) in [(.34, .2, 0), (.4, .26, 1), (.2, .32, 3), (.84, .12, 1)]:
        L.text(int(x * W), int(y * H), GULL[i], "t")
    return L


piece("forest-misty-ridge", "Misty ridges", "forest", "full", "braille",
      ["braille", "ascii-shading"], fallback="forest-misty-ridge-large", bg="dark")(misty_ridge)
piece("forest-misty-ridge-large", "Misty ridges", "forest", "large", "braille",
      ["braille", "ascii-shading"], fallback="forest-pine", bg="dark")(misty_ridge)


def campfire(W, H):
    rng = rngs(44)
    L = Layer(W, H)
    s = W / 72.0
    stars(L, rng, 60, 0, int(H * .5), roles="dtd", chars="....'`+*")
    # tall dark pines behind
    for (x, b, h) in [(.04, .8, 14), (.12, .86, 11), (.22, .78, 8), (.78, .78, 9), (.88, .86, 12), (.96, .8, 14), (.35, .66, 5), (.66, .66, 5)]:
        pine(L, int(x * W), int(b * H), max(4, int(h * H / 22)), "g" if h > 9 else "f", fill=":", trunk=1)
    ground = int(H * .84)
    for y in range(ground, H):
        for x in range(W):
            if (x * 3 + y * 7) % 6 == 0:
                L.put(x, y, "." if y == ground else ",", "d", opaque=False)
    # tent on the left
    tx, tb = int(W * .13), ground
    tent = spr(r"""
      /\
     /  \
    /    \
   /  /\  \
  /  /  \  \
 /__/____\__\
""")
    L.sprite(tx, tb - len(tent) + 1, tent, "t")
    L.text(tx + 6, tb - 2, "▒▒", "f") if False else None
    # fire in blocks
    F = Field(W, H)
    fx, fy = W * .55, ground * 2 - 2
    def flame(cx, h, w, role, ink=1.0, seed=0):
        ys = np.linspace(0, 1, 40)
        left = [(cx - w * (np.sin(np.pi * (1 - t) ** .8) * (1 - .25 * t) ) + .6 * math.sin(t * 7 + seed), fy - h * t) for t in ys]
        right = [(cx + w * (np.sin(np.pi * (1 - t) ** .8) * (1 - .25 * t)) + .6 * math.sin(t * 7 + seed + 2), fy - h * t) for t in ys]
        F.paint(F.poly(left + right[::-1]), ink, role)
    flame(fx, 15 * s, 5.4 * s, "r", .9, 1)
    flame(fx - 4 * s, 9 * s, 2.8 * s, "r", .9, 2)
    flame(fx + 4.5 * s, 10 * s, 3 * s, "r", .9, 3)
    flame(fx, 10 * s, 3.4 * s, "y", .95, 4)
    flame(fx, 5 * s, 1.8 * s, "t", 1.0, 5)
    L.over(F.quad(thresh=.45))
    # sparks
    for k in range(int(26 * s)):
        x = int(rng.normal(fx, 6 * s)); y = int(rng.uniform(ground * .35, ground - 7))
        L.put(x, y, ".,'*`"[int(rng.integers(0, 5))], "y" if rng.random() < .6 else "r", opaque=False)
    # logs and stones
    L.sprite(int(fx) - 8, ground - 1, spr(r"""
 ,-=====-.__
(_______(___)
"""), "d")
    L.sprite(int(fx) - 1, ground - 1, spr(r"""
  __.=====-.
 (___)_____)
"""), "a")
    for k, x in enumerate(range(int(fx) - 13, int(fx) + 14, 3)):
        L.text(x, ground + 1, "(_)", "t") if k % 2 == 0 else L.text(x, ground + 2, "(_)", "d")
    # log seat, mug and kettle
    L.sprite(int(W * .8), ground - 1, spr(r"""
 ___________
(___________)
"""), "d")
    L.sprite(int(W * .35), ground - 2, spr(r"""
  ,-.
 (   )
 |___|
"""), "d")
    return L


piece("forest-campfire", "Campfire", "forest", "large", "block-shading",
      ["block-shading", "line-drawing"], fallback="forest-pine", bg="dark")(campfire)


def forest_pine(W, H):
    L = Layer(W, H)
    rng = rngs(9)
    stars(L, rng, 16, 0, int(H * .6), roles="dd", chars="..'`+")
    L.over(disc_layer(W, H, int(W * .78), int(H * .25) * 2, 3.5, lambda F, d: np.clip(.9 - .4 * (d / 3.5) ** 2, 0, 1), role="t", ramp=" .:-=+*#"))
    pine(L, int(W * .3), H - 3, int(H * .75), "g", fill=":;", trunk=1)
    pine(L, int(W * .55), H - 2, int(H * .5), "g", fill=":", trunk=1)
    pine(L, int(W * .13), H - 2, int(H * .42), "f", fill=":", trunk=1)
    L.hline(0, W - 1, H - 1, "_", "d") if False else None
    for x in range(W):
        L.put(x, H - 1, "^" if x % 3 == 0 else "_", "d", opaque=False)
    return L


piece("forest-pine", "Pines", "forest", "small", "ascii-shading", ["ascii-shading", "line-drawing"], bg="dark")(forest_pine)
