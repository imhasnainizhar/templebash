import numpy as np
from kit import *
from build import piece

ROVER = spr(r"""
                          _
                        ,'_'.
              .--.      |(_)|   __
             ( oo )     `---'  /  \_
              `||'  ,.-.   |   \__/ \_
               ||  /_ _ \  |       \__)
      _.-----.-||-'-----'-.|__________
   _.'  ::::::  `-.       ::  ___    `-._
  / [] |=======|  |  ______  |   |  __   \
 |_____|=======|__|_|______|_|___|_|__|___|
  /|\   /|\ /|\    /|\    /|\  /|\    /|\
 (_O_) (_O_)(_O_)  (_O_)  (_O_)(_O_)  (_O_)
""")


def tracks(L, y0, y1, xc, spread0, spread1, role="d"):
    n = y1 - y0
    for k, y in enumerate(range(y0, y1 + 1)):
        t = k / max(1, n)
        sp = spread0 + (spread1 - spread0) * t
        for sgn in (-1, 1):
            L.put(int(xc + sgn * sp), y, ":" if k % 2 else "'", role, opaque=False)
            L.put(int(xc + sgn * (sp + 2.2 * (0.4 + t))), y, ":" if k % 2 else "'", role, opaque=False)


def moon_small(W, H, cx, cy, r, role="t", seed=2, ramp=" .:-=+*#", noise=.12):
    F = Field(W, H)
    ang = np.arctan2(F.V - cy, F.U - cx)
    rr = r * (1 + noise * np.sin(ang * 3 + seed) + noise * .6 * np.sin(ang * 5 + seed * 2))
    d = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    nx = (F.U - cx) / r; ny = (F.V - cy) / r
    lit = np.clip(.55 + .45 * (nx * -.5 + ny * -.4) / 1.0 + .0, 0, 1)
    for (mx, my, mr) in [(-.3, -.15, .28), (.3, .3, .2), (.1, -.5, .18), (-.4, .35, .14)]:
        dd = np.sqrt((nx - mx) ** 2 + (ny - my) ** 2)
        lit = lit * (1 - .4 * smooth(mr, mr * .5, dd))
    F.paint(d <= rr, ink=lit, role=role)
    return F.ascii(ramp=ramp, gain=1.1)


def mars_dunes(W, H):
    rng = rngs(4)
    L = Layer(W, H)
    s = W / 104.0
    VH = 2 * H
    stars(L, rng, int(30 * s * s), 0, int(H * .45), roles="d", chars="....'`+")
    sky_gradient(L, int(H * .15), int(H * .52), 'a', '.', p0=16, p1=4)
    L.over(moon_small(W, H, int(W * .22), int(H * .26) * 2, max(5, int(H * .2)), "t", 2))
    L.over(moon_small(W, H, int(W * .7), int(H * .15) * 2, max(3, int(H * .1)), "d", 5))
    F = Field(W, H)
    def dune(base, amp, lam, ph, curve=1.0):
        def fn(u):
            t = (u / lam + ph) % 1.0
            rise = np.where(t < .72, np.sin(np.clip(t / .72, 0, 1) * np.pi / 2) ** curve, np.cos(np.clip((t - .72) / .28, 0, 1) * np.pi / 2) ** 1.4)
            return VH * base - amp * rise
        return fn
    layers = [(dune(.56, 7, 46 * s, .1), "f", .45), (dune(.66, 10, 38 * s, .5), "d", .6), (dune(.8, 15, 52 * s, .25), "a", .75), (dune(.97, 20, 70 * s, .7), "t", .85)]
    for fn, role, k in layers:
        yy = fn(F.U)
        sl = np.gradient(yy, axis=1) * SX
        shade = np.clip(.04 + (sl > .02) * .9, 0, 1)   # lee side (falling to the right) is in shadow
        ripple = .5 + .5 * np.sin((F.V - yy) * 1.1 + F.U * .2)
        ink = np.clip(k * (.12 + .88 * shade) * (1 - .8 * np.clip((F.V - yy) / 12, 0, 1)) * (.7 + .3 * ripple), 0, 1)
        F.paint(F.V >= yy, ink=ink, role=role)
        us = np.linspace(0, W, W * 3)
        F.paint(F.stroke(list(zip(us, fn(us))), .6), 1.0, role)
    L.over(F.braille(dither=True))
    # a lone rover track and rocks
    for (x, y, w) in [(.1, .9, 5), (.82, .86, 4), (.55, .93, 3), (.35, .8, 3)]:
        rock(L, int(x * W), int(y * H), w, "t" if y > .85 else "d")
    L.text(int(W * .6), int(H * .75), "(_)", "d") if False else None
    return L


