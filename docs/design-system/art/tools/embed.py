"""embed the library into the preview: python3 embed.py
Writes every piece of ../index.json into preview/index.html between the ART-LIBRARY markers, so the page
stays one self-contained file. Running it again gives the same bytes.

Roles are converted on the way in. The library says t = text, f = faint; the preview's renderer says
f = text, k = border grey (its faint). So t becomes f and f becomes k; a d r g y b m c are the same.
theme "neutral" becomes "any". `grp` names the main (largest) piece of each subject, so the gallery can
show one card per subject and name its sizes."""
import json, os

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.join(HERE, "..")
PAGE = os.path.join(ART, "..", "preview", "index.html")
BEGIN, END = "/*ART-LIBRARY-BEGIN*/", "/*ART-LIBRARY-END*/"
ROLE = str.maketrans({"t": "f", "f": "k"})
# same subject drawn at another size, where the two names differ
SAME = {("templebash-wordmark-panel", "templebash-mark"), ("templebash-wordmark-banner", "templebash-wordmark-panel")}


def main():
    idx = json.load(open(os.path.join(ART, "index.json"), encoding="utf-8"))["pieces"]
    by = {e["id"]: e for e in idx}
    parent = {e["id"]: e["id"] for e in idx}

    def find(i):
        while parent[i] != i:
            i = parent[i]
        return i
    for e in idx:
        f = by.get(e["fallback"])
        if f and (f["name"] == e["name"] or (e["id"], f["id"]) in SAME):
            parent[find(f["id"])] = find(e["id"])
    rank = {"small": 0, "large": 1, "full": 2}
    members = {}
    for e in idx:
        members.setdefault(find(e["id"]), []).append(e)
    main_of = {}
    for ms in members.values():
        top = max(ms, key=lambda e: (rank[e["size"]], e["columns"]))["id"]
        for e in ms:
            main_of[e["id"]] = top
    rows = []
    for e in idx:
        p = json.load(open(os.path.join(ART, e["file"]), encoding="utf-8"))
        o = {"id": p["id"], "name": p["name"], "theme": "any" if p["theme"] == "neutral" else p["theme"], "size": p["size"],
             "technique": p["technique"], "columns": p["columns"], "rows": p["rows"], "fallback": p["fallback"],
             "grp": main_of[p["id"]], "lines": p["lines"], "roles": [r.translate(ROLE) for r in p["roles"]]}
        rows.append(json.dumps(o, ensure_ascii=False, separators=(",", ":")))
    block = BEGIN + "\nregisterArt([\n" + ",\n".join(rows) + "\n]);\n" + END
    html = open(PAGE, encoding="utf-8").read()
    a, b = html.index(BEGIN), html.index(END) + len(END)
    open(PAGE, "w", encoding="utf-8", newline="\n").write(html[:a] + block + html[b:])
    print(len(rows), "pieces embedded,", len(block), "bytes")


if __name__ == "__main__":
    main()
