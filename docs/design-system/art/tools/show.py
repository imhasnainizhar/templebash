"""python3 show.py <theme> id [id...]  -> png of pieces (PIL, quick look)"""
import sys, json, os, tempfile, build, importlib
import view
from lib import Layer
theme, ids = sys.argv[1], sys.argv[2:]
for m in build.MODS:
    if os.path.exists(os.path.join(build.HERE, m + ".py")):
        importlib.import_module(m)
ls = []
for p in build.REG:
    if p["id"] in ids:
        W, H = p["dims"]
        l = p["fn"](W, H)
        ls.append(l.lines())
view.render(ls, theme, os.environ.get("OUT", os.path.join(tempfile.gettempdir(), "s.png")))
