"""quick PIL preview of pieces (iteration aid; the real check is sheet.mjs in a browser)"""
import json, re, sys, os, tempfile
from PIL import Image, ImageDraw, ImageFont
HERE = os.path.dirname(os.path.abspath(__file__))
FONT = "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf"
FALL = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
ROLEKEY = {"t": "fg", "d": "dim", "f": "faint", "a": "acc", "r": "red", "g": "green", "y": "yellow", "b": "blue", "m": "magenta", "c": "cyan"}

def palettes():
    return json.load(open(os.path.join(HERE, "..", "palettes.json"), encoding="utf-8"))

PAL = palettes()

def render(layers_roles, theme, out, cw=8.4, lh=16):
    """layers_roles: list of (lines, roles) -> single png stacked vertically"""
    pal = PAL[theme]
    font = ImageFont.truetype(FONT, 14)
    ffont = ImageFont.truetype(FALL, 14)
    notdef = bytes(font.getmask("\uffff"))
    pad = 12
    W = max(len(l[0][0]) for l in layers_roles)
    Hs = [len(l[0]) for l in layers_roles]
    img = Image.new("RGB", (int(W * cw) + 2 * pad, sum(Hs) * lh + pad * (len(Hs) + 1)), pal["bg"])
    d = ImageDraw.Draw(img)
    y0 = pad
    for (lines, roles), h in zip(layers_roles, Hs):
        for y, (ln, rl) in enumerate(zip(lines, roles)):
            for x, (c, r) in enumerate(zip(ln, rl)):
                if c != " ":
                    f = ffont if (0x2800 <= ord(c) <= 0x28ff) else font
                    d.text((pad + x * cw, y0 + y * lh), c, font=f, fill=pal[ROLEKEY[r]])
        y0 += h * lh + pad
    img.save(out)

if __name__ == "__main__":
    theme = sys.argv[1]
    ids = sys.argv[2:]
    ls = []
    for i in ids:
        p = json.load(open(os.path.join(HERE, "..", "pieces", i + ".json"), encoding="utf-8"))
        ls.append((p["lines"], p["roles"]))
    render(ls, theme, os.environ.get("OUT", os.path.join(tempfile.gettempdir(), "v.png")))
