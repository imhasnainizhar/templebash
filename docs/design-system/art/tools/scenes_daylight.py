import numpy as np
from kit import *
from build import piece

LIGHTHOUSE = [
    "   _   ",
    "  |=|  ",
    " /▒▒▒\\ ",
    "  |_|  ",
    "  /^\\  ",
    " /   \\ ",
    " |[ ]| ",
    " |   | ",
    " | _ | ",
    " |/ \\| ",
    "/_____\\",
]


def sunrise_coast(W, H):
    rng = rngs(9)
    L = Layer(W, H)
    s = W / 104.0
    big = W > 60
    hz = int(H * .55)
    cx = int(W * .6)
    cr = max(4, int(H * .3))
    cr = cr + 2 if big else cr
    # sky: clouds
    for (x, y, a) in [(.06, .1, CLOUD_L), (.3, .2, CLOUD_M), (.74, .08, CLOUD_L), (.88, .24, CLOUD_S), (.45, .06, CLOUD_S), (.55, .31, CLOUD_S)]:
        if not big and a is CLOUD_L:
            a = CLOUD_M
        L.sprite(int(x * W), int(y * H), a, "d" if a is not CLOUD_S else "f")
    sky_gradient(L, 0, hz, 'y', '.', p0=14, p1=4)
    # rays and sun
    rays(L, cx, hz * 2, cr + 1, cr + 3 + 3 * s, 13 if big else 9, "y", clip_row=hz)
    L.over(sun_disc(W, H, cx, hz * 2, cr, "y", clip_row=hz))
    # sea
    sea(L, hz, H - (5 if big else 2), rng, "b", glint_x=cx, spread=8 * s)
    L.hline(0, W - 1, hz, "_", "f") if False else None
    for x in range(W):
        if L.ch[hz, x] == " ":
            L.put(x, hz, "_" if x % 2 else "-", "f", opaque=False)
    # headland with lighthouse on the left
    ph = [(-5, hz - 2), (W * .05, hz - int(H * .2)), (W * .16, hz - int(H * .22)), (W * .23, hz - int(H * .1)), (W * .29, hz + 1), (W * .33, hz + 3), (W * .37, H + 9)]
    mountains(L, ph, H - 1, edge="t", fill="d", fade=H * .3, gap=2, light="right", lit_dots=True, body=("/", 3))
    grass(L, rng, 0, W * .3, lambda x: float(crest(ph)(x)) - 0, "g")
    lx, ly = int(W * .08), hz - int(H * .21)
    if big:
        L.sprite(lx, ly - len(LIGHTHOUSE) + 1, LIGHTHOUSE, "t")
        L.text(lx + 7, ly - len(LIGHTHOUSE) + 3, "- - -", "y")
        L.text(lx - 6, ly - len(LIGHTHOUSE) + 3, "- - -", "y")
    # gulls
    for (x, y, k) in [(.42, .14, 0), (.47, .18, 1), (.35, .25, 3), (.83, .34, 0), (.2, .38, 1)]:
        L.text(int(x * W), int(y * H), GULL[k], "t")
    # surf and beach in the foreground
    if big:
        for y in range(H - 5, H):
            k = y - (H - 5)
            for x in range(W):
                edge = int(W * .45 + k * W * .1 + 3 * math.sin(x * .4 + k))
                if x >= edge - 6 * (5 - k) // 2 and x < W:
                    if (x + y * 3) % 7 == 0:
                        L.put(x, y, ".", "y", opaque=True)
                    else:
                        L.put(x, y, " ", opaque=True)
        for k, y in enumerate(range(H - 5, H)):
            for x in range(W):
                if L.ch[y, x] == " " and rng.random() < .1 + .1 * k and x < W * (.35 + .12 * k) + 12:
                    L.put(x, y, "~", "b", opaque=False)
        for y in range(H - 5, H):
            x = int(W * (.38 + .14 * (y - (H - 5)) / 4))
            L.text(x, y, "~-~-~", "t")
    return L


piece("daylight-sunrise-coast", "Sunrise over the coast", "daylight", "full", "ascii-shading",
      ["ascii-shading", "line-drawing"], fallback="daylight-sunrise-coast-large", bg="light")(sunrise_coast)
