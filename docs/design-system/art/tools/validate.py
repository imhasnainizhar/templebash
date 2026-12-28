"""validate every piece listed in ../index.json: python3 validate.py
checks: json shape, ids, theme/size classes, widths, single-width characters, roles, fallbacks"""
import json, os, sys, unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.join(HERE, "..")
ROLES = set("tdfargybmc")
THEMES = {"daylight", "midnight", "organic", "mars", "forest", "neutral"}
SIZES = {"small": (1, 38, 1, 13), "large": (56, 82, 16, 25), "full": (98, 112, 25, 33)}
TECHNIQUES = {"ascii-shading", "braille", "block-shading", "line-drawing"}
BG = {"dark", "light", "any"}
RANK = {"small": 0, "large": 1, "full": 2}


def bad_char(c):
    o = ord(c)
    if o < 0x20 or o == 0x7F or 0x80 <= o < 0xA0:
        return "control character"
    cat = unicodedata.category(c)
    if cat in ("Mn", "Me", "Cf", "Cc", "Cs", "Co", "Zl", "Zp"):
        return "combining, format or private character"
    if unicodedata.east_asian_width(c) in ("W", "F"):
        return "wide character"
    if c in "\u00a0\u2028\u2029":
        return "non-plain space"
    return None


def main():
    errs = []
    idx = json.load(open(os.path.join(ART, "index.json"), encoding="utf-8"))
    ids = {}
    total = 0
    for e in idx["pieces"]:
        ids[e["id"]] = e
    if len(ids) != len(idx["pieces"]):
        errs.append("duplicate ids in index")
    files = set(os.listdir(os.path.join(ART, "pieces")))
    listed = {os.path.basename(e["file"]) for e in idx["pieces"]}
    for f in sorted(files - listed):
        errs.append(f"pieces/{f} is not in index.json")
    cells = 0
    for e in idx["pieces"]:
        pid = e["id"]
        path = os.path.join(ART, e["file"])
        if not os.path.exists(path):
            errs.append(f"{pid}: file missing"); continue
        raw = open(path, "rb").read()
        total += len(raw)
        if b"\t" in raw or b"\r" in raw:
            errs.append(f"{pid}: tab or carriage return in file")
        p = json.loads(raw.decode("utf-8"))
        for k in ("id", "name", "theme", "size", "technique", "techniques", "columns", "rows", "lines", "roles", "fallback", "bg"):
            if k not in p:
                errs.append(f"{pid}: missing key {k}")
        for k in ("id", "name", "theme", "size", "technique", "columns", "rows", "fallback", "bg"):
            if p.get(k) != e.get(k):
                errs.append(f"{pid}: index and file disagree on {k}")
        if p["id"] + ".json" != os.path.basename(path):
            errs.append(f"{pid}: file name differs from id")
        if p["theme"] not in THEMES:
            errs.append(f"{pid}: unknown theme {p['theme']}")
        if p["bg"] not in BG:
            errs.append(f"{pid}: bad bg")
        if p["technique"] not in TECHNIQUES or not set(p["techniques"]) <= TECHNIQUES or p["technique"] not in p["techniques"]:
            errs.append(f"{pid}: technique names {p['technique']} {p['techniques']}")
        w0, w1, h0, h1 = SIZES.get(p["size"], (0, 0, 0, 0))
        if not (w0 <= p["columns"] <= w1 and h0 <= p["rows"] <= h1):
            errs.append(f"{pid}: {p['columns']}x{p['rows']} outside the {p['size']} range")
        if len(p["lines"]) != p["rows"] or len(p["roles"]) != p["rows"]:
            errs.append(f"{pid}: line count differs from rows")
        for y, (ln, rl) in enumerate(zip(p["lines"], p["roles"])):
            if len(ln) != p["columns"]:
                errs.append(f"{pid}: line {y} has {len(ln)} cells, declared {p['columns']}")
            if len(rl) != len(ln):
                errs.append(f"{pid}: roles line {y} has {len(rl)} cells, line has {len(ln)}")
            for x, c in enumerate(ln):
                why = bad_char(c)
                if why:
                    errs.append(f"{pid}: ({x},{y}) U+{ord(c):04X} {why}")
                r = rl[x] if x < len(rl) else "?"
                if c == " " and r != ".":
                    errs.append(f"{pid}: ({x},{y}) space must have role '.'")
                elif c != " " and r not in ROLES:
                    errs.append(f"{pid}: ({x},{y}) {c!r} has role {r!r}")
            cells += len(ln)
        # not a solid picture: no piece may be mostly full or shade blocks
        flat = "".join(p["lines"])
        dense = sum(flat.count(ch) for ch in "█▓")
        if dense > 0.06 * len(flat):
            errs.append(f"{pid}: {dense} solid block cells, too filled")
        fb = p["fallback"]
        if p["size"] == "small":
            if fb is not None:
                errs.append(f"{pid}: a small piece has no smaller fallback, use null")
        else:
            if fb not in ids:
                errs.append(f"{pid}: fallback {fb!r} not in the index")
            elif RANK[ids[fb]["size"]] >= RANK[p["size"]]:
                errs.append(f"{pid}: fallback {fb} is not smaller")
            elif ids[fb]["columns"] >= p["columns"]:
                errs.append(f"{pid}: fallback {fb} is not narrower")
            if p["size"] == "full" and fb in ids and ids[fb]["size"] == "full":
                errs.append(f"{pid}: a full piece needs a small or large fallback")
    sizes = {}
    for e in idx["pieces"]:
        sizes[(e["theme"], e["size"])] = sizes.get((e["theme"], e["size"]), 0) + 1
    for e in errs[:80]:
        print("ERROR", e)
    print(f"{len(idx['pieces'])} pieces, {cells} cells, {total} bytes, {len(errs)} errors")
    for k in sorted(sizes):
        print(" ", k[0], k[1], sizes[k])
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main())