piece("mars-dunes-two-moons", "Dunes and two moons", "mars", "full", "braille",
      ["braille", "ascii-shading"], fallback="mars-dunes-two-moons-large", bg="dark")(mars_dunes)
piece("mars-dunes-two-moons-large", "Dunes and two moons", "mars", "large", "braille",
      ["braille", "ascii-shading"], fallback="mars-planet", bg="dark")(mars_dunes)


def mars_rover(W, H):
    rng = rngs(6)
    L = Layer(W, H)
    s = W / 72.0
    stars(L, rng, 40, 0, int(H * .3), roles="dd", chars="....'`+*")
    sky_gradient(L, int(H * .1), int(H * .5), 'a', '.', p0=13, p1=4)
    L.over(sun_disc(W, H, int(W * .8), int(H * .27) * 2, 3, "y", ramp=" .:-=+*#"))
    L.over(moon_small(W, H, int(W * .14), int(H * .2) * 2, 4, "t", 3))
    hz = int(H * .5)
    mesas = [(-5, hz - 1), (W * .1, hz - 3), (W * .2, hz - 3), (W * .3, hz), (W * .5, hz - 1), (W * .62, hz - 5), (W * .72, hz - 5), (W * .8, hz - 1), (W + 5, hz)]
    mountains(L, mesas, H, edge="d", fill="a", fade=3, gap=3)
    for x in range(W):
        for y in range(hz + 1, H):
            if L.ch[y, x] == " " and not L.cover[y, x]:
                pass
    # ground texture
    for y in range(hz + 1, H):
        k = (y - hz) / (H - hz)
        for x in range(W):
            if (x * 3 + y * 5) % int(9 - 5 * k) == 0:
                L.put(x, y, "." if k < .5 else ",", "d" if k < .6 else "a", opaque=True)
            else:
                L.put(x, y, " ", opaque=True)
    tracks(L, int(H * .78), H - 1, int(W * .42), 9, 18)
    for (x, y, w) in [(.06, .66, 3), (.9, .72, 5), (.3, .6, 3), (.62, .62, 4), (.78, .9, 6), (.05, .92, 7)]:
        rock(L, int(x * W), int(y * H), w, "d")
    rx = int(W * .22)
    ry = H - len(ROVER) - 1
    L.sprite(rx, ry, ROVER, "t", opaque_space=False)
    # shadow
    for x in range(rx + 2, rx + 42):
        L.put(x, H - 1, "_" if x % 2 else "=", "f", opaque=False)
    L.text(rx + 9, ry + 2, "", "t")
    L.put(rx + 29, ry, "*", "y") if False else None
    return L


piece("mars-rover", "Rover on the plain", "mars", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="mars-planet", bg="dark")(mars_rover)


def mars_planet(W, H):
    L = Layer(W, H)
    rng = rngs(1)
    F = Field(W, H)
    cx, cy, r = W * .42, H, H * .86
    d = np.sqrt((F.U - cx) ** 2 + (F.V - cy) ** 2)
    nx = (F.U - cx) / r; ny = (F.V - cy) / r
    nz = np.sqrt(np.clip(1 - nx ** 2 - ny ** 2, 0, 1))
    lit = np.clip(.12 + 1.05 * (nx * -.45 + ny * -.3 + nz * .85), 0, 1)
    bands = .75 + .25 * np.sin(ny * 9 + 1.5 * fbm(F.U * .12, F.V * .12, 9, 3))
    cap = smooth(.82, .9, -ny)
    ink = np.clip(lit * bands + .4 * cap * lit, 0, 1)
    for (mx, my, mr) in [(.2, .2, .22), (-.35, .0, .16), (.1, -.35, .12), (-.1, .45, .18)]:
        dd = np.sqrt((nx - mx) ** 2 + (ny - my) ** 2)
        ink = ink * (1 - .4 * smooth(mr, mr * .55, dd))
    F.paint(d <= r, ink=ink, role="a")
    F.paint((d <= r) & (cap > .5), ink=ink, role="t")
    L.over(F.ascii(ramp=" .:-=+*#%", gain=1.15))
    L.over(moon_small(W, H, int(W * .84), int(H * .5) * 2 * .5 + 4, 2.5, "t", 4, noise=.18))
    stars(L, rng, 14, 0, H, 0, W, roles="dd", chars="..'`+")
    return L