piece("daylight-sunrise-coast-large", "Sunrise over the coast", "daylight", "large", "ascii-shading",
      ["ascii-shading", "line-drawing"], fallback="daylight-sun", bg="light")(sunrise_coast)


def sun_small(W, H):
    L = Layer(W, H)
    cx, cy = W // 2, H // 2
    L.over(sun_disc(W, H, cx, H, 6.5, "y", ramp=" .:-=+*#"))
    rays(L, cx, H, 9, 14, 16, "y", 0, 2 * math.pi)
    for (x, y, a) in [(1, 8, CLOUD_S), (24, 1, CLOUD_S)]:
        L.sprite(x, y, a, "d")
    return L


piece("daylight-sun", "Sun", "daylight", "small", "ascii-shading", ["ascii-shading"], bg="light")(sun_small)


def city_day(W, H):
    rng = rngs(14)
    L = Layer(W, H)
    s = W / 104.0
    big = W > 60
    sky_gradient(L, 0, int(H * .7), 'f', '.', p0=14, p1=5)
    cx, cy, r = int(W * .17), int(H * .22) * 2, max(3, int(H * .13))
    L.over(sun_disc(W, H, cx, cy, r, "y", ramp=" .:-=+*#"))
    rays(L, cx, cy, r + 2, r + 5, 12, "y", 0, 2 * math.pi)
    for (x, y, a) in [(.32, .1, CLOUD_L), (.62, .2, CLOUD_M), (.84, .08, CLOUD_M), (.46, .3, CLOUD_S)]:
        if not big and a is CLOUD_L:
            a = CLOUD_M
        L.sprite(int(x * W), int(y * H), a, "d" if a is not CLOUD_S else "f")
    base = int(H * .86)
    x = 0
    while x < W:
        w = max(5, int(rng.integers(7, 12) * (s if big else .8))) | 1
        top = int(rng.integers(int(H * .36), int(H * .6)))
        building(L, x, w, top, base, "f", rng, "flat", lit="b", pl=.04, wl=.04, wrole="f")
        x += w + int(rng.integers(0, 2))
    x = int(rng.integers(0, 3))
    roofs = ["spire", "flat", "step", "tank", "flat", "spire", "step"]
    k = 0
    while x < W:
        w = max(6, int(rng.integers(8, 15) * (s if big else .8))) | 1
        top = int(rng.integers(int(H * .42), int(H * .68)))
        building(L, x, w, top, base, "t" if k % 2 == 0 else "d", rng, roofs[k % len(roofs)], lit="b", pl=.35, wl=.1, wrole="f")
        x += w + int(rng.integers(0, 3))
        k += 1
    # birds and street
    for (x, y, i) in [(.5, .18, 0), (.55, .22, 1), (.7, .12, 0), (.28, .4, 3)]:
        L.text(int(x * W), int(y * H), GULL[i], "t")
    for y in range(base + 1, H):
        d = y - base
        for xx in range(W):
            if d == 1:
                L.put(xx, y, "_" if xx % 6 else "▁", "t") if False else L.put(xx, y, "▔" if xx % 4 else "─", "d", opaque=True)
            elif d == H - base - 1 and big:
                L.put(xx, y, "-" if xx % 8 < 4 else " ", "y", opaque=True)
            else:
                L.put(xx, y, " ", opaque=True)
    # trees along the pavement
    for xx in range(4, W - 4, int(14 * (s if big else .9)) + 3):
        h = 3 if big else 2
        L.put(xx, base - 1, "|", "d"); L.put(xx, base, "|", "d") if False else None
        L.text(xx - 1, base - 2, "(@)", "g") if big else L.text(xx - 1, base - 1, "(@)", "g")
    return L


piece("daylight-city-skyline", "City skyline", "daylight", "full", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="daylight-city-skyline-large", bg="light")(city_day)
piece("daylight-city-skyline-large", "City skyline", "daylight", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="daylight-sun", bg="light")(city_day)

