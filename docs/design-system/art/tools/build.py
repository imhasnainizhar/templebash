"""build every piece: python3 build.py   (writes ../pieces/*.json and ../index.json)
Scenes live in scenes_*.py; each registers pieces with @piece(...)."""
import json, os, sys, importlib
from lib import Layer, write_piece

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "pieces")
REG = []
DIMS = {"small": (34, 12), "large": (72, 22), "full": (104, 30)}


def piece(id, name, theme, size, technique, techniques=None, fallback=None, bg="dark", dims=None, note=""):
    def deco(fn):
        REG.append(dict(id=id, name=name, theme=theme, size=size, technique=technique,
                        techniques=techniques or [technique], fallback=fallback, bg=bg,
                        dims=dims or DIMS[size], note=note, fn=fn))
        return fn
    return deco


MODS = ["scenes_midnight", "scenes_daylight", "scenes_organic", "scenes_mars", "scenes_forest", "scenes_neutral"]


def main(only=None):
    for m in MODS:
        if os.path.exists(os.path.join(HERE, m + ".py")):
            importlib.import_module(m)
    os.makedirs(OUT, exist_ok=True)
    index = []
    for p in REG:
        W, H = p["dims"]
        layer = p["fn"](W, H)
        assert isinstance(layer, Layer) and layer.W == W and layer.H == H, p["id"]
        path = os.path.join(OUT, p["id"] + ".json")
        write_piece(path, p["id"], p["name"], p["theme"], p["size"], p["technique"], p["techniques"], layer,
                    p["fallback"], p["bg"], p["note"])
        index.append({k: p[k] for k in ("id", "name", "theme", "size", "technique", "techniques", "bg", "fallback")}
                     | {"columns": W, "rows": H, "file": "pieces/" + p["id"] + ".json"})
    index.sort(key=lambda e: (e["theme"], ["small", "large", "full"].index(e["size"]), e["id"]))
    with open(os.path.join(HERE, "..", "index.json"), "w", encoding="utf-8") as f:
        f.write('{\n "version": 1,\n "roles": "t d f a r g y b m c",\n "pieces": [\n')
        f.write(",\n".join("  " + json.dumps(e, ensure_ascii=False) for e in index))
        f.write("\n ]\n}\n")
    print(len(index), "pieces")


if __name__ == "__main__":
    import build
    build.main()
