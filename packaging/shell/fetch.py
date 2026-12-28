#!/usr/bin/env python3
"""Download a pinned input and refuse it unless its sha256 is in pins.txt.

  fetch.py FILE-NAME... --pins pins.txt --out DIR

pins.txt lines: "<sha256>  <url>" (blank lines and # comments ignored).
A file is looked up by the last path segment of its url. Standard library only.
"""
import argparse
import hashlib
import sys
import time
import urllib.request
from pathlib import Path
from urllib.parse import urlparse

MIRRORS = {"ftp.gnu.org": ["ftp.gnu.org", "ftpmirror.gnu.org"]}


def read_pins(path):
    pins = {}
    for line in Path(path).read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        digest, url = line.split(None, 1)
        pins[url.rsplit("/", 1)[1]] = (digest.lower(), url.strip())
    return pins


def download(url, dest):
    host = urlparse(url).hostname
    last = None
    for h in MIRRORS.get(host, [host]):
        u = url.replace(host, h, 1)
        for attempt in range(3):
            try:
                req = urllib.request.Request(u, headers={"User-Agent": "templebash-build"})
                with urllib.request.urlopen(req, timeout=120) as r, open(dest, "wb") as f:
                    h256 = hashlib.sha256()
                    while True:
                        b = r.read(1 << 20)
                        if not b:
                            break
                        f.write(b)
                        h256.update(b)
                return h256.hexdigest()
            except Exception as e:  # network errors are retried, then the next mirror
                last = e
                time.sleep(2 * (attempt + 1))
    raise SystemExit(f"download failed for {url}: {last}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("names", nargs="+")
    ap.add_argument("--pins", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    pins = read_pins(a.pins)
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    for name in a.names:
        if name not in pins:
            raise SystemExit(f"{name}: not in {a.pins}")
        want, url = pins[name]
        dest = out / name
        if dest.exists() and hashlib.sha256(dest.read_bytes()).hexdigest() == want:
            print(f"cached   {name}  {dest.stat().st_size} B  sha256 {want}")
            continue
        got = download(url, dest)
        if got != want:
            dest.unlink()
            raise SystemExit(f"{name}: sha256 mismatch, pinned {want}, got {got}")
        print(f"verified {name}  {dest.stat().st_size} B  sha256 {want}")


if __name__ == "__main__":
    sys.exit(main())