piece("mars-planet", "The red planet", "mars", "small", "ascii-shading", ["ascii-shading"], bg="dark")(mars_planet)


def canyon(W, H):
    rng = rngs(10)
    L = Layer(W, H)
    s = W / 104.0
    hz = int(H * .62)
    stars(L, rng, int(30 * s * s), 0, int(H * .3), roles="dd", chars="..'`+")
    sky_gradient(L, int(H * .08), hz, 'a', '.', p0=16, p1=3)
    L.over(sun_disc(W, H, int(W * .62), int(H * .36) * 2, max(3, int(H * .13)), "y", ramp=" .:-=+*#"))
    far = mesa_pts(rng, W, H * .4, H * .5, hz, 6 * s, 14 * s, (2, 7), 2)
    mountains(L, far, hz, edge="f", fill="f", fade=H * .12, gap=4, strata=3)
    mid = mesa_pts(rng, W, H * .46, H * .56, hz + 2, 10 * s, 20 * s, (4, 10), 2.5)
    mountains(L, mid, hz + 3, edge="d", fill="a", fade=H * .2, gap=3, strata=3, light="right")
    # framing buttes
    left = [(-6, H + 3), (-4, H * .2), (W * .03, H * .17), (W * .12, H * .22), (W * .17, H * .36), (W * .22, H * .5), (W * .27, H + 5)]
    right = [(W * .76, H + 5), (W * .8, H * .46), (W * .85, H * .32), (W * .93, H * .3), (W + 3, H * .34), (W + 5, H + 5)]
    mountains(L, left, H - 3, edge="t", fill="a", fade=H * .6, gap=2, strata=2, light="right")
    mountains(L, right, H - 3, edge="t", fill="a", fade=H * .6, gap=2, strata=2, light="right")
    # floor
    for y in range(hz + 4, H):
        k = (y - hz) / (H - hz)
        for x in range(int(W * .22), int(W * .8)):
            if not L.cover[y, x] and (x * 7 + y * 13) % int(11 - 7 * k) == 0:
                L.put(x, y, "." if k < .5 else ":", "a", opaque=False)
    for (x, y, w) in [(.34, .86, 5), (.5, .74, 3), (.62, .9, 7), (.45, .66, 3), (.3, .95, 6)]:
        rock(L, int(x * W), int(y * H), w, "d")
    # a dust plume drifting off the floor
    for k in range(8):
        L.text(int(W * .53) + k * 2, hz + 8 - k // 2, "~" if k % 2 else "-", "f")
    return L


piece("mars-canyon", "Canyon", "mars", "full", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="mars-canyon-large", bg="dark")(canyon)
piece("mars-canyon-large", "Canyon", "mars", "large", "line-drawing",
      ["line-drawing", "ascii-shading"], fallback="mars-planet", bg="dark")(canyon)

BASE_DOME = spr(r"""
    ___.-------.___
 .-'   .'| | |'.   '-.
/ [] .'  | | |  '. [] \
|    | [] | | [] |    |
|____|____|_|_|____|___|
""")


def mars_base(W, H):
    rng = rngs(13)
    L = Layer(W, H)
    s = W / 72.0
    stars(L, rng, 50, 0, int(H * .5), roles="dddt", chars="....'`+*")
    sky_gradient(L, int(H * .3), int(H * .62), 'a', '.', p0=14, p1=5)
    L.over(moon_small(W, H, int(W * .84), int(H * .2) * 2, 4, "t", 6))
    L.over(moon_small(W, H, int(W * .12), int(H * .34) * 2, 2, "d", 8))
    hz = int(H * .62)
    mountains(L, [(-5, hz - 2), (W * .12, hz - 5), (W * .3, hz - 1), (W * .6, hz - 3), (W * .78, hz - 6), (W + 5, hz - 2)], H, edge="d", fill="f", fade=3, gap=3)
    for y in range(hz + 1, H):
        k = (y - hz) / (H - hz)
        for x in range(W):
            L.put(x, y, "." if (x * 3 + y * 5) % int(10 - 5 * k) == 0 else " ", "d" if k < .5 else "a", opaque=True)
    ground = int(H * .84)
    # domes, drawn as braille arcs
    D = Field(W, H)
    def dome(cx, cyv, rx, ry, ribs=3):
        t = np.linspace(np.pi, 2 * np.pi, 120)
        inside = ((D.U - cx) / rx) ** 2 + ((D.V - cyv) / ry) ** 2 <= 1
        D.paint(inside & (D.V <= cyv), ink=.0, role="f")
        D.erase(inside & (D.V <= cyv))
        D.paint(inside & (D.V <= cyv), ink=.13, role="a")
        D.paint(D.stroke(list(zip(cx + rx * np.cos(t), cyv + ry * np.sin(t))), .9), 1.0, "t")
        for i in range(1, ribs + 1):
            sa = i / (ribs + 1) * 1.7 - .85
            ph = np.linspace(0, 1.5, 36)
            D.paint(D.stroke(list(zip(cx + rx * sa * np.cos(ph), cyv - ry * np.sin(ph))), .45), .8, "d")
        for k in (.25, .55):  # latitude rings
            yy = cyv - ry * k
            half = rx * math.sqrt(1 - k * k)
            D.paint(D.stroke([(cx - half, yy), (cx + half, yy)], .4), .7, "d")
    g2 = ground * 2
    dome(W * .27, g2, 13 * s, 12 * s)
    dome(W * .66, g2, 9 * s, 8.5 * s)
    L.over(D.braille(dither=False))
    # connecting tube and boxes
    tx0, tx1 = int(W * .27 + 13 * s), int(W * .66 - 9 * s)
    L.text(tx0, ground - 2, "╭" + "─" * (tx1 - tx0 - 1) + "╮", "t") if False else None
    L.hline(tx0, tx1, ground - 2, "═", "t"); L.hline(tx0, tx1, ground, "═", "t")
    for x in range(tx0 + 3, tx1, 4):
        L.put(x, ground - 1, "▪", "y")
    L.hline(int(W * .27 - 13 * s) - 2, int(W * .66 + 9 * s) + 2, ground + 1, "▔", "d")
    # mast with a dish
    mx = int(W * .46)
    L.vline(mx, ground - 12, ground - 3, "║", "t")
    L.text(mx - 2, ground - 13, "(_)", "t"); L.text(mx - 3, ground - 14, "\\_/", "t") if False else None
    L.text(mx - 2, ground - 14, ".-.", "t"); L.put(mx, ground - 15, "*", "r")
    for k in range(3):
        L.text(mx - k - 1, ground - 3 + k * 0, "/", "d") if False else None
    # solar field: rows of tilted panels
    for r in range(2):
        for c in range(4):
            x = int(W * .78) + c * 6 - r * 2
            y = ground - 3 + r * 2
            L.text(x, y, "/▒▒▒/", "b" if False else "d"); L.text(x - 1, y + 1, "/▒▒▒/", "d")
    # parked rover
    L.sprite(int(W * .06), ground - 1, spr(r"""
 _.-._
(o)=(o)
"""), "t") if False else None
    # lamps and ground ties
    for x in (int(W * .1), int(W * .45), int(W * .93)):
        L.vline(x, ground - 1, ground, "|", "d"); L.put(x, ground - 2, "o", "y")
    return L


piece("mars-base", "Mars base", "mars", "large", "braille",
      ["braille", "line-drawing"], fallback="mars-planet", bg="dark")(mars_base)