DESK_PLANT = [
    r"  \|/  ",
    r" \\|// ",
    r"  \|/  ",
    r" ,_|_, ",
    r" \___/ ",
]
MUG = [
    r"  )  ) ",
    r" (  (  ",
    r" .----.",
    r" |    |]",
    r" '----' ",
]
LAMP = [
    r"   .-.  ",
    r"  /___\ ",
    r"  | |   ",
    r" /  |   ",
    r"/   |   ",
    r"    |   ",
    r"  __|__ ",
]


def desk_window(W, H):
    rng = rngs(2)
    L = Layer(W, H)
    sky_gradient(L, 0, H, 'f', '.', p0=9, p1=9, dense_bottom=False)
    wx0, wy0, wx1, wy1 = 2, 1, 27, 10
    mid = (wx0 + wx1) // 2
    my = (wy0 + wy1) // 2
    # the view behind the glass
    view = Layer(W, H)
    view.over(sun_disc(W, H, 21, 8, 3.6, "y", ramp=" .:-=+*#"))
    view.sprite(6, 2, CLOUD_S, "d"); view.sprite(13, 5, CLOUD_S, "f")
    for x in range(wx0 + 1, wx1):
        yh = int(6.6 + 1.3 * math.sin(x * .27) + .9 * math.sin(x * .12 + 1))
        for y in range(yh, wy1):
            view.put(x, y, "." if (x + y) % 3 == 0 else " ", "g", opaque=True)
        view.put(x, yh, "~" if x % 3 else "-", "g")
    view.text(7, 7, "(@)", "g"); view.put(8, 8, "|", "d"); view.text(11, 6, "(@)", "g"); view.put(12, 7, "|", "d")
    L.box(wx0, wy0, wx1, wy1, "double", "t", fill=" ")
    for y in range(wy0 + 1, wy1):
        for x in range(wx0 + 1, wx1):
            if x != mid and y != my and view.cover[y, x]:
                L.ch[y, x], L.role[y, x], L.cover[y, x] = view.ch[y, x], view.role[y, x], True
    L.vline(mid, wy0 + 1, wy1 - 1, "║", "t"); L.hline(wx0 + 1, wx1 - 1, my, "═", "t")
    L.put(mid, wy0, "╦", "t"); L.put(mid, wy1, "╩", "t"); L.put(wx0, my, "╠", "t"); L.put(wx1, my, "╣", "t"); L.put(mid, my, "╬", "t")
    L.hline(wx0 - 1, wx1 + 1, wy1 + 1, "━", "d")
    # framed picture on the wall
    L.box(32, 2, 44, 7, "light", "t", fill=" ")
    L.text(34, 5, "/\\  /\\", "d"); L.text(33, 6, "/  \\/  \\", "d"); L.text(37, 4, "*", "y"); L.text(34, 3, ".  .", "f")
    # desk
    dy = H - 6
    L.hline(0, W - 1, dy, "━", "d")
    L.hline(0, W - 1, dy + 1, "─", "t")
    L.box(4, dy + 2, 22, H - 1, "light", "d")
    L.text(11, dy + 3, "( )", "t")
    L.box(26, dy + 2, 44, H - 1, "light", "d")
    L.text(33, dy + 3, "( )", "t")
    L.vline(W - 4, dy + 2, H - 1, "│", "t")
    # on the desk
    L.sprite(3, dy - 5, MUG, "d")
    L.sprite(12, dy - 2, ["  _______  ", " [=======] ", " [_______] "], "t", roles=["", "", ""])
    L.sprite(30, dy - 5, DESK_PLANT, "g")
    lx = 37
    L.box(lx, dy - 8, lx + 22, dy - 1, "round", "t", fill=" ")
    for i, ln in enumerate(["• • •", "$ templebash", "> ls ~/", "  docs  src", "> _"]):
        L.text(lx + 2, dy - 7 + i, ln, "g" if i not in (0, 4) else "a")
    L.hline(lx - 2, lx + 24, dy, "▂", "t")
    L.sprite(W - 12, dy - 7, LAMP, "t")
    L.text(W - 14, dy - 3, "· ·", "y")
    return L


piece("daylight-desk-window", "Desk by the window", "daylight", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="daylight-sun", bg="light")(desk_window)
